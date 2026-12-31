<template>
  <div class="app-shell">
    <div v-if="showSingleInstanceAlert" class="instance-notice" role="status">
      Command Manager đã được mở sẵn; cửa sổ hiện tại đã được đưa lên trước.
    </div>
    <!-- Top Header: Titlebar with custom window controls & Command Palette trigger -->
    <Titlebar @open-palette="showPalette = true" />

    <!-- Main Workspace Body -->
    <div class="shell-body">
      <!-- 60px Activity Bar on Far Left -->
      <ActivityBar />

      <!-- Center Router Outlet -->
      <div class="shell-content">
        <router-view v-slot="{ Component }">
          <keep-alive include="WorkspaceView">
            <component :is="Component" />
          </keep-alive>
        </router-view>
      </div>
    </div>

    <!-- Bottom Status Bar -->
    <StatusBar />

    <!-- Global Command Palette Modal (Ctrl+K) -->
    <CommandPalette
      :visible="showPalette"
      @close="showPalette = false"
    />

    <!-- Global Close Confirmation Modal -->
    <CloseConfirmModal
      :visible="showCloseConfirm"
      :active-processes="activeProcesses"
      :loading="isShuttingDown"
      :host-active="ptyHostActive"
      :error="quitError"
      @confirm="confirmClose"
      @keep-terminals="confirmKeepTerminals"
      @restart-keep="confirmRestartKeepTerminals"
      @cancel="cancelClose"
      @hide-tray="handleHideToTray"
    />

    <!-- Global Graceful Shutdown Overlay (MOD-09) -->
    <ShutdownOverlay
      :visible="isShuttingDown"
      :countdown="shutdownCountdown"
      :timeout="shutdownTimeout"
      :phase="shutdownPhase"
      :error="shutdownError"
      :active-processes="activeProcesses"
      @force-kill="forceExitApp"
    />

    <!-- Global SSH Modals (MOD-18 & MOD-19) -->
    <HostKeyVerificationModal
      :request="hostkeyRequest"
      @resolved="hostkeyRequest = null"
    />
    <SshAuthPromptModal
      :request="authRequest"
      @resolved="authRequest = null"
    />

    <!-- "Chạy ở đâu?" for commands with several run targets -->
    <RunTargetModal />

    <!-- Files: drag label, Transfers drawer, MOD-20, notices (SCR-08) -->
    <TransfersLayer />

    <!-- Global Text & Input Context Menu -->
    <TextContextMenu ref="textContextMenuRef" />
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, onUnmounted, watch } from 'vue';
import { useRouter, useRoute } from 'vue-router';
import { useOpenFromExplorer } from '@/composables/useOpenFromExplorer';
import Titlebar from '@/components/titlebar/Titlebar.vue';
import ActivityBar from '@/components/nav/ActivityBar.vue';
import StatusBar from '@/components/statusbar/StatusBar.vue';
import CommandPalette from '@/components/titlebar/CommandPalette.vue';
import ShutdownOverlay from '@/components/dialogs/ShutdownOverlay.vue';
import CloseConfirmModal from '@/components/dialogs/CloseConfirmModal.vue';
import HostKeyVerificationModal from '@/components/dialogs/HostKeyVerificationModal.vue';
import SshAuthPromptModal from '@/components/dialogs/SshAuthPromptModal.vue';
import TransfersLayer from '@/components/files/TransfersLayer.vue';
import RunTargetModal from '@/components/dialogs/RunTargetModal.vue';
import { useTransfers } from '@/composables/useTransfers';
import { useFileDrag } from '@/composables/useFileDrag';
import { useSshHosts } from '@/composables/useSshHosts';
import type { SshHostkeyRequestEvent, SshAuthRequestEvent } from '@/ipc/events';
import { useAppLifecycle } from '@/composables/useAppLifecycle';
import { useRunSession } from '@/composables/useRunSession';
import { usePtyStream } from '@/composables/usePtyStream';
import { ipcClient } from '@/ipc/client';
import { useKeybindings } from '@/composables/useKeybindings';
import {
  initGlobalKeybindingsListener,
  disposeGlobalKeybindingsListener,
  setDispatcherRoute,
  useKeyCommand,
} from '@/keybindings/dispatcher';

const { fetchKeybindings } = useKeybindings();
const transfers = useTransfers();
const fileDrag = useFileDrag();

useKeyCommand('transfers.toggle', () => {
  transfers.toggleDrawer();
});

const router = useRouter();
const route = useRoute();
const showPalette = ref(false);
const hostkeyRequest = ref<SshHostkeyRequestEvent | null>(null);
const authRequest = ref<SshAuthRequestEvent | null>(null);
let unlistenHostkey: (() => void) | undefined;
let unlistenAuth: (() => void) | undefined;

