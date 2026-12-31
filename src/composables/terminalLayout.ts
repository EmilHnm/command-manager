// Pure helpers to persist the terminal layout (windows > tiling tree of panes
// > tabs) and to reconcile it with the processes that are still alive after an
// app restart (e.g. kept alive by the PTY host). No Vue / IPC imports, so the
// logic can be checked with a plain node script.

import type { TilingNode, LayoutPreset } from '@/types/tiling';

export const TERMINAL_LAYOUT_KEY = 'cm_terminal_layout_v2';
export const TERMINAL_LAYOUT_VERSION = 2;
export const LAYOUT_SAVE_DEBOUNCE_MS = 400;

type Orientation = 'horizontal' | 'vertical';

/**
 * A saved tab. Terminals are keyed by `runEventId` (UI command ids are
 * reassigned on every start); Files tabs have no process and carry their
 * location instead.
 */
export interface SavedTab {
  kind: 'terminal' | 'files';
  runEventId?: string;
  name: string;
  shellKind?: string;
  historyLevel?: number;
  isManual?: boolean;
  cwd?: string;
  hostId?: string;
  filesLocation?: unknown;
  filesPath?: string;
  filesLabel?: string;
  filesAccent?: string | null;
}

export interface SavedPanelNode {
  t: 'p';
  tabs: SavedTab[];
  active: number; // index into tabs, -1 when none
}
export interface SavedSplitNode {
  t: 's';
  o: Orientation;
  r: number; // ratio 0.15 - 0.85
  a: SavedNode;
  b: SavedNode;
}
export type SavedNode = SavedPanelNode | SavedSplitNode;

export interface SavedWindow {
  name: string;
  preset: LayoutPreset;
  activePanel: number; // index in depth-first panel order
  root: SavedNode | null;
}

export interface SavedLayout {
  version: number;
  activeWindow: number;
  windows: SavedWindow[];
}

/** Minimal shape of a live process (subset of ActiveProcessInfo). */
export interface LiveProcess {
  runEventId?: string;
  commandId: number;
  commandName: string;
  shellKind?: string;
  status?: string;
}

// ---- serialization input (structural subset of the DockHost state) ----

export interface LayoutTabInput {
  kind?: 'terminal' | 'files';
  runEventId?: string;
  name: string;
  shellKind?: string;
  historyLevel?: number;
  isManual?: boolean;
  cwd?: string;
  hostId?: string;
  filesLocation?: unknown;
  filesPath?: string;
  filesLabel?: string;
  filesAccent?: string | null;
}

export interface LayoutWindowInput {
  name: string;
  layoutPreset: LayoutPreset;
  activePanelId: string;
  tilingRoot: TilingNode | null;
}

export interface LayoutStateInput {
  windows: LayoutWindowInput[];
  activeWindowId: string;
  /** window id parallel to `windows` */
  windowIds: string[];
  tabs: Map<string, LayoutTabInput>;
}

const str = (v: unknown): string | undefined => (typeof v === 'string' && v ? v : undefined);
const clampRatio = (r: unknown): number => {
  const n = Number(r);
  return Number.isFinite(n) ? Math.max(0.15, Math.min(0.85, n)) : 0.5;
};

function toSavedTab(tab: LayoutTabInput | undefined): SavedTab | null {
  if (!tab) return null;
  if (tab.kind === 'files') {
    if (!tab.filesLocation) return null;
    return {
      kind: 'files',
      name: tab.name,
      filesLocation: tab.filesLocation,
      filesPath: tab.filesPath,
      filesLabel: tab.filesLabel,
      filesAccent: tab.filesAccent ?? null,
    };
  }
  if (!tab.runEventId) return null; // never ran: nothing to reattach to
  return {
    kind: 'terminal',
    runEventId: tab.runEventId,
    name: tab.name,
    shellKind: tab.shellKind,
    historyLevel: tab.historyLevel,
    isManual: tab.isManual,
    cwd: tab.cwd,
    hostId: tab.hostId,
  };
}

