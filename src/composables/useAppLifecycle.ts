import { ref } from 'vue';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { ipcClient } from '@/ipc/client';
import { flushLayoutNow } from '@/composables/terminalLayout';
import { IPC_EVENTS, type ShutdownProgressEvent, type SingleInstanceEvent } from '@/ipc/events';

const isShuttingDown = ref(false);
const showCloseConfirm = ref(false);
const shutdownCountdown = ref(8);
const shutdownTimeout = ref(8);
const shutdownPhase = ref<'stopping' | 'forcing'>('stopping');
const shutdownError = ref('');
const showSingleInstanceAlert = ref(false);
const ptyHostActive = ref(false);
const quitError = ref('');
let progressListener: Promise<UnlistenFn> | undefined;
let closeRequestListener: Promise<UnlistenFn> | undefined;
let singleInstanceListener: Promise<UnlistenFn> | undefined;
let requestPending = false;
const isTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const requestClose = () => {
  if (isShuttingDown.value) return;
  quitError.value = '';
  // Extra quit options are only offered when the PTY host is active.
  ptyHostActive.value = false;
  showCloseConfirm.value = true;
  void ipcClient.ptyHostStatus()
    .then((status) => { ptyHostActive.value = status.active; })
    .catch(() => { ptyHostActive.value = false; });
};

const cancelClose = () => {
  showCloseConfirm.value = false;
};

const confirmClose = () => {
  showCloseConfirm.value = false;
  void requestShutdown(false);
};

const quitWithHost = async (options: { keepTerminals: boolean; restart: boolean }) => {
  if (requestPending || !isTauri()) return;
  requestPending = true;
  quitError.value = '';
  try {
      showCloseConfirm.value = false;
    flushLayoutNow();
    await ipcClient.quitApp(options);
  } catch (error) {
    quitError.value = `Không thể thoát ứng dụng: ${String(error)}`;
    showCloseConfirm.value = true;
  } finally {
    requestPending = false;
  }
};

const confirmKeepTerminals = () => quitWithHost({ keepTerminals: true, restart: false });
const confirmRestartKeepTerminals = () => quitWithHost({ keepTerminals: true, restart: true });

const initLifecycleListener = async () => {
  if (!isTauri()) return;
  progressListener ??= import('@tauri-apps/api/event').then(({ listen }) =>
    listen<ShutdownProgressEvent>(IPC_EVENTS.SHUTDOWN_PROGRESS, ({ payload }) => {
      isShuttingDown.value = true;
      shutdownCountdown.value = payload.remaining_secs;
      shutdownTimeout.value = payload.timeout_secs;
      shutdownPhase.value = payload.phase;
      shutdownError.value = '';
    }),
  ).catch((error) => {
    progressListener = undefined;
    throw error;
  });

  closeRequestListener ??= import('@tauri-apps/api/event').then(({ listen }) =>
    listen(IPC_EVENTS.CLOSE_REQUESTED, () => {
      requestClose();
    }),
  ).catch((error) => {
    closeRequestListener = undefined;
    throw error;
  });

  singleInstanceListener ??= import('@tauri-apps/api/event').then(({ listen }) =>
    listen<SingleInstanceEvent>(IPC_EVENTS.SINGLE_INSTANCE, () => {
      showSingleInstanceAlert.value = true;
      window.setTimeout(() => { showSingleInstanceAlert.value = false; }, 3500);
    }),
  ).catch((error) => {
    singleInstanceListener = undefined;
    throw error;
  });

  await Promise.all([progressListener, closeRequestListener, singleInstanceListener]);
};

const disposeLifecycleListener = () => {
  const pListener = progressListener;
  progressListener = undefined;
  void pListener?.then((unlisten) => unlisten()).catch(console.error);

  const cListener = closeRequestListener;
  closeRequestListener = undefined;
  void cListener?.then((unlisten) => unlisten()).catch(console.error);

  const iListener = singleInstanceListener;
  singleInstanceListener = undefined;
  void iListener?.then((unlisten) => unlisten()).catch(console.error);
};

const requestShutdown = async (force: boolean) => {
  if (requestPending) return;
  // Browser preview has no native application to exit.
  if (!isTauri()) return;
  requestPending = true;
  isShuttingDown.value = true;
  shutdownError.value = '';
  try {
    // An unavailable event listener must not prevent the backend from closing the app.
    await initLifecycleListener().catch(console.error);
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('app_shutdown', { force });
  } catch (error) {
    shutdownError.value = `Không thể đóng ứng dụng: ${String(error)}. Hãy thử lại.`;
  } finally {
    requestPending = false;
  }
};

export function useAppLifecycle() {
  return {
    isShuttingDown,
    showCloseConfirm,
    shutdownCountdown,
    shutdownTimeout,
    shutdownPhase,
    shutdownError,
    showSingleInstanceAlert,
    ptyHostActive,
    quitError,
    confirmKeepTerminals,
    confirmRestartKeepTerminals,
    requestClose,
    cancelClose,
    confirmClose,
    initLifecycleListener,
    disposeLifecycleListener,
    triggerGracefulShutdown: () => requestShutdown(false),
    forceExitApp: () => requestShutdown(true),
  };
}
