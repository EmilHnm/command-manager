<template>
  <div class="xterm-pane-container">
    <!-- Pane Toolbar -->
    <div v-if="!hideToolbar" class="pane-toolbar">
      <div class="toolbar-left">
        <span class="cmd-badge" :class="processStatus" :title="commandName">
          <span class="status-dot" :class="{ active: processStatus === 'running' }" />
          {{ commandName }}<span v-if="commandId > 0"> (ID: #{{ commandId }})</span>
        </span>
        <span v-if="pid" class="pid-tag">PID: {{ pid }}</span>
        <span v-if="processStatus === 'completed'" class="exit-tag success">Exit: 0</span>
        <span v-if="processStatus === 'failed'" class="exit-tag error">Exit: 1</span>
      </div>

      <div class="toolbar-right">
        <button class="btn btn-ghost btn-sm" title="Xả lại dữ liệu từ Ring Buffer in-memory" @click="handleReattach">
          <RefreshCw :size="13" />
          <span>Reattach</span>
        </button>
        <button class="btn btn-ghost btn-sm" title="Xóa màn hình cục bộ" @click="handleClear">
          <Trash2 :size="13" />
          <span>Clear</span>
        </button>
        <button
          v-if="processStatus === 'running'"
          class="btn btn-danger btn-sm"
          title="Dừng tiến trình (Gửi SIGTERM)"
          @click="$emit('stop-process', commandId)"
        >
          <Square :size="12" />
          <span>Dừng Lệnh</span>
        </button>
        <button
          v-else
          class="btn btn-primary btn-sm"
          title="Khởi động lại lệnh"
          :disabled="restarting"
          @click="$emit('restart-process', commandId)"
        >
          <LoaderCircle v-if="restarting" :size="12" class="spin" />
          <RotateCw v-else :size="12" />
          <span>{{ restarting ? 'Đang Khởi Động...' : 'Khởi Động Lại' }}</span>
        </button>
      </div>
    </div>

    <div v-if="terminalError" role="alert" class="terminal-error">
      Không thể kết nối terminal: {{ terminalError }}
    </div>

    <!-- Disconnected Banner for SSH -->
    <div v-if="processStatus === 'disconnected'" class="terminal-banner disconnected-banner">
      <div class="banner-left">
        <AlertTriangle :size="13" class="banner-icon" />
        <span class="banner-text">Mất kết nối tới máy chủ SSH</span>
      </div>
      <button
        type="button"
        class="btn-reconnect"
        :disabled="reconnecting"
        @click="handleReconnectSsh"
      >
        <LoaderCircle v-if="reconnecting" :size="11" class="spin" />
        <RotateCw v-else :size="11" />
        <span>{{ reconnecting ? 'Đang Nối Lại...' : 'Kết Nối Lại' }}</span>
      </button>
    </div>
    <!-- Terminal Viewport -->
    <div
      ref="terminalElement"
      class="terminal-viewport"
      tabindex="-1"
      style="outline: none;"
      @click="focusTerminal"
      @pointerdown="focusTerminal"
      @keydown="handleTerminalKeydown"
      @contextmenu.prevent.stop="openTerminalContextMenu"
    >
      <div v-if="suggestionText" class="ghost-suggestion" :style="[suggestionPosition, ghostFontStyle]" aria-hidden="true">{{ suggestionFirstLine }}</div>
      <div v-if="suggestionRest" class="ghost-suggestion ghost-suggestion-rest" :style="[suggestionRestPosition, ghostFontStyle]" aria-hidden="true">{{ suggestionRest }}</div>
      <div v-if="suggestionPopup" class="suggestion-popup" :style="popupPosition">
        <button
          v-for="item in suggestionItems"
          :key="item.id"
          type="button"
          class="suggestion-item"
          :class="{ selected: suggestionItems.indexOf(item) === suggestionIndex }"
          @mousedown.prevent="acceptSuggestion(item.command_line)"
        >
          <span>{{ item.command_line }}</span>
          <small>{{ item.shell_kind }} · {{ item.run_count }}×</small>
        </button>
        <span v-if="suggestionItems.length === 0" class="suggestion-empty">Chưa có lịch sử phù hợp</span>
      </div>
      <div v-if="searchOpen" class="terminal-search" @click.stop @mousedown.stop>
        <input
          ref="searchInput"
          v-model="searchQuery"
          class="terminal-search-input"
          type="text"
          placeholder="Tìm trong terminal"
          spellcheck="false"
          @keydown="handleSearchKeydown"
        />
        <span class="terminal-search-count">{{ searchCountLabel }}</span>
        <button
          type="button"
          class="terminal-search-btn"
          :class="{ active: searchCaseSensitive }"
          title="Phân biệt hoa thường"
          @click="searchCaseSensitive = !searchCaseSensitive"
        >Aa</button>
        <button
          type="button"
          class="terminal-search-btn"
          :class="{ active: searchRegex }"
          title="Biểu thức chính quy"
          @click="searchRegex = !searchRegex"
        >.*</button>
        <button type="button" class="terminal-search-btn" title="Kết quả trước (Shift+Enter)" @click="runSearch('previous')">
          <ChevronUp :size="13" />
        </button>
        <button type="button" class="terminal-search-btn" title="Kết quả sau (Enter)" @click="runSearch('next')">
          <ChevronDown :size="13" />
        </button>
        <button type="button" class="terminal-search-btn" title="Đóng (Esc)" @click="closeSearch">
          <X :size="13" />
        </button>
      </div>
    </div>

    <!-- Link Hover Tooltip (Ctrl+Click hint) -->
    <Teleport to="body">
      <div
        v-if="linkTooltip.visible"
        class="terminal-link-tooltip"
        :class="{ 'ctrl-needed': linkTooltip.ctrlNeeded, 'ctrl-active': isCtrlPressed }"
        :style="tooltipStyle"
      >
        <ExternalLink :size="12" class="link-icon" />
        <span v-if="linkTooltip.ctrlNeeded" class="link-hint-text">
          Nhấn giữ <kbd class="key-badge warning">{{ isMac ? '⌘ Cmd' : 'Ctrl' }}</kbd> và click để mở
        </span>
        <span v-else-if="isCtrlPressed" class="link-hint-text">
          Click để mở: <span class="link-url">{{ linkTooltip.url }}</span>
        </span>
        <span v-else class="link-hint-text">
          <kbd class="key-badge">{{ isMac ? '⌘ Cmd' : 'Ctrl' }}</kbd> + click để mở liên kết
        </span>
      </div>
    </Teleport>

    <!-- Terminal Context Menu -->
    <Teleport to="body">
      <div
        v-if="contextMenu.visible"
        ref="contextMenuEl"
        class="text-context-menu"
        :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"
        role="menu"
        @contextmenu.prevent.stop
        @pointerdown.stop
      >
        <button
          type="button"
          class="tcm-item"
          role="menuitem"
          :disabled="!term?.hasSelection()"
          @click="handleMenuCopy"
        >
          <Copy :size="13" class="tcm-icon" />
          <span class="tcm-label">Sao chép</span>
          <span class="tcm-shortcut">Ctrl+Shift+C</span>
        </button>

        <button
          v-if="isWritableTerminal"
          type="button"
          class="tcm-item"
          role="menuitem"
          @click="handleMenuPaste"
        >
          <ClipboardPaste :size="13" class="tcm-icon" />
          <span class="tcm-label">Dán</span>
          <span class="tcm-shortcut">Ctrl+Shift+V</span>
        </button>

        <button
          type="button"
          class="tcm-item"
          role="menuitem"
          @click="handleMenuSelectAll"
        >
          <CheckSquare :size="13" class="tcm-icon" />
          <span class="tcm-label">Chọn tất cả</span>
          <span class="tcm-shortcut">Ctrl+Shift+A</span>
        </button>

        <div class="tcm-separator" />

        <button
          type="button"
          class="tcm-item"
          role="menuitem"
          @click="handleMenuFind"
        >
          <Search :size="13" class="tcm-icon" />
          <span class="tcm-label">Tìm kiếm…</span>
          <span class="tcm-shortcut">Ctrl+Shift+F</span>
        </button>

        <button
          v-if="isWritableTerminal"
          type="button"
          class="tcm-item"
          role="menuitem"
          @click="handleMenuClear"
        >
          <Trash2 :size="13" class="tcm-icon" />
          <span class="tcm-label">Xóa màn hình</span>
        </button>
      </div>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, onMounted, onBeforeUnmount } from 'vue';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { markSessionShown } from './shownSessions';