/** Saved node for a tiling subtree; null when it holds no savable tab. */
function nodeToSaved(
  node: TilingNode,
  tabs: Map<string, LayoutTabInput>,
  activePanelId: string,
  panelOrder: string[],
): SavedNode | null {
  if (node.type === 'panel') {
    const saved: SavedTab[] = [];
    let active = -1;
    for (const id of node.tabIds) {
      const s = toSavedTab(tabs.get(id));
      if (!s) continue;
      if (id === node.activeTabId) active = saved.length;
      saved.push(s);
    }
    if (saved.length === 0) return null;
    panelOrder.push(node.id);
    return { t: 'p', tabs: saved, active: active >= 0 ? active : 0 };
  }
  const a = nodeToSaved(node.firstChild, tabs, activePanelId, panelOrder);
  const b = nodeToSaved(node.secondChild, tabs, activePanelId, panelOrder);
  if (a && b) return { t: 's', o: node.orientation, r: clampRatio(node.ratio), a, b };
  return a || b; // empty side collapses, like the tiling tree does
}

export function buildSavedLayout(state: LayoutStateInput): SavedLayout {
  const windows: SavedWindow[] = [];
  let activeWindow = 0;
  state.windows.forEach((win, i) => {
    const panelOrder: string[] = [];
    const root = win.tilingRoot
      ? nodeToSaved(win.tilingRoot, state.tabs, win.activePanelId, panelOrder)
      : null;
    if (!root) return; // windows without savable tabs are not kept
    if (state.windowIds[i] === state.activeWindowId) activeWindow = windows.length;
    windows.push({
      name: win.name,
      preset: win.layoutPreset,
      activePanel: Math.max(0, panelOrder.indexOf(win.activePanelId)),
      root,
    });
  });
  return { version: TERMINAL_LAYOUT_VERSION, activeWindow, windows };
}

export function serializeLayout(state: LayoutStateInput): string {
  return JSON.stringify(buildSavedLayout(state));
}

// ---- parsing (defensive: localStorage content is untrusted) ----

function parseTab(raw: unknown): SavedTab | null {
  if (!raw || typeof raw !== 'object') return null;
  const r = raw as Record<string, unknown>;
  const name = str(r.name) ?? 'Terminal';
  if (r.kind === 'files') {
    if (!r.filesLocation || typeof r.filesLocation !== 'object') return null;
    return {
      kind: 'files',
      name,
      filesLocation: r.filesLocation,
      filesPath: str(r.filesPath),
      filesLabel: str(r.filesLabel),
      filesAccent: str(r.filesAccent) ?? null,
    };
  }
  const runEventId = str(r.runEventId);
  if (!runEventId) return null;
  return {
    kind: 'terminal',
    runEventId,
    name,
    shellKind: str(r.shellKind),
    historyLevel: typeof r.historyLevel === 'number' ? r.historyLevel : undefined,
    isManual: typeof r.isManual === 'boolean' ? r.isManual : undefined,
    cwd: str(r.cwd),
    hostId: str(r.hostId),
  };
}

function parseNode(raw: unknown, depth = 0): SavedNode | null {
  if (!raw || typeof raw !== 'object' || depth > 32) return null;
  const r = raw as Record<string, unknown>;
  if (r.t === 'p') {
    const tabs = Array.isArray(r.tabs)
      ? r.tabs.map(parseTab).filter((t): t is SavedTab => t !== null)
      : [];
    if (tabs.length === 0) return null;
    const active = Number(r.active);
    return { t: 'p', tabs, active: Number.isInteger(active) && active >= 0 && active < tabs.length ? active : 0 };
  }
  if (r.t === 's') {
    const a = parseNode(r.a, depth + 1);
    const b = parseNode(r.b, depth + 1);
    if (a && b) {
      return { t: 's', o: r.o === 'vertical' ? 'vertical' : 'horizontal', r: clampRatio(r.r), a, b };
    }
    return a || b;
  }
  return null;
}

const PRESETS: LayoutPreset[] = ['single', '2-columns', '2-rows', '2x2-grid', '1+2-tiled', '3-columns'];

