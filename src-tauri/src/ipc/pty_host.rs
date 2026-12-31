//! App-side wiring of the PTY host: choosing the terminal backend at startup,
//! re-adopting terminals that kept running while the app was away, and the
//! commands the quit dialog uses. See `docs/pty-host-plan.md`.

use super::commands::StatusEvent;
use super::{events, AppState};
use crate::db::repos::{runs, settings};
use crate::db::Db;
use crate::process::backend::{InProcessBackend, TerminalBackend};
use crate::process::manager::Live;
use crate::pty::backpressure::IpcPipe;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

#[cfg(unix)]
type Client = crate::pty_host::client::HostClient;
#[cfg(not(unix))]
type Client = ();

/// The live connection to the host, if the app runs with one.
#[derive(Default)]
pub struct PtyHostState {
    client: Mutex<Option<Arc<Client>>>,
}

impl PtyHostState {
    pub fn active(&self) -> bool {
        self.client.lock().map(|c| c.is_some()).unwrap_or(false)
    }

    /// Ask the host to stop every terminal and exit (the "stop everything"
    /// quit). Does nothing without a host.
    pub fn stop_host(&self) {
        #[cfg(unix)]
        if let Some(client) = self.client.lock().ok().and_then(|mut c| c.take()) {
            client.shutdown(true);
        }
    }

    /// Detach and leave the host and its terminals running.
    fn detach(&self) -> bool {
        #[cfg(unix)]
        if let Some(client) = self.client.lock().ok().and_then(|mut c| c.take()) {
            client.shutdown(false);
            return true;
        }
        false
    }
}

/// `CM_PTY_HOST=1|0` overrides the `pty_host_enabled` setting (handy for
/// development); the default is off.
pub fn enabled(db: &Db) -> bool {
    match std::env::var("CM_PTY_HOST").ok().as_deref() {
        Some("1") | Some("true") => return true,
        Some("0") | Some("false") => return false,
        _ => {}
    }
    db.read(|c| settings::get(c, "pty_host_enabled"))
        .ok()
        .flatten()
        .is_some_and(|value| value == "true")
}