import { WebLinksAddon } from '@xterm/addon-web-links';
import { RefreshCw, Trash2, Square, RotateCw, LoaderCircle, ExternalLink, ChevronUp, ChevronDown, X, AlertTriangle, CheckSquare, ClipboardPaste, Copy, Search } from 'lucide-vue-next';
import { SearchAddon, type ISearchOptions } from '@xterm/addon-search';
import { usePtyStream } from '@/composables/usePtyStream';
import type { ProcessLifecycleStatus, CommandHistory } from '@/types/models';
import { useTransfers } from '@/composables/useTransfers';
import { ipcClient } from '@/ipc/client';
import { useSuggestions } from '@/composables/useSuggestions';
import { matchesBinding, setSuggestScope, useKeyCommand } from '@/keybindings/dispatcher';

const props = withDefaults(
  defineProps<{
    commandId: number;
    commandName: string;
    runEventId?: string;
    pid?: number;
    processStatus?: ProcessLifecycleStatus;
    shellKind?: string;
    historyLevel?: number;
    ghostTextEnabled?: boolean;
    fontFamily?: string;
    fontSize?: number;
    restarting?: boolean;
    hideToolbar?: boolean;
    cwd?: string;
  }>(),
  {
    processStatus: 'idle',
    fontFamily: 'JetBrains Mono',
    fontSize: 13,
    restarting: false,
    hideToolbar: false,
  }
);

// Nerd Font icons from prompt themes (oh-my-posh) fall back to the bundled
// glyph-only font, whatever terminal font the user picked.
const terminalFontFamily = computed(() =>
  `'${props.fontFamily.replace(/'/g, '')}', 'Symbols Nerd Font Mono', monospace`,
);

const ghostFontStyle = computed(() => ({
  fontFamily: terminalFontFamily.value,
  fontSize: `${props.fontSize}px`,
}));

// xterm measures the cell size from the font when it opens or when the font
// option changes; measuring a font that is still loading makes glyphs overlap.
const loadTerminalFonts = async () => {
  if (!document.fonts) return;
  const size = `${props.fontSize}px`;
  await Promise.all([
    document.fonts.load(`${size} '${props.fontFamily.replace(/'/g, '')}'`),
    document.fonts.load(`${size} 'Symbols Nerd Font Mono'`, ''),
  ]).catch(() => undefined);
};

watch(() => [props.fontFamily, props.fontSize], async () => {
  if (!term) return;
  await loadTerminalFonts();
  if (!term) return;
  term.options.fontFamily = terminalFontFamily.value;
  term.options.fontSize = props.fontSize;
  fitAddon?.fit();
  updateSuggestionPosition();
});

const emit = defineEmits<{
  (e: 'stop-process', id: number): void;
  (e: 'restart-process', id: number): void;
  (e: 'cwd-change', cwd: string): void;
  (e: 'title-change', title: string): void;
  (e: 'phase-change', phase: 'prompt' | 'input' | 'running'): void;
  (e: 'data', data: string): void;
}>();

const reconnecting = ref(false);
const handleReconnectSsh = async () => {
  if (!props.runEventId) return;
  reconnecting.value = true;
  try {
    await ipcClient.sshTerminalReconnect(props.runEventId);
  } catch (e) {
    console.error('[XtermPane] Không thể kết nối lại SSH:', e);
  } finally {
    reconnecting.value = false;
  }
};

const terminalElement = ref<HTMLDivElement | null>(null);
let term: Terminal | null = null;
let fitAddon: FitAddon | null = null;
let resizeObserver: ResizeObserver | null = null;
let resizeDebounceTimer: ReturnType<typeof setTimeout> | null = null;
let lastSyncedCols = 0;
let lastSyncedRows = 0;
let unsubscribePty: (() => void) | null = null;
let renderDisposable: { dispose: () => void } | null = null;
let writeParsedDisposable: { dispose: () => void } | null = null;
let suggestionFrame: number | undefined;
// Output-driven refreshes run on every shell redraw; only move the popup
// selection back to the top when the typed line actually changed.
let lastSuggestionQuery: string | undefined;
// ↑/↓ on a partly typed line only change the ghost text (the typed text stays
// the command): the history entries of this shell that start with the typed
// text, newest first, and the one currently shown.
let ghostCandidates: CommandHistory[] = [];
let ghostIndex = 0;
let ghostQuery: string | undefined;
const terminalError = ref('');
const suggestionText = ref('');
const suggestionPopup = ref(false);
watch([suggestionPopup, suggestionText], ([isOpen, text]) => {
  setSuggestScope(terminalElement.value, Boolean(isOpen || text));
});

const isWritableTerminal = computed(() => {
  return props.shellKind !== 'agent' && props.processStatus === 'running';
});

const isPaneFocused = (): boolean => {
  return Boolean(
    terminalElement.value &&
    (terminalElement.value === document.activeElement ||
      (document.activeElement && terminalElement.value.contains(document.activeElement)))
  );
};

const handleTerminalKeydown = (e: KeyboardEvent) => {
  if ((e.ctrlKey || e.metaKey) && (e.key === 'c' || e.key === 'C')) {
    if (term?.hasSelection()) {
      const selection = term.getSelection();
      if (selection) {
        void ipcClient.writeClipboardText(selection).catch(console.error);
        e.preventDefault();
        e.stopPropagation();
      }
    }
  }
};

const contextMenu = ref({
  visible: false,
  x: 0,
  y: 0,
});
const contextMenuEl = ref<HTMLElement | null>(null);

const placeContextMenu = async (clientX: number, clientY: number) => {
  await nextTick();
  const el = contextMenuEl.value;
  if (!el) return;
  const { innerWidth: vw, innerHeight: vh } = window;
  const { offsetWidth: mw, offsetHeight: mh } = el;
  let x = clientX;
  let y = clientY;
  if (x + mw > vw - 8) x = Math.max(8, vw - mw - 8);
  if (y + mh > vh - 8) y = Math.max(8, vh - mh - 8);
  contextMenu.value.x = x;
  contextMenu.value.y = y;
};

const openTerminalContextMenu = (event: MouseEvent) => {
  contextMenu.value = {
    visible: true,
    x: event.clientX,
    y: event.clientY,
  };
  void placeContextMenu(event.clientX, event.clientY);
  setupContextMenuListeners(true);
};

const closeTerminalContextMenu = () => {
  contextMenu.value.visible = false;
  setupContextMenuListeners(false);
};

const handleMenuCopy = () => {
  if (term?.hasSelection()) {
    const sel = term.getSelection();
    if (sel) void ipcClient.writeClipboardText(sel).catch(console.error);
  }
  closeTerminalContextMenu();
};

const handleMenuPaste = () => {
  if (isWritableTerminal.value) {
    void ipcClient.readClipboardText()
      .then((text) => {
        if (text) pasteText(text);
      })
      .catch((error) => {
        console.error(error);
        useTransfers().notify(error instanceof Error ? error.message : String(error), 'error');
      });
  }
  closeTerminalContextMenu();
};

const handleMenuSelectAll = () => {
  term?.selectAll();
  closeTerminalContextMenu();
};

const handleMenuClear = () => {
  handleClear();
  closeTerminalContextMenu();
};

const handleMenuFind = () => {
  openSearch();
  closeTerminalContextMenu();
};

const onPointerDownOutside = (e: PointerEvent) => {
  if (contextMenuEl.value && !contextMenuEl.value.contains(e.target as Node)) {
    closeTerminalContextMenu();
  }
};

const onContextMenuKeyDown = (e: KeyboardEvent) => {
  if (e.key === 'Escape') closeTerminalContextMenu();
};