/** Returns null for missing / corrupt / other-version data. Never throws. */
export function parseLayout(raw: string | null | undefined): SavedLayout | null {
  if (!raw) return null;
  try {
    const data = JSON.parse(raw) as Record<string, unknown>;
    if (!data || typeof data !== 'object' || data.version !== TERMINAL_LAYOUT_VERSION) return null;
    if (!Array.isArray(data.windows)) return null;
    const windows: SavedWindow[] = [];
    for (const w of data.windows) {
      if (!w || typeof w !== 'object') continue;
      const wr = w as Record<string, unknown>;
      const root = parseNode(wr.root);
      if (!root) continue;
      const activePanel = Number(wr.activePanel);
      windows.push({
        name: str(wr.name) ?? `Cửa Sổ ${windows.length + 1}`,
        preset: PRESETS.includes(wr.preset as LayoutPreset) ? (wr.preset as LayoutPreset) : 'single',
        activePanel: Number.isInteger(activePanel) && activePanel >= 0 ? activePanel : 0,
        root,
      });
    }
    const aw = Number(data.activeWindow);
    return {
      version: TERMINAL_LAYOUT_VERSION,
      activeWindow: Number.isInteger(aw) && aw >= 0 && aw < windows.length ? aw : 0,
      windows,
    };
  } catch {
    return null;
  }
}

// ---- reconcile ----

export interface RestoredTab extends SavedTab {
  /** Present for terminals: the fresh UI command id of the live process. */
  commandId?: number;
}
export interface RestoredPanelNode {
  t: 'p';
  tabs: RestoredTab[];
  active: number;
}
export interface RestoredSplitNode {
  t: 's';
  o: Orientation;
  r: number;
  a: RestoredNode;
  b: RestoredNode;
}
export type RestoredNode = RestoredPanelNode | RestoredSplitNode;
export interface RestoredWindow {
  name: string;
  preset: LayoutPreset;
  activePanel: number;
  root: RestoredNode;
}
export interface ReconciledLayout {
  windows: RestoredWindow[];
  activeWindow: number;
  dropped: number;
  appended: number;
}

function firstPanel(node: RestoredNode): RestoredPanelNode {
  return node.t === 'p' ? node : firstPanel(node.a);
}

/**
 * Merge the saved layout with live processes:
 * - terminal tabs whose process is alive are kept (saved position/order),
 * - terminal tabs whose process is gone (or duplicated) are dropped,
 * - panes left empty collapse; windows left empty are removed,
 * - live processes absent from the layout are appended to the first pane,
 * - the active tab / pane / window falls back to the first one if missing.
 * Files tabs are kept as long as their pane has a live terminal or other
 * content. With no live process at all the result has no windows (callers
 * treat that as "nothing to restore").
 */