/// The backend to give `AppState`, plus the connection state to manage. Any
/// failure to reach the host falls back to in-process terminals: a broken host
/// must never leave the app without a terminal.
pub fn backend_for(db: &Db, ipc: IpcPipe) -> (Arc<dyn TerminalBackend>, PtyHostState) {
    let in_process = || -> (Arc<dyn TerminalBackend>, PtyHostState) {
        (Arc::new(InProcessBackend), PtyHostState::default())
    };
    if !enabled(db) {
        return in_process();
    }
    #[cfg(unix)]
    {
        match connect(ipc) {
            Ok(client) => {
                let backend = crate::process::hosted::HostedBackend::new(client.clone());
                let state = PtyHostState {
                    client: Mutex::new(Some(client)),
                };
                return (Arc::new(backend), state);
            }
            Err(error) => {
                eprintln!("Command Manager: PTY host unavailable, using in-process terminals: {error}");
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = ipc;
        eprintln!("Command Manager: the PTY host is not supported on this platform yet");
    }
    in_process()
}

#[cfg(unix)]
fn connect(ipc: IpcPipe) -> crate::error::Result<Arc<Client>> {
    use crate::pty_host::launcher::{ensure_host, EnsureOptions, HostPaths};
    let paths = HostPaths::for_current_user();
    let mut options = EnsureOptions::new(paths.socket_path());
    options.log_file = Some(paths.log_path());
    let endpoint = ensure_host(&options).map_err(|e| crate::error::Error::msg(e.to_string()))?;
    let client = Client::connect(&endpoint.socket)?;
    client.set_output(ipc);
    Ok(client)
}

fn status_of(code: Option<i32>) -> &'static str {
    match code {
        Some(0) => "success",
        Some(_) => "failed",
        None => "stopped",
    }
}

/// Rebuild the process table from the terminals the host kept running, so the
/// UI (which asks `process_list` and reattaches with `pty_reattach`) finds
/// them again. Call once, after `AppState` is managed.
pub fn adopt_all(app: &AppHandle) {
    #[cfg(unix)]
    {
        let host = app.state::<PtyHostState>();
        let Some(client) = host.client.lock().ok().and_then(|c| c.clone()) else {
            return;
        };
        let adopted = match client.adopt_existing() {
            Ok(adopted) => adopted,
            Err(error) => {
                eprintln!("Command Manager: could not list PTY host terminals: {error}");
                return;
            }
        };
        for (info, terminal) in adopted {
            adopt_one(app, &client, info, terminal);
        }
    }
    #[cfg(not(unix))]
    let _ = app;
}

#[cfg(unix)]
fn adopt_one(
    app: &AppHandle,
    client: &Arc<Client>,
    info: crate::pty_host::protocol::TerminalInfo,
    terminal: Arc<crate::pty_host::client::HostedTerminal>,
) {
    let state = app.state::<AppState>();
    let run_event_id = info.ids.run_event_id.clone();

    // Interactive and SSH tabs carry their ids in the run event id; saved
    // commands are looked up in the database.
    let mut command_id = info.ids.command_id.clone();
    let mut session_id = info.ids.session_id.clone();
    let mut group_id = info.ids.group_id.clone();
    if command_id.is_empty() {
        match state.db.read(|c| runs::event_owner(c, &run_event_id)) {
            Ok(Some((session, command, group))) => {
                session_id = session;
                command_id = command;
                group_id = group.unwrap_or_else(|| "template".into());
            }
            _ => {
                command_id = run_event_id.clone();
            }
        }
    }
    let saved_command = !run_event_id.starts_with("terminal:") && !run_event_id.starts_with("ssh:");

    let exit = {
        let app = app.clone();
        let (run_event_id, command_id, session_id) =
            (run_event_id.clone(), command_id.clone(), session_id.clone());
        move |code: Option<i32>| {
            let state = app.state::<AppState>();
            let status = status_of(code);
            if saved_command {
                let _ = state.db.write(|c| {
                    runs::mark_event_ended(
                        c,
                        &run_event_id,
                        status,
                        code,
                        &crate::clock::now_unix(),
                    )?;
                    if session_id.is_empty() {
                        Ok(())
                    } else {
                        runs::finalize_session(c, &session_id)
                    }
                });
            }
            state.processes.remove(&run_event_id);
            let _ = app.emit(
                events::PROCESS_STATUS,
                StatusEvent {
                    run_event_id: run_event_id.clone(),
                    command_id: command_id.clone(),
                    session_id: session_id.clone(),
                    status: status.into(),
                    exit_code: code,
                    pid: None,
                },
            );
        }
    };

    // Already finished while the app was away: record the end, keep no tab.
    if let Some(code) = info.exited {
        exit(code);
        client.forget(&run_event_id);
        return;
    }

    state.processes.insert(Live {
        run_event_id: run_event_id.clone(),
        command_id: command_id.clone(),
        session_id: session_id.clone(),
        group_id,
        pid: info.pid,
        pty: terminal,
        shell_kind: info.shell_kind.clone(),
        history_level: info.history_level,
    });
    client.on_exit(&run_event_id, exit);
    if info.history_level == 1 {
        let mut sink = super::commands::shell_history_sink(app.clone());
        client.set_history_sink(&run_event_id, move |record| {
            sink(crate::pty::osc::ShellHistoryRecord {
                command_line: record.command_line,
                shell_kind: record.shell_kind,
                cwd: record.cwd,
                exit_code: record.exit_code,
            });
        });
    }
    let _ = app.emit(
        events::PROCESS_STATUS,
        StatusEvent {
            run_event_id,
            command_id,
            session_id,
            status: "running".into(),
            exit_code: None,
            pid: Some(info.pid),
        },
    );
}

#[derive(Serialize)]
pub struct PtyHostStatus {
    pub active: bool,
}

#[tauri::command]
pub fn pty_host_status(state: State<PtyHostState>) -> PtyHostStatus {
    PtyHostStatus { active: state.active() }
}

/// Quit from the close dialog. `keep_terminals` detaches from the host and
/// leaves it (and every terminal) running; `restart` starts the app again.
/// Without `keep_terminals` this is the normal "stop everything" shutdown.
#[tauri::command(rename_all = "snake_case")]
pub fn app_quit(
    app: AppHandle,
    state: State<PtyHostState>,
    keep_terminals: bool,
    restart: bool,
) -> crate::error::Result<()> {
    if !keep_terminals {
        crate::app::shutdown::request(&app, false);
        return Ok(());
    }
    if !state.detach() {
        return Err(crate::error::Error::msg("PTY host không hoạt động"));
    }
    if restart {
        app.restart();
    }
    app.exit(0);
    Ok(())
}