let menuListening = false;
const setupContextMenuListeners = (enable: boolean) => {
  if (enable === menuListening) return;
  menuListening = enable;
  if (enable) {
    setTimeout(() => {
      window.addEventListener('pointerdown', onPointerDownOutside, { capture: true });
      window.addEventListener('keydown', onContextMenuKeyDown, { capture: true });
      window.addEventListener('blur', closeTerminalContextMenu);
      window.addEventListener('resize', closeTerminalContextMenu);
    });
  } else {
    window.removeEventListener('pointerdown', onPointerDownOutside, { capture: true });
    window.removeEventListener('keydown', onContextMenuKeyDown, { capture: true });
    window.removeEventListener('blur', closeTerminalContextMenu);
    window.removeEventListener('resize', closeTerminalContextMenu);
  }
};

useKeyCommand('terminal.toggleSuggest', () => {
  if (!isPaneFocused()) return;
  suggestionPopup.value = !suggestionPopup.value;
  lastSuggestionQuery = undefined;
  if (suggestionPopup.value) void refreshSuggestions();
});

useKeyCommand('terminal.copy', () => {
  if (!isPaneFocused() || !term?.hasSelection()) return;
  void ipcClient.writeClipboardText(term.getSelection()).catch(console.error);
});

useKeyCommand('terminal.paste', () => {
  if (!isPaneFocused()) return;
  void ipcClient.readClipboardText()
    .then((text) => { if (text) pasteText(text); })
    .catch((error) => {
      console.error(error);
      useTransfers().notify(error instanceof Error ? error.message : String(error), 'error');
    });
});

useKeyCommand('terminal.find', () => {
  if (!isPaneFocused()) return;
  openSearch();
});

useKeyCommand('terminal.kill', () => {
  if (!isPaneFocused() || props.processStatus !== 'running') return;
  emit('stop-process', props.commandId);
});

const searchOpen = ref(false);
const searchQuery = ref('');
const searchCaseSensitive = ref(false);
const searchRegex = ref(false);
const searchResult = ref<{ index: number; count: number } | null>(null);
const searchInput = ref<HTMLInputElement | null>(null);
let searchAddon: SearchAddon | undefined;

const SEARCH_DECORATIONS: ISearchOptions['decorations'] = {
  matchBackground: '#74479166',
  matchOverviewRuler: '#a855f7',
  activeMatchBackground: '#f59e0b99',
  activeMatchColorOverviewRuler: '#f59e0b',
};

const runSearch = (direction: 'next' | 'previous', incremental = false) => {
  if (!searchAddon) return;
  const query = searchQuery.value;
  if (!query) {
    searchAddon.clearDecorations();
    searchResult.value = null;
    return;
  }
  const options: ISearchOptions = {
    caseSensitive: searchCaseSensitive.value,
    regex: searchRegex.value,
    incremental,
    decorations: SEARCH_DECORATIONS,
  };
  try {
    if (direction === 'next') searchAddon.findNext(query, options);
    else searchAddon.findPrevious(query, options);
  } catch {
    // An unfinished regex such as "(" while typing.
    searchAddon.clearDecorations();
    searchResult.value = { index: -1, count: 0 };
  }
};

watch([searchQuery, searchCaseSensitive, searchRegex], () => runSearch('next', true));

const searchCountLabel = computed(() => {
  const result = searchResult.value;
  if (!searchQuery.value || !result) return '';
  if (result.count === 0) return 'Không có';
  if (result.index < 0) return `${result.count}+`;
  return `${result.index + 1}/${result.count}`;
});

const openSearch = () => {
  const selection = term?.getSelection() ?? '';
  if (selection && !selection.includes('\n')) searchQuery.value = selection;
  searchOpen.value = true;
  void nextTick(() => {
    searchInput.value?.focus();
    searchInput.value?.select();
    runSearch('next', true);
  });
};

const closeSearch = () => {
  searchOpen.value = false;
  searchAddon?.clearDecorations();
  searchResult.value = null;
  focusTerminal();
};

const handleSearchKeydown = (event: KeyboardEvent) => {
  if (event.isComposing) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    closeSearch();
  } else if (event.key === 'Enter') {
    event.preventDefault();
    runSearch(event.shiftKey ? 'previous' : 'next');
  }
};

useKeyCommand('terminal.acceptSuggestWord', () => {
  if (!isPaneFocused()) return;
  if (!suggestionText.value) return;
  const word = suggestionText.value.match(/^\s*\S+\s*/)?.[0] || suggestionText.value;
  acceptSuggestion(currentInput() + word);
});
const suggestionItems = ref<CommandHistory[]>([]);
const suggestionIndex = ref(0);
// A recalled command may span several lines (`\` continuations, heredocs):
// the first continues at the cursor, the rest start at column 0 of the rows
// below, like the shell draws them.
const suggestionFirstLine = computed(() => suggestionText.value.split('\n')[0]);
const suggestionRest = computed(() => suggestionText.value.split('\n').slice(1).join('\n'));
const suggestionRestPosition = ref<{ left: string; top: string; lineHeight?: string; maxWidth?: string }>({ left: '0px', top: '0px' });
const suggestionPosition = ref<{ left: string; top: string; height?: string; lineHeight?: string; maxWidth?: string }>({ left: '18px', top: '12px' });
const popupPosition = ref({ left: '14px', top: '12px' });
let promptMarker: ReturnType<Terminal['registerMarker']> | undefined;
let promptColumn = 0;
// Some prompts (oh-my-posh, starship right_format) paint status text on the
// same row, then restore the cursor to the input column. Remember where that
// pre-existing right-side text begins so it is not treated as user input.
let rightPromptStartColumn: number | undefined;
let currentCwd: string | undefined = props.cwd;
let shellPhase: 'prompt' | 'input' | 'running' = 'prompt';

watch(() => props.cwd, (newCwd) => {
  if (newCwd && !currentCwd) {
    currentCwd = newCwd;
  }
});

function setShellPhase(next: 'prompt' | 'input' | 'running') {
  if (shellPhase === next) return;
  shellPhase = next;
  emit('phase-change', next);
}
let bracketedPaste = false;
let isPasting = false;
let composing = false;
// Level 2 fallback: in browser mock or before the shell echoes back,
// marker B might not yet contain the line just typed when onData receives Enter.
// This shadow buffer is only used when the marker cannot be read; the native backend re-validates the command.
let inputShadow = '';
let inputScanTimer: number | undefined;
let compositionTarget: HTMLTextAreaElement | null = null;
let onCompositionStart: (() => void) | undefined;
let onCompositionEnd: (() => void) | undefined;
let onCompositionCancel: (() => void) | undefined;
let onOrphanCompositionInput: ((event: InputEvent) => void) | undefined;

const { subscribePty, sendInput, resize, reattachBuffer } = usePtyStream();
const { loadHistory, findSuggestions, findFuzzySuggestions, findHistoryEntries } = useSuggestions(() => {
  void refreshSuggestions();
});

let historyNavigationIndex = -1;
let historyNavigationPrefix = '';
let historyNavigationOriginal = '';
let historyNavigationSent = '';
let historyNavigationRows: CommandHistory[] = [];

const isMac = typeof navigator !== 'undefined' && /Mac|iPod|iPhone|iPad/.test(navigator.platform);
const linkTooltip = ref<{
  visible: boolean;
  url: string;
  x: number;
  y: number;
  ctrlNeeded: boolean;
}>({
  visible: false,
  url: '',
  x: 0,
  y: 0,
  ctrlNeeded: false,
});
const isCtrlPressed = ref(false);
let ctrlNoticeTimer: number | undefined;
let webLinksAddon: WebLinksAddon | null = null;

const tooltipStyle = computed(() => {
  const x = Math.min(Math.max(linkTooltip.value.x, 120), window.innerWidth - 120);
  const y = Math.max(linkTooltip.value.y - 12, 32);
  return {
    left: `${x}px`,
    top: `${y}px`,
  };
});

