//! Terminals that live in the PTY host process (`cm-pty-host`), so they
//! survive the app restarting. See `docs/pty-host-plan.md`.

use super::backend::{OnExit, OnHistory, SpawnRequest, TerminalBackend};
use super::spawn::Spawned;
use crate::error::Result;
use crate::pty::backpressure::IpcPipe;
use crate::pty::osc::ShellHistoryRecord;
use crate::pty_host::client::HostClient;
use crate::pty_host::protocol::TerminalIds;
use std::sync::Arc;

pub struct HostedBackend {
    client: Arc<HostClient>,
}

impl HostedBackend {
    pub fn new(client: Arc<HostClient>) -> Self {
        Self { client }
    }
}

/// Ids the host stores next to a terminal. The app derives them from the run
/// event id: interactive and SSH tabs encode their session in it; saved
/// commands have DB rows that a restarted app looks up by run event id.
pub fn ids_for(run_event_id: &str) -> TerminalIds {
    let (command_id, session_id, group_id) = if let Some(rest) = run_event_id.strip_prefix("terminal:") {
        (run_event_id.to_string(), format!("terminal-session:{rest}"), "terminal")
    } else if let Some(rest) = run_event_id.strip_prefix("ssh:") {
        (run_event_id.to_string(), format!("ssh-session:{rest}"), "ssh")
    } else {
        (String::new(), String::new(), "")
    };
    TerminalIds {
        run_event_id: run_event_id.to_string(),
        command_id,
        session_id,
        group_id: group_id.to_string(),
    }
}

impl TerminalBackend for HostedBackend {
    fn spawn(
        &self,
        req: SpawnRequest,
        // Output goes through the pipe given to `HostClient::set_output`.
        _ipc: IpcPipe,
        on_exit: OnExit,
        on_history: Option<OnHistory>,
    ) -> Result<Spawned> {
        let SpawnRequest { kind, cols, rows, buffer_bytes, run_event_id } = req;
        self.client.on_exit(&run_event_id, on_exit);
        if let Some(mut sink) = on_history {
            self.client.set_history_sink(&run_event_id, move |record| {
                sink(ShellHistoryRecord {
                    command_line: record.command_line,
                    shell_kind: record.shell_kind,
                    cwd: record.cwd,
                    exit_code: record.exit_code,
                });
            });
        }
        let info = match self.client.spawn(
            ids_for(&run_event_id),
            kind,
            cols,
            rows,
            buffer_bytes as u64,
        ) {
            Ok(info) => info,
            Err(error) => {
                self.client.forget(&run_event_id);
                return Err(error);
            }
        };
        let terminal = self
            .client
            .terminal(&run_event_id)
            .ok_or_else(|| crate::error::Error::msg("PTY host lost the terminal right after spawning it"))?;
        Ok(Spawned {
            pid: info.pid,
            pty: terminal,
            shell_kind: info.shell_kind,
            history_level: info.history_level,
            // The host owns the child; stopping goes through `TerminalIo::stop`.
            killer: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_follow_the_run_event_prefix() {
        let terminal = ids_for("terminal:abc");
        assert_eq!(terminal.command_id, "terminal:abc");
        assert_eq!(terminal.session_id, "terminal-session:abc");
        assert_eq!(terminal.group_id, "terminal");

        let ssh = ids_for("ssh:xyz");
        assert_eq!(ssh.session_id, "ssh-session:xyz");
        assert_eq!(ssh.group_id, "ssh");

        let saved = ids_for("2f9c");
        assert_eq!(saved.run_event_id, "2f9c");
        assert!(saved.command_id.is_empty() && saved.session_id.is_empty());
    }
}
