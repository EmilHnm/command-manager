//! The seam between "ask for a terminal" and "how it is created".
//!
//! The IPC layer builds a [`SpawnRequest`] and hands it to the
//! `Arc<dyn TerminalBackend>` in `AppState`. [`InProcessBackend`] keeps the
//! PTY inside the app (the historical behaviour); a hosted backend can plug in
//! by implementing the same trait.

use super::spawn::{self, Spawned};
use crate::error::Result;
use crate::pty::backpressure::IpcPipe;
use crate::pty::osc::ShellHistoryRecord;
pub use crate::pty_host::protocol::SpawnKind;

pub struct SpawnRequest {
    pub kind: SpawnKind,
    pub cols: u16,
    pub rows: u16,
    pub buffer_bytes: usize,
    pub run_event_id: String,
}

pub type OnExit = Box<dyn FnOnce(Option<i32>) + Send>;
pub type OnHistory = Box<dyn FnMut(ShellHistoryRecord) + Send>;

pub trait TerminalBackend: Send + Sync {
    fn spawn(
        &self,
        req: SpawnRequest,
        ipc: IpcPipe,
        on_exit: OnExit,
        on_history: Option<OnHistory>,
    ) -> Result<Spawned>;
}

/// Runs terminals as PTYs inside this process.
#[derive(Default)]
pub struct InProcessBackend;

impl TerminalBackend for InProcessBackend {
    fn spawn(
        &self,
        req: SpawnRequest,
        ipc: IpcPipe,
        on_exit: OnExit,
        on_history: Option<OnHistory>,
    ) -> Result<Spawned> {
        let SpawnRequest { kind, cols, rows, buffer_bytes, run_event_id } = req;
        match kind {
            SpawnKind::Command { is_shell, execution_string, shell_kind } => spawn::spawn(
                is_shell,
                &execution_string,
                shell_kind.as_deref(),
                cols,
                rows,
                buffer_bytes,
                run_event_id,
                ipc,
                on_exit,
            ),
            SpawnKind::Argv { argv } => {
                spawn::spawn_argv(&argv, cols, rows, buffer_bytes, run_event_id, ipc, on_exit)
            }
            SpawnKind::Interactive {
                integration_root,
                preferred_shell,
                load_powershell_profile,
                cwd,
            } => spawn::spawn_interactive(
                cols,
                rows,
                buffer_bytes,
                run_event_id,
                ipc,
                integration_root.map(Into::into),
                preferred_shell,
                load_powershell_profile,
                cwd.map(Into::into),
                on_exit,
                on_history.unwrap_or_else(|| Box::new(|_| {})),
            ),
        }
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use crate::pty::terminal_io::TerminalIo;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// A terminal with no PTY and no child; counts `stop` calls.
    #[derive(Default)]
    pub struct FakeTerminal {
        pub stops: AtomicUsize,
    }

    impl TerminalIo for FakeTerminal {
        fn write(&self, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn resize(&self, _: u16, _: u16) -> Result<()> {
            Ok(())
        }
        fn snapshot(&self) -> Result<Vec<u8>> {
            Ok(Vec::new())
        }
        fn buffer_len(&self) -> usize {
            0
        }
        fn stop(&self, _force: bool) -> bool {
            self.stops.fetch_add(1, Ordering::SeqCst);
            true
        }
    }

    /// Records the last request kind and hands back a killer-less terminal.
    #[derive(Default)]
    pub struct FakeBackend {
        pub terminal: Arc<FakeTerminal>,
        pub last_kind: std::sync::Mutex<Option<SpawnKind>>,
    }

    impl TerminalBackend for FakeBackend {
        fn spawn(
            &self,
            req: SpawnRequest,
            _ipc: IpcPipe,
            _on_exit: OnExit,
            _on_history: Option<OnHistory>,
        ) -> Result<Spawned> {
            *self.last_kind.lock().unwrap() = Some(req.kind);
            Ok(Spawned {
                pid: 4242,
                pty: self.terminal.clone(),
                shell_kind: "fake".into(),
                history_level: 0,
                killer: None,
            })
        }
    }

    #[test]
    fn fake_backend_can_be_injected_as_trait_object() {
        let fake = Arc::new(FakeBackend::default());
        let backend: Arc<dyn TerminalBackend> = fake.clone();
        let spawned = backend
            .spawn(
                SpawnRequest {
                    kind: SpawnKind::Argv { argv: vec!["x".into()] },
                    cols: 80,
                    rows: 24,
                    buffer_bytes: 1024,
                    run_event_id: "run:1".into(),
                },
                IpcPipe::new(crate::pty::backpressure::drained_sender()),
                Box::new(|_| {}),
                None,
            )
            .unwrap();
        assert_eq!(spawned.pid, 4242);
        assert!(spawned.killer.is_none());
        assert_eq!(
            fake.last_kind.lock().unwrap().clone(),
            Some(SpawnKind::Argv { argv: vec!["x".into()] })
        );
    }
}