const showLinkTooltip = (event: MouseEvent, text: string) => {
  if (ctrlNoticeTimer) clearTimeout(ctrlNoticeTimer);
  isCtrlPressed.value = event.ctrlKey || event.metaKey;
  linkTooltip.value = {
    visible: true,
    url: text,
    x: event.clientX,
    y: event.clientY,
    ctrlNeeded: false,
  };
};

const hideLinkTooltip = () => {
  if (ctrlNoticeTimer) clearTimeout(ctrlNoticeTimer);
  linkTooltip.value.visible = false;
  linkTooltip.value.ctrlNeeded = false;
};

const handleLinkClick = (event: MouseEvent, uri: string) => {
  if (event.ctrlKey || event.metaKey) {
    hideLinkTooltip();
    void ipcClient.openUrl(uri);
  } else {
    if (ctrlNoticeTimer) clearTimeout(ctrlNoticeTimer);
    linkTooltip.value = {
      visible: true,
      url: uri,
      x: event.clientX,
      y: event.clientY,
      ctrlNeeded: true,
    };
    ctrlNoticeTimer = window.setTimeout(() => {
      if (linkTooltip.value.ctrlNeeded) {
        linkTooltip.value.ctrlNeeded = false;
      }
    }, 2000);
  }
};

const handleWindowKeyDown = (e: KeyboardEvent) => {
  if (e.key === 'Control' || e.key === 'Meta') {
    isCtrlPressed.value = true;
  }
};

const handleWindowKeyUp = (e: KeyboardEvent) => {
  if (e.key === 'Control' || e.key === 'Meta') {
    isCtrlPressed.value = false;
  }
};