watch(
  () => route.path,
  (path) => {
    setDispatcherRoute(path);
  },
  { immediate: true }
);

const {
  isShuttingDown,
  showCloseConfirm,
  shutdownCountdown,
  shutdownTimeout,
  shutdownPhase,
  shutdownError,
  requestClose,
  cancelClose,
  confirmClose,
  ptyHostActive,
  quitError,
  confirmKeepTerminals,
  confirmRestartKeepTerminals,
  forceExitApp,
  showSingleInstanceAlert,
  initLifecycleListener,
  disposeLifecycleListener,
} = useAppLifecycle();
const { activeProcesses, refreshProcesses } = useRunSession();
const { initIpcListener } = usePtyStream();

const handleHideToTray = () => {
  cancelClose();
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    void import('@tauri-apps/api/core').then(({ invoke }) => invoke('app_hide'));
  }
};

// Unified Keybinding Registrations
useKeyCommand('app.commandPalette', () => {
  showPalette.value = !showPalette.value;
});

useKeyCommand('app.quit', () => {
  requestClose();
});

useKeyCommand('nav.workspace', () => {
  router.push('/workspace');
});

useKeyCommand('nav.commands', () => {
  router.push('/commands');
});

useKeyCommand('nav.groups', () => {
  router.push('/groups');
});

useKeyCommand('nav.history', () => {
  router.push('/history');
});

useKeyCommand('nav.settings', () => {
  router.push('/settings');
});

useKeyCommand('nav.templates', () => {
  router.push('/templates');
});

useKeyCommand('nav.servers', () => {
  router.push('/servers');
});

useKeyCommand('nav.keybindings', () => {
  router.push('/settings?tab=keybindings');
});

if (import.meta.env.DEV) {
  useKeyCommand('app.toggleDevtools', () => {
    void ipcClient.toggleDevtools().catch(console.error);
  });
}

// The webview's own menu (Reload, Inspect Element, ...) does not belong in
// the app; copy, paste and inspect have keyboard shortcuts instead.
import TextContextMenu from '@/components/common/TextContextMenu.vue';

const textContextMenuRef = ref<InstanceType<typeof TextContextMenu> | null>(null);

const onContextMenu = (event: MouseEvent) => {
  if (event.defaultPrevented) return;
  event.preventDefault();
  textContextMenuRef.value?.open(event);
};

onMounted(async () => {
  window.addEventListener('contextmenu', onContextMenu);
  initGlobalKeybindingsListener();
  void fetchKeybindings().catch(console.error);
  void initLifecycleListener().catch(console.error);
  initIpcListener();
  await refreshProcesses();

  unlistenHostkey = await ipcClient.onSshHostkeyRequest((req) => {
    hostkeyRequest.value = req;
  });
  unlistenAuth = await ipcClient.onSshAuthRequest((req) => {
    authRequest.value = req;
  });
  void transfers.listen().then((stop) => (unlistenTransfers = stop));
  void fileDrag.listenOsDrops().then((stop) => (unlistenOsDrops = stop));
  void useOpenFromExplorer(router).listen().then((stop) => (unlistenOpenDir = stop));
  // Host names for transfer labels.
  void useSshHosts().fetchHosts();
});

let unlistenTransfers: (() => void) | null = null;
let unlistenOsDrops: (() => void) | null = null;
let unlistenOpenDir: (() => void) | null = null;

onUnmounted(() => {
  unlistenTransfers?.();
  unlistenOsDrops?.();
  unlistenOpenDir?.();
  if (unlistenHostkey) unlistenHostkey();
  if (unlistenAuth) unlistenAuth();
  disposeLifecycleListener();
  disposeGlobalKeybindingsListener();
  window.removeEventListener('contextmenu', onContextMenu);
});
</script>

<style scoped>
.app-shell {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background-color: var(--bg-app-base);
  color: var(--text-primary);
  overflow: hidden;
}

.instance-notice {
  position: fixed;
  top: 8px;
  right: 16px;
  z-index: 1000;
  padding: 8px 12px;
  border: 1px solid var(--secondary-alpha-45, #4edea373);
  border-radius: var(--radius-sm);
  background: var(--bg-surface);
  color: var(--text-primary);
  font-size: 12px;
  box-shadow: 0 8px 24px #00000047;
}

.shell-body {
  flex: 1;
  display: flex;
  height: calc(100vh - var(--titlebar-height) - var(--statusbar-height));
  overflow: hidden;
}

.shell-content {
  flex: 1;
  height: 100%;
  overflow: hidden;
  position: relative;
  background-color: var(--bg-app-base);
}
</style>