export function reconcileLayout(saved: SavedLayout | null, live: LiveProcess[]): ReconciledLayout {
  const alive = new Map<string, LiveProcess>();
  for (const p of live) {
    if (p.runEventId && (p.status === undefined || p.status === 'running' || p.status === 'starting')) {
      if (!alive.has(p.runEventId)) alive.set(p.runEventId, p);
    }
  }
  if (alive.size === 0) return { windows: [], activeWindow: 0, dropped: 0, appended: 0 };

  const used = new Set<string>();
  let dropped = 0;

  const panelMap = new Map<SavedPanelNode, RestoredPanelNode>();
  const restoreNode = (node: SavedNode, panelsOut: RestoredPanelNode[]): RestoredNode | null => {
    if (node.t === 'p') {
      const tabs: RestoredTab[] = [];
      let active = -1;
      node.tabs.forEach((tab, i) => {
        let out: RestoredTab | null = null;
        if (tab.kind === 'files') {
          out = { ...tab };
        } else {
          const proc = tab.runEventId ? alive.get(tab.runEventId) : undefined;
          if (proc && !used.has(tab.runEventId!)) {
            used.add(tab.runEventId!);
            out = { ...tab, commandId: proc.commandId, shellKind: tab.shellKind || proc.shellKind };
          } else {
            dropped++;
          }
        }
        if (out) {
          if (i === node.active) active = tabs.length;
          tabs.push(out);
        }
      });
      if (tabs.length === 0) return null;
      const panel: RestoredPanelNode = { t: 'p', tabs, active: active >= 0 ? active : 0 };
      panelMap.set(node, panel);
      panelsOut.push(panel);
      return panel;
    }
    const a = restoreNode(node.a, panelsOut);
    const b = restoreNode(node.b, panelsOut);
    if (a && b) return { t: 's', o: node.o, r: node.r, a, b };
    return a || b;
  };

  const windows: RestoredWindow[] = [];
  let activeWindow = -1;
  (saved?.windows ?? []).forEach((win, i) => {
    const panels: RestoredPanelNode[] = [];
    const savedPanels: SavedPanelNode[] = [];
    collectPanels(win.root!, savedPanels);
    const root = restoreNode(win.root!, panels);
    if (!root) return;
    // A window with only Files panes is not worth keeping: require a terminal.
    if (!panels.some(p => p.tabs.some(t => t.kind === 'terminal'))) return;
    const mapped = panelMap.get(savedPanels[win.activePanel]);
    const idx = mapped ? panels.indexOf(mapped) : -1;
    if (i === saved!.activeWindow) activeWindow = windows.length;
    windows.push({ name: win.name, preset: win.preset, activePanel: idx >= 0 ? idx : 0, root });
  });

  // Live processes the saved layout does not know: first pane of first window.
  const missing = [...alive.entries()].filter(([id]) => !used.has(id));
  const appendedTabs: RestoredTab[] = missing.map(([runEventId, proc]) => {
    used.add(runEventId);
    return {
      kind: 'terminal',
      runEventId,
      commandId: proc.commandId,
      name: proc.commandName || 'Terminal',
      shellKind: proc.shellKind,
    };
  });
  if (appendedTabs.length > 0) {
    if (windows.length === 0) {
      windows.push({
        name: 'Cửa Sổ 1',
        preset: 'single',
        activePanel: 0,
        root: { t: 'p', tabs: [], active: 0 },
      });
      activeWindow = 0;
    }
    const target = firstPanel(windows[0].root);
    const wasEmpty = target.tabs.length === 0;
    target.tabs.push(...appendedTabs);
    if (wasEmpty) target.active = 0;
  }

  return {
    windows,
    activeWindow: activeWindow >= 0 ? activeWindow : 0,
    dropped,
    appended: appendedTabs.length,
  };
}

function collectPanels(node: SavedNode, out: SavedPanelNode[]): void {
  if (node.t === 'p') out.push(node);
  else {
    collectPanels(node.a, out);
    collectPanels(node.b, out);
  }
}

// ---- localStorage access (every access guarded) ----

export function loadSavedLayout(): SavedLayout | null {
  try {
    if (typeof localStorage === 'undefined') return null;
    return parseLayout(localStorage.getItem(TERMINAL_LAYOUT_KEY));
  } catch {
    return null;
  }
}

export function storeSerializedLayout(json: string): void {
  try {
    if (typeof localStorage === 'undefined') return;
    localStorage.setItem(TERMINAL_LAYOUT_KEY, json);
  } catch {
    // storage unavailable / quota: layout persistence is best effort
  }
}

// ---- debounced save + flush ----

let pendingProvider: (() => string) | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;
let lastSaved: string | null = null;

function writeNow(): void {
  timer = null;
  const provider = pendingProvider;
  pendingProvider = null;
  if (!provider) return;
  try {
    const json = provider();
    if (json === lastSaved) return;
    lastSaved = json;
    storeSerializedLayout(json);
  } catch {
    // ignore: best effort
  }
}

/** Debounced (400 ms) save; `provider` is evaluated when the timer fires. */
export function scheduleLayoutSave(provider: () => string): void {
  pendingProvider = provider;
  if (timer) clearTimeout(timer);
  timer = setTimeout(writeNow, LAYOUT_SAVE_DEBOUNCE_MS);
}

// The mounted DockHost registers its current-state provider so the quit flow
// can force a synchronous save even when nothing is pending.
let currentProvider: (() => string) | null = null;
export function registerLayoutProvider(fn: (() => string) | null): void {
  currentProvider = fn;
}

/** Saves right now (pending or current state). Safe to call anytime. */
export function flushLayoutNow(): void {
  if (timer) {
    clearTimeout(timer);
    timer = null;
  }
  if (!pendingProvider && currentProvider) pendingProvider = currentProvider;
  writeNow();
}