onMounted(async () => {
  emit('phase-change', shellPhase);
  if (!terminalElement.value) return;

  await loadTerminalFonts();
  if (!terminalElement.value) return;

  // Initialize xterm.js with dark theme matching brand palette
  term = new Terminal({
    // term.unicode (used for the Unicode 11 width tables below) is a
    // proposed API and throws without this.
    allowProposedApi: true,
    fontFamily: terminalFontFamily.value,
    fontSize: props.fontSize,
    lineHeight: 1.4,
    cursorBlink: props.shellKind !== 'agent',
    // Agent logs (SCR-09) are read-only.
    disableStdin: props.shellKind === 'agent',
    cursorStyle: 'block',
    cursorInactiveStyle: 'block',
    // A PTY already turns `\n` into CRLF (onlcr) for programs that want it.
    // TUIs such as agy switch that off and move the cursor down with a bare
    // LF, keeping the column; turning it into CRLF here sent every redraw to
    // column 0 and scrambled the line being typed. Agent logs send CRLF.
    convertEol: false,
    theme: {
      background: '#0b0d13',
      foreground: '#f1f5f9',
      cursor: '#8956aa',
      cursorAccent: '#ffffff',
      selectionBackground: '#74479166',
      black: '#1a1e2b',
      red: '#ef4444',
      green: '#10b981',
      yellow: '#f59e0b',
      blue: '#3b82f6',
      magenta: '#a855f7',
      cyan: '#06b6d4',
      white: '#f8fafc',
      brightBlack: '#475569',
      brightRed: '#f87171',
      brightGreen: '#34d399',
      brightYellow: '#fbbf24',
      brightBlue: '#60a5fa',
      brightMagenta: '#c084fc',
      brightCyan: '#22d3ee',
      brightWhite: '#ffffff',
    },
  });

  fitAddon = new FitAddon();
  term.loadAddon(fitAddon);
  // xterm defaults to Unicode 6 widths, where emoji such as ✅ take one
  // column. TUIs (Claude Code/Ink, htop) lay them out as two, so their
  // in-place redraws land one column off per emoji and overwrite each other.
  term.loadAddon(new Unicode11Addon());
  term.unicode.activeVersion = '11';
  searchAddon = new SearchAddon();
  searchAddon.onDidChangeResults(({ resultIndex, resultCount }) => {
    searchResult.value = { index: resultIndex, count: resultCount };
  });
  term.loadAddon(searchAddon);

  webLinksAddon = new WebLinksAddon(
    (event: MouseEvent, uri: string) => {
      handleLinkClick(event, uri);
    },
    {
      hover: (event: MouseEvent, text: string) => {
        showLinkTooltip(event, text);
      },
      leave: () => {
        hideLinkTooltip();
      },
    },
  );
  term.loadAddon(webLinksAddon);

  term.open(terminalElement.value);
  fitAddon.fit();
  term.focus();
  window.addEventListener('keydown', handleWindowKeyDown, { passive: true });
  window.addEventListener('keyup', handleWindowKeyUp, { passive: true });
  window.setTimeout(() => {
    term?.focus();
  }, 50);
  compositionTarget = term.element?.querySelector<HTMLTextAreaElement>('.xterm-helper-textarea') || null;
  if (compositionTarget) {
    // xterm styles its helper textarea `white-space: nowrap`, so WebKitGTK
    // keeps a run of spaces visible by rewriting one of them as U+00A0 when
    // the next space is typed. xterm diffs that textarea to find what the IME
    // inserted; the rewritten old space breaks the diff and xterm resends the
    // whole textarea (everything typed since the last Enter). `pre` keeps
    // spaces as typed.
    compositionTarget.style.whiteSpace = 'pre';
    onCompositionStart = () => {
      composing = true;
      suggestionText.value = '';
      suggestionPopup.value = false;
    };
    onCompositionEnd = () => {
      composing = false;
      if (inputScanTimer) clearTimeout(inputScanTimer);
      inputScanTimer = window.setTimeout(() => {
        void refreshSuggestions();
      }, 0);
    };
    onCompositionCancel = onCompositionEnd;
    compositionTarget.addEventListener('compositionstart', onCompositionStart);
    compositionTarget.addEventListener('compositionend', onCompositionEnd);
    compositionTarget.addEventListener('compositioncancel', onCompositionCancel);
    // ibus-unikey on WebKitGTK commits punctuation, and the space after it,
    // as a composition with no compositionstart: beforeinput
    // insertFromComposition, input, compositionend. xterm then reads the
    // committed text from the start of the previous word's composition and
    // sends that word again ("là , à ,"). Announcing the missing start before
    // the text lands gives xterm the right position; its own bookkeeping then
    // sends the character once.
    const helperTextarea = compositionTarget;
    onOrphanCompositionInput = (event: InputEvent) => {
      if (composing || !(event.inputType === 'insertFromComposition' || event.isComposing)) return;
      helperTextarea.dispatchEvent(new CompositionEvent('compositionstart', { data: '' }));
    };
    compositionTarget.addEventListener('beforeinput', onOrphanCompositionInput);
  }
  renderDisposable = term.onRender(() => updateSuggestionPosition());
  // Like zsh-autosuggestions, derive the suggestion from the line the shell
  // actually drew. Refreshing on a timer after a keystroke could read the
  // line before the shell echoed it and paint a stale suggestion over it.
  writeParsedDisposable = term.onWriteParsed(() => scheduleSuggestionRefresh());
  // Programs (claude, vim, oh-my-zsh's termsupport…) set the window title
  // with OSC 0/2; the tab shows it the way a desktop terminal would.
  term.onTitleChange((title) => {
    emit('title-change', title.replace(/[\u0000-\u001f\u007f-\u009f]/g, '').trim().slice(0, 200));
  });

  await loadHistory();

  // OSC 7 (`file://host/path`): the folder a shell reports on its own, e.g.
  // on a server where our shell integration is not installed. It lets a file
  // dropped on an SSH terminal land in the folder the user is in.
  term.parser.registerOscHandler(7, (data) => {
    const match = /^file:\/\/[^/]*(\/.*)$/.exec(data.trim());
    if (match) {
      try {
        currentCwd = decodeURIComponent(match[1]);
        emit('cwd-change', currentCwd);
      } catch {
        // Not valid percent-encoding: ignore it.
      }
    }
    return true;
  });

  term.parser.registerOscHandler(633, (data) => {
    const separator = data.indexOf(';');
    const kind = separator === -1 ? data : data.slice(0, separator);
    const payload = separator === -1 ? '' : data.slice(separator + 1);
    if (kind === 'A') {
      setShellPhase('prompt');
      inputShadow = '';
      rightPromptStartColumn = undefined;
      resetHistoryNavigation();
      resetGhostCycle();
      suggestionText.value = '';
      suggestionPopup.value = false;
    } else if (kind === 'B') {
      promptMarker?.dispose();
      promptMarker = term?.registerMarker(0);
      promptColumn = term?.buffer.active.cursorX ?? 0;
      rightPromptStartColumn = findRightPromptStartColumn(promptMarker?.line, promptColumn);
      inputShadow = '';
      resetHistoryNavigation();
      setShellPhase('input');
      term?.write('\x1b[?25h');
    } else if (kind === 'C') {
      setShellPhase('running');
      suggestionText.value = '';
      suggestionPopup.value = false;
    } else if (kind === 'D') {
      setShellPhase('prompt');
    } else if (kind === 'P' && payload.startsWith('Cwd=')) {
      currentCwd = decodeOsc(payload.slice(4));
      emit('cwd-change', currentCwd);
    }
    return true;
  });

  // xterm emits onData after onKey. preventDefault() alone therefore still
  // forwards popup shortcuts (or Ctrl+Space) to the shell. Returning false
  // here prevents xterm from translating those browser events into PTY data;
  // the custom handler also owns the action because xterm will not emit
  // onKey for an event it is told not to process.
  term.attachCustomKeyEventHandler((event) => {
    if (event.type !== 'keydown') return true;

    // Ctrl+C with selection copies instead of interrupting/sending ^C
    if ((event.ctrlKey || event.metaKey) && (event.key === 'c' || event.key === 'C')) {
      if (term?.hasSelection()) {
        const sel = term.getSelection();
        if (sel) {
          void ipcClient.writeClipboardText(sel).catch(console.error);
          return false;
        }
      }
    }

    // Check with unified keybindings dispatcher first.
    // If the event matches a registered action, return false so xterm
    // does not translate it into PTY data (e.g. ^N or ESC ^R).
    if (matchesBinding(event)) {
      return false;
    }
    if (suggestionPopup.value && event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      suggestionPopup.value = false;
      return false;
    }
    if (suggestionPopup.value && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
      event.preventDefault();
      event.stopPropagation();
      const delta = event.key === 'ArrowDown' ? 1 : -1;
      suggestionIndex.value = Math.max(0, Math.min(
        Math.max(0, suggestionItems.value.length - 1),
        suggestionIndex.value + delta,
      ));
      return false;
    }
    if (suggestionPopup.value && event.key === 'Enter') {
      event.preventDefault();
      event.stopPropagation();
      if (suggestionItems.value.length) {
        acceptSuggestion(suggestionItems.value[suggestionIndex.value]?.command_line || '');
      }
      return false;
    }
    if ((event.key === 'ArrowUp' || event.key === 'ArrowDown')
      && !event.ctrlKey && !event.altKey && !event.metaKey
      && (props.historyLevel === 1 || props.historyLevel === 2)
      && cursorIsOnPromptLogicalLine()
      && cursorIsAtInputEnd()) {
      const direction = event.key === 'ArrowUp' ? 1 : -1;
      if (props.ghostTextEnabled && historyNavigationIndex === -1 && currentInput().trim()) {
        // Like zsh: "rc" + ↑ shows the next older entry starting with "rc" as
        // ghost text; ↓ goes back towards the newest. The line is untouched
        // and the key never reaches the shell, whose ↑ would replace it.
        event.preventDefault();
        event.stopPropagation();
        cycleGhost(direction);
        return false;
      }
      if (navigateHistory(direction)) {
        event.preventDefault();
        event.stopPropagation();
        return false;
      }
    }
    if (suggestionText.value && (
      event.key === 'End'
      || event.key === 'ArrowRight'
    )) {
      event.preventDefault();
      event.stopPropagation();
      acceptSuggestion(currentInput() + suggestionText.value);
      return false;
    }
    return true;
  });

  // Forward keyboard input to Rust PTY
  term.onData((typed) => {
    // WebKitGTK can hand over a space committed by an IME (ibus) as U+00A0.
    // No shell splits words on it ("cd\u00a0/x" is one word), so typed input
    // gets a plain space; pasted text is kept as is.
    const data = isPasting || bracketedPaste || typed.includes('\x1b[200~')
      ? typed
      : typed.replace(/\u00a0/g, ' ');
    emit('data', data);
    // ConPTY focus reporting is terminal protocol traffic, not user editing.
    // Do not lose the ↑/↓ position when the app window is refocused.
    if (!isFocusReport(data)) resetHistoryNavigation();
    if (data.includes('\x1b[200~')) bracketedPaste = true;
    if (data.includes('\x1b[201~')) bracketedPaste = false;
    const levelTwoEnter = props.historyLevel === 2
      && shellPhase === 'input'
      && !composing
      && /[\r\n]/.test(data);
    const shadowAtEnter = levelTwoEnter
      ? inputShadow
      : '';
    if (props.historyLevel === 2 && !composing) {
      updateInputShadow(data);
    }
    const typedLineAtEnter = levelTwoEnter
      ? readInputFromMarker(true)
      : '';
    if (levelTwoEnter) {
      // Level 2 has no shell-side C marker. Once Enter is sent, suspend
      // recording until the next prompt boundary; this avoids saving every
      // Enter pressed inside a running REPL or password prompt as a command.
      setShellPhase('running');
      window.setTimeout(() => {
        // The shell may have emitted D/A/B and replaced promptMarker before
        // this delayed callback runs. Prefer the line captured before Enter;
        // only fall back to the current marker when xterm had not echoed yet.
        const commandLine = typedLineAtEnter || shadowAtEnter || readInputFromMarker(true);
        if (commandLine.trim()) {
          void ipcClient.recordTypedHistory(props.runEventId || '', commandLine, currentCwd).then(() => {
            void refreshSuggestions();
          }).catch(() => undefined);
        }
      }, 75);
    }
    void sendInput(props.commandId, data, props.runEventId).catch((error) => {
      terminalError.value = String(error);
      console.error('[XtermPane] Không thể gửi input tới PTY:', error);
    });
  });

  // Subscribe to PTY byte stream
  unsubscribePty = subscribePty(props.commandId, (chunk) => {
    term?.write(chunk);
  });

  // Replay recent output from in-memory ring buffer
  await handleReattach();
  if (!terminalElement.value || !term) return;
  focusTerminal();

  const syncPtySize = (immediate = false) => {
    if (!fitAddon || !term || !terminalElement.value) return;

    const doFitAndResize = () => {
      if (!fitAddon || !term || !terminalElement.value) return;
      const rect = terminalElement.value.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;

      try {
        fitAddon.fit();
        updateSuggestionPosition();
      } catch (err) {
        console.warn('[XtermPane] fitAddon.fit error:', err);
        return;
      }

      // Only notify PTY if cols or rows actually changed
      if (term.cols === lastSyncedCols && term.rows === lastSyncedRows) {
        return;
      }

      lastSyncedCols = term.cols;
      lastSyncedRows = term.rows;

      void resize(props.commandId, term.cols, term.rows, props.runEventId).catch((error) => {
        terminalError.value = String(error);
      });
    };

    if (immediate) {
      if (resizeDebounceTimer) {
        clearTimeout(resizeDebounceTimer);
        resizeDebounceTimer = null;
      }
      doFitAndResize();
    } else {
      if (resizeDebounceTimer) {
        clearTimeout(resizeDebounceTimer);
      }
      resizeDebounceTimer = setTimeout(doFitAndResize, 120);
    }
  };

  // Auto-fit terminal and sync cols/rows with PTY (debounced to avoid staircase prompt redraw during drag resize)
  syncPtySize(true);

  // On a remount the replayed ring buffer is the tail of a byte stream, so a
  // full-screen program (htop, Claude Code) is left half drawn and, drawing
  // only what changes, never clears the rest. A size change makes it repaint
  // everything (SIGWINCH); a newly opened terminal is left alone so the
  // shell does not print its prompt twice.
  const remounted = markSessionShown(props.runEventId || String(props.commandId));
  if (remounted && props.processStatus === 'running' && term.rows > 2) {
    const { cols, rows } = term;
    void resize(props.commandId, cols, rows - 1, props.runEventId)
      .then(() => resize(props.commandId, cols, rows, props.runEventId))
      .catch(() => undefined);
  }

  resizeObserver = new ResizeObserver(() => {
    syncPtySize(false);
  });
  resizeObserver.observe(terminalElement.value);
});

onBeforeUnmount(() => {
  setupContextMenuListeners(false);
  setSuggestScope(terminalElement.value, false);
  window.removeEventListener('keydown', handleWindowKeyDown);
  window.removeEventListener('keyup', handleWindowKeyUp);
  if (ctrlNoticeTimer) clearTimeout(ctrlNoticeTimer);
  webLinksAddon?.dispose();
  if (inputScanTimer) clearTimeout(inputScanTimer);
  if (compositionTarget) {
    if (onCompositionStart) compositionTarget.removeEventListener('compositionstart', onCompositionStart);
    if (onCompositionEnd) compositionTarget.removeEventListener('compositionend', onCompositionEnd);
    if (onCompositionCancel) compositionTarget.removeEventListener('compositioncancel', onCompositionCancel);
    if (onOrphanCompositionInput) compositionTarget.removeEventListener('beforeinput', onOrphanCompositionInput);
  }
  renderDisposable?.dispose();
  writeParsedDisposable?.dispose();
  if (suggestionFrame !== undefined) cancelAnimationFrame(suggestionFrame);
  promptMarker?.dispose();
  if (unsubscribePty) unsubscribePty();
  if (resizeDebounceTimer) {
    clearTimeout(resizeDebounceTimer);
    resizeDebounceTimer = null;
  }
  if (resizeObserver) resizeObserver.disconnect();
  if (term) {
    term.dispose();
    term = null;
  }
});

// One pass, like osc.rs `unescape`: decoding `\xHH` first read the `\\x41`
// of `C:\\x41…` as an escape, and `\\` afterwards collapsed the two
// backslashes of a decoded `\\wsl.localhost` share into one.
const decodeOsc = (value: string) => value.replace(/\\(?:x([0-9a-fA-F]{2})|\\)/g, (_, hex?: string) =>
  hex ? String.fromCharCode(Number.parseInt(hex, 16)) : '\\');

const updateInputShadow = (data: string) => {
  // Bracketed paste contains the actual payload between two escape markers.
  // Do not feed the control sequence itself into the history fallback.
  const pasted = data.match(/\x1b\[200~([\s\S]*?)\x1b\[201~/);
  if (pasted) {
    inputShadow += pasted[1].replace(/[\r\n]+/g, '\n');
    return;
  }
  if (data.includes('\x1b')) return;

  for (const character of data) {
    if (character === '\r' || character === '\n') {
      inputShadow = '';
    } else if (character === '\u007f' || character === '\b') {
      inputShadow = Array.from(inputShadow).slice(0, -1).join('');
    } else if (character === '\u0015') {
      inputShadow = '';
    } else if (character === '\u0017') {
      inputShadow = inputShadow.replace(/\s+$/, '').replace(/\S+$/, '');
    } else if (character === '\u0003' || character === '\u0004') {
      inputShadow = '';
    } else if (character >= ' ') {
      inputShadow += character;
    }
  }
};

const readInputFromMarker = (readToLineEnd = false) => {
  if (!term || !promptMarker) return '';
  const buffer = term.buffer.active;
  const end = buffer.baseY + buffer.cursorY;
  const start = promptMarker.line;
  if (start < 0 || end < start) return '';
  const lines: string[] = [];
  for (let line = start; line <= end; line += 1) {
    const startColumn = line === start ? promptColumn : 0;
    const cursorEnd = line === end && !readToLineEnd ? buffer.cursorX : term.cols;
    // If the cursor has not crossed the right prompt, cap the first line at
    // the column where that prompt was painted. Once input overwrites it, the
    // cursor position becomes the authoritative end of the input.
    const endColumn = line === start
      && rightPromptStartColumn !== undefined
      && buffer.cursorX <= rightPromptStartColumn
      ? Math.min(cursorEnd, rightPromptStartColumn)
      : cursorEnd;
    const text = buffer.getLine(line)?.translateToString(true, startColumn, endColumn) || '';
    lines.push(text);
  }
  // Up to the cursor every cell is typed input, trailing spaces included:
  // trimming "cd " to "cd" made accepting the suggestion for "cd /x" send
  // " /x" after the typed space. Reading to the line end picks up blank
  // cells past the input, so only that form is trimmed.
  const input = lines.join('');
  return readToLineEnd ? input.trimEnd() : input;
};

const currentInput = () => {
  const markerInput = readInputFromMarker();
  // Level 2 shells can echo a character after the key event that caused the
  // suggestion refresh. Keep the shadow only as a fallback so shell-side
  // readline edits still remain authoritative whenever xterm has content.
  return markerInput || (props.historyLevel === 2 ? inputShadow : '');
};

const resetGhostCycle = () => {
  ghostCandidates = [];
  ghostIndex = 0;
  ghostQuery = undefined;
};

const resetHistoryNavigation = () => {
  historyNavigationIndex = -1;
  historyNavigationPrefix = '';
  historyNavigationOriginal = '';
  historyNavigationSent = '';
  historyNavigationRows = [];
};

const replaceCurrentInput = (replacement: string, currentOverride?: string) => {
  const current = currentOverride ?? currentInput();
  const erase = '\x7f'.repeat(Array.from(current).length);
  historyNavigationSent = replacement;
  if (props.historyLevel === 2) inputShadow = replacement;
  void sendInput(props.commandId, `${erase}${asEditableInput(replacement)}`, props.runEventId);
  suggestionText.value = '';
  suggestionPopup.value = false;
};

const navigateHistory = (direction: 1 | -1) => {
  if (composing || bracketedPaste || shellPhase !== 'input') return false;
  if (inputScanTimer) clearTimeout(inputScanTimer);

  if (historyNavigationIndex === -1) {
    if (direction < 0) return false;
    historyNavigationOriginal = currentInput();
    historyNavigationPrefix = historyNavigationOriginal;
    historyNavigationRows = findHistoryEntries(historyNavigationPrefix, props.shellKind);
    if (!historyNavigationRows.length) return false;
    historyNavigationIndex = 0;
    replaceCurrentInput(historyNavigationRows[historyNavigationIndex].command_line, historyNavigationOriginal);
  } else {
    const nextIndex = historyNavigationIndex + direction;
    if (nextIndex < 0) {
      historyNavigationIndex = -1;
      replaceCurrentInput(historyNavigationOriginal, historyNavigationSent);
      return true;
    }
    historyNavigationIndex = Math.min(nextIndex, historyNavigationRows.length - 1);
    replaceCurrentInput(historyNavigationRows[historyNavigationIndex].command_line, historyNavigationSent);
  }

  return true;
};

const isFocusReport = (data: string) => data.length > 0
  && data.replace(/\x1b\[I|\x1b\[O/g, '') === '';

const cursorIsOnPromptLogicalLine = () => {
  if (!term || !promptMarker) return false;
  const buffer = term.buffer.active;
  const cursorLine = buffer.baseY + buffer.cursorY;
  for (let line = promptMarker.line + 1; line <= cursorLine; line += 1) {
    if (!buffer.getLine(line)?.isWrapped) return false;
  }
  return cursorLine >= promptMarker.line;
};

const cycleGhost = (direction: 1 | -1) => {
  if (!ghostCandidates.length || suggestionPopup.value) return;
  ghostIndex = Math.max(0, Math.min(ghostIndex + direction, ghostCandidates.length - 1));
  showGhost(currentInput());
};

const showGhost = (current: string) => {
  const entry = ghostCandidates[ghostIndex];
  suggestionText.value = entry ? entry.command_line.slice(current.length) : '';
  updateSuggestionPosition();
};

const scheduleSuggestionRefresh = () => {
  if (suggestionFrame !== undefined || shellPhase !== 'input') return;
  suggestionFrame = requestAnimationFrame(() => {
    suggestionFrame = undefined;
    void refreshSuggestions();
  });
};

const refreshSuggestions = async () => {
  // zsh clears the suggestion while ↑/↓ walk the history and shows it again
  // once the user edits the recalled line.
  if (historyNavigationIndex !== -1) {
    suggestionText.value = '';
    return;
  }
  if (!term || !props.ghostTextEnabled || shellPhase !== 'input' || composing || bracketedPaste || term.buffer.active.type === 'alternate') {
    suggestionText.value = '';
    suggestionItems.value = [];
    return;
  }
  if (!cursorIsAtInputEnd()) {
    suggestionText.value = '';
    suggestionItems.value = [];
    return;
  }
  const current = currentInput();
  const candidates = suggestionPopup.value
    ? findFuzzySuggestions(current, currentCwd, props.shellKind)
    : findSuggestions(current, currentCwd, props.shellKind);
  suggestionItems.value = candidates
    // A different cwd lowers the rank; it must not hide otherwise useful
    // global history. Template definitions remain discoverable only when the
    // command is concrete, since terminal input cannot fill {{params}}.
    .filter((row) => !(row.source === 'template' && /\{\{[^}]+\}\}/.test(row.command_line)))
    .slice(0, 8);
  if (current !== lastSuggestionQuery) suggestionIndex.value = 0;
  lastSuggestionQuery = current;
  // The ghost text is what ↑ would recall first: the newest entry of this
  // shell's history with the typed prefix (zsh-autosuggestions "history"
  // strategy). Other shells and saved commands are only a fallback.
  if (current !== ghostQuery) {
    ghostQuery = current;
    ghostIndex = 0;
    ghostCandidates = current.trim()
      ? findHistoryEntries(current, props.shellKind).filter((row) => row.command_line !== current)
      : [];
  }
  if (ghostCandidates.length && !suggestionPopup.value) {
    showGhost(current);
    return;
  }
  const match = suggestionItems.value.find((row) => row.command_line.startsWith(current) && row.command_line !== current);
  suggestionText.value = match ? match.command_line.slice(current.length) : '';
  updateSuggestionPosition();
};

const cursorIsAtInputEnd = () => {
  if (!term) return false;
  const buffer = term.buffer.active;
  const cursorLine = buffer.baseY + buffer.cursorY;
  const currentLine = buffer.getLine(cursorLine);
  if (!currentLine) return false;

  const rightPromptBoundary = cursorLine === promptMarker?.line
    && rightPromptStartColumn !== undefined
    && buffer.cursorX <= rightPromptStartColumn
    ? rightPromptStartColumn
    : currentLine.length;
  for (let column = buffer.cursorX; column < rightPromptBoundary; column += 1) {
    // Prompts such as oh-my-posh pad the gap before a right prompt with real
    // space cells; only visible characters count as input after the cursor.
    if (/\S/.test(currentLine.getCell(column)?.getChars() || '')) return false;
  }
  // A wrapped command can continue on later buffer lines. Treat the cursor as
  // being at the end only when there is no input content after it anywhere in
  // the active buffer.
  for (let line = cursorLine + 1; line < buffer.length; line += 1) {
    if (buffer.getLine(line)?.translateToString(true)) return false;
  }
  return true;
};

const findRightPromptStartColumn = (lineNumber: number | undefined, fromColumn: number) => {
  if (!term || lineNumber === undefined) return undefined;
  const line = term.buffer.active.getLine(lineNumber);
  if (!line) return undefined;
  for (let column = fromColumn; column < line.length; column += 1) {
    const chars = line.getCell(column)?.getChars() || '';
    if (/\S/.test(chars)) return column;
  }
  return undefined;
};

const updateSuggestionPosition = () => {
  if (!term || !terminalElement.value || !promptMarker) return;
  const screen = term.element?.querySelector<HTMLElement>('.xterm-screen');
  if (!screen || term.cols <= 0 || term.rows <= 0) return;

  const activeBuffer = term.buffer.active;
  const viewportY = activeBuffer.viewportY;
  const cursorLine = activeBuffer.baseY + activeBuffer.cursorY;
  const row = cursorLine - viewportY;
  if (row < 0 || row >= term.rows) return;

  const screenRect = screen.getBoundingClientRect();
  const containerRect = terminalElement.value.getBoundingClientRect();

  const cellDimensions = (term as any)._core?._renderService?.dimensions?.css?.cell;
  const cellWidth = cellDimensions?.width || (screen.clientWidth / term.cols);
  const cellHeight = cellDimensions?.height || (screen.clientHeight / term.rows);

  const left = screenRect.left - containerRect.left + activeBuffer.cursorX * cellWidth;
  const top = screenRect.top - containerRect.top + row * cellHeight;
  if (
    cursorLine === promptMarker?.line
    && rightPromptStartColumn !== undefined
    && activeBuffer.cursorX <= rightPromptStartColumn
  ) {
    const availableColumns = Math.max(0, rightPromptStartColumn - activeBuffer.cursorX);
    suggestionPosition.value = {
      left: `${left}px`,
      top: `${top}px`,
      height: `${cellHeight}px`,
      lineHeight: `${cellHeight}px`,
      maxWidth: `${availableColumns * cellWidth}px`,
    };
  } else {
    suggestionPosition.value = {
      left: `${left}px`,
      top: `${top}px`,
      height: `${cellHeight}px`,
      lineHeight: `${cellHeight}px`,
      maxWidth: `${Math.max(0, term.cols - activeBuffer.cursorX) * cellWidth}px`,
    };
  }
  suggestionRestPosition.value = {
    left: `${screenRect.left - containerRect.left}px`,
    top: `${top + cellHeight}px`,
    lineHeight: `${cellHeight}px`,
    maxWidth: `${term.cols * cellWidth}px`,
  };
  popupPosition.value = { left: `${left}px`, top: `${top}px` };
};

// Newlines typed into a shell are Enter presses: the earlier lines of a
// multi-line command would be committed as continuation lines and could no
// longer be edited. Sent as a bracketed paste (when the shell asked for it)
// the whole text lands in the editing buffer, every line still editable.
const asEditableInput = (text: string) =>
  /[\r\n]/.test(text) && term?.modes.bracketedPasteMode
    ? `\x1b[200~${text}\x1b[201~`
    : text;

const acceptSuggestion = (commandLine: string) => {
  const current = currentInput();
  const remainder = commandLine.startsWith(current)
    ? commandLine.slice(current.length)
    : `\x7f`.repeat(Array.from(current).length) + commandLine;
  if (!remainder) return;
  if (props.historyLevel === 2) inputShadow = commandLine;
  void sendInput(props.commandId, asEditableInput(remainder), props.runEventId);
  suggestionText.value = '';
  suggestionPopup.value = false;
  resetGhostCycle();
};

const handleClear = () => {
  term?.clear();
};

const focusTerminal = () => {
  terminalElement.value?.focus();
  term?.focus();
  term?.write('\x1b[?25h');
};

const handleReattach = async () => {
  try {
    const data = await reattachBuffer(props.commandId, props.runEventId);
    if (term && data) {
      term.clear();
      term.write(data);
      term.write('\x1b[?25h');
    }
    terminalError.value = '';
  } catch (error) {
    terminalError.value = String(error);
  }
};

const pasteText = (text: string): boolean => {
  if (!term || props.processStatus !== 'running') return false;
  isPasting = true;
  try {
    term.paste(text);
  } finally {
    isPasting = false;
  }
  focusTerminal();
  return true;
};

export type SendResult = 'sent' | 'stopped' | 'input-not-at-end';

function normalizeCommandText(text: string): string {
  // Convert \r\n and \r to \n
  let normalized = text.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
  // Strip control characters except \t (\x09) and \n (\x0A)
  normalized = normalized.replace(/[\x00-\x08\x0B-\x1F\x7F\x80-\x9F]/g, '');
  return normalized;
}

const inputState = () => {
  const input = currentInput();
  return {
    phase: shellPhase,
    hasInput: input.trim().length > 0,
    cursorAtEnd: cursorIsAtInputEnd(),
  };
};

const sendCommand = (text: string, execute: boolean): SendResult => {
  if (!term || props.processStatus !== 'running') {
    return 'stopped';
  }
  const normalized = normalizeCommandText(text);

  if (!execute) {
    pasteText(normalized);
    return 'sent';
  }

  // Execute mode (Run)
  // Trim trailing newlines and whitespace to prevent sending an extra empty Enter
  const textToSend = normalized.replace(/(?:[\r\n][ \t]*)+$/, '').replace(/[\r\n]+$/, '');
  if (!textToSend.trim()) {
    return 'sent';
  }

  if (shellPhase === 'input') {
    const current = currentInput();
    if (current.length > 0) {
      if (!cursorIsAtInputEnd()) {
        return 'input-not-at-end';
      }
      // Erase current input line by sending DEL * character count
      const erase = '\x7f'.repeat(Array.from(current).length);
      void sendInput(props.commandId, erase, props.runEventId);
      if (props.historyLevel === 2) inputShadow = '';
    }
  }

  isPasting = true;
  try {
    term.paste(textToSend);
  } finally {
    isPasting = false;
  }
  term.input('\r', true);
  setShellPhase('running');
  focusTerminal();
  return 'sent';
};

defineExpose({
  focusTerminal,
  pasteText,
  sendCommand,
  inputState,
  handleReattach,
  handleClear,
});
</script>

<style scoped>
.terminal-error {
  padding: 8px;
  color: #f87171;
  overflow-wrap: anywhere;
}

.xterm-pane-container {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  background-color: var(--bg-terminal);
  overflow: hidden;
}

.pane-toolbar {
  height: 34px;
  background-color: var(--bg-surface);
  border-bottom: 1px solid var(--border-subtle);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 10px;
  flex-shrink: 0;
}

.toolbar-left, .toolbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
}

.cmd-badge {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text-primary);
}

.status-dot {
  width: 7px;
  height: 7px;
  border-radius: 9999px;
  background-color: var(--status-idle);
}

.status-dot.active {
  background-color: var(--status-running);
  box-shadow: 0 0 6px var(--status-running);
}

.pid-tag {
  background-color: var(--bg-app-base);
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-sm);
  padding: 1px 5px;
  font-size: 10px;
  font-family: var(--font-mono);
  color: var(--text-secondary);
}

.exit-tag {
  padding: 1px 5px;
  border-radius: var(--radius-sm);
  font-size: 10px;
  font-family: var(--font-mono);
  font-weight: 600;
}

.exit-tag.success {
  background: var(--status-running-bg);
  color: var(--status-running);
}

.exit-tag.error {
  background: var(--status-failed-bg);
  color: var(--status-failed);
}

.terminal-viewport {
  flex: 1;
  padding: 8px;
  overflow: hidden;
  background-color: var(--bg-terminal);
  position: relative;
}

.ghost-suggestion {
  position: absolute;
  z-index: 2;
  color: #94a3b88c;
  pointer-events: none;
  white-space: pre;
  max-width: 100%;
  overflow: hidden;
  display: flex;
  align-items: center;
}

.ghost-suggestion-rest {
  display: block;
}

.suggestion-popup {
  position: absolute;
  z-index: 3;
  min-width: 360px;
  max-width: min(80%, 680px);
  padding: 4px;
  background: #171b27;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  box-shadow: 0 8px 24px #00000059;
  transform: translateY(calc(-100% - 4px));
}

.terminal-search {
  position: absolute;
  top: 8px;
  right: 16px;
  z-index: 4;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 4px;
  background: #171b27;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  box-shadow: 0 8px 24px #00000059;
}

.terminal-search-input {
  width: 200px;
  padding: 3px 6px;
  font-size: 12px;
  color: #f1f5f9;
  background: #0b0d13;
  border: 1px solid var(--border-subtle);
  border-radius: 4px;
  outline: none;
}

.terminal-search-input:focus {
  border-color: #8956aa;
}

.terminal-search-count {
  min-width: 52px;
  padding: 0 4px;
  font-size: 11px;
  color: #94a3b8;
  text-align: center;
  font-variant-numeric: tabular-nums;
}

.terminal-search-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 24px;
  height: 22px;
  padding: 0 4px;
  font-family: var(--font-mono);
  font-size: 11px;
  color: #94a3b8;
  background: transparent;
  border: 1px solid transparent;
  border-radius: 4px;
  cursor: pointer;
}

.terminal-search-btn:hover {
  color: #f1f5f9;
  background: #ffffff14;
}

.terminal-search-btn.active {
  color: #cda8ee;
  border-color: #8956aa;
  background: #74479133;
}

.suggestion-item {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  width: 100%;
  padding: 6px 8px;
  color: var(--text-primary);
  background: transparent;
  border: 0;
  text-align: left;
  font: 12px var(--font-mono);
  cursor: pointer;
}

.suggestion-item:hover { background: var(--bg-surface-hover); }
.suggestion-item.selected { background: var(--bg-surface-hover); }
.suggestion-item small { color: var(--text-muted); white-space: nowrap; }
.suggestion-empty { display: block; padding: 8px; color: var(--text-muted); font-size: 12px; }

.spin {
  animation: spin 1s linear infinite;
}

@keyframes spin {
  from {
    transform: rotate(0deg);
  }
  to {
    transform: rotate(360deg);
  }
}

.terminal-link-tooltip {
  position: fixed;
  z-index: 9999;
  pointer-events: none;
  background: #171b27;
  border: 1px solid var(--border-subtle, #ffffff1f);
  backdrop-filter: blur(10px);
  color: #f1f5f9;
  padding: 4px 10px;
  border-radius: 6px;
  font-size: 11.5px;
  box-shadow: 0 8px 24px #00000073;
  white-space: nowrap;
  max-width: 450px;
  overflow: hidden;
  text-overflow: ellipsis;
  display: flex;
  align-items: center;
  gap: 6px;
  transform: translate(-50%, -100%);
  transition: border-color 0.15s ease, background-color 0.15s ease;
  user-select: none;
}

.terminal-link-tooltip.ctrl-active {
  border-color: #a855f7;
  background: #1e1932;
}

.terminal-link-tooltip.ctrl-needed {
  border-color: #f59e0b;
  background: #271f14;
  animation: pulse-border 0.3s ease;
}

.key-badge {
  display: inline-block;
  padding: 1px 5px;
  font-size: 10px;
  font-family: inherit;
  font-weight: 600;
  background: var(--surface-white-10, #ffffff1a);
  border: 1px solid var(--surface-white-20, #ffffff33);
  border-radius: 3px;
  color: #e2e8f0;
}

.key-badge.warning {
  background: var(--status-starting-bg, #f59e0b33);
  border-color: #f59e0b;
  color: #fbbf24;
}

.link-url {
  color: #38bdf8;
  text-decoration: underline;
  max-width: 250px;
  overflow: hidden;
  text-overflow: ellipsis;
  display: inline-block;
  vertical-align: bottom;
}

@keyframes pulse-border {
  0% { transform: translate(-50%, -100%) scale(0.96); }
  50% { transform: translate(-50%, -100%) scale(1.03); }
  100% { transform: translate(-50%, -100%) scale(1); }
}

.disconnected-banner {
  height: 28px;
  background-color: rgba(245, 158, 11, 0.15);
  border-bottom: 1px solid rgba(245, 158, 11, 0.35);
  color: var(--status-warning, #f59e0b);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 12px;
  font-size: 11.5px;
  flex-shrink: 0;
  z-index: 10;
}

.disconnected-banner .banner-left {
  display: flex;
  align-items: center;
  gap: 6px;
  font-weight: 500;
}

.disconnected-banner .banner-icon {
  flex-shrink: 0;
}

.btn-reconnect {
  height: 20px;
  padding: 0 8px;
  background-color: var(--status-warning, #f59e0b);
  color: #000000;
  border: none;
  border-radius: 3px;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 4px;
  transition: opacity 0.12s ease;
}

.btn-reconnect:hover {
  opacity: 0.9;
}

.btn-reconnect:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}
</style>
