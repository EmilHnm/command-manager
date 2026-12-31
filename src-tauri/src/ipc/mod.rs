pub mod agents;
pub mod commands;
pub mod events;
pub mod files;
pub mod keychain;
pub mod pty_host;
pub mod ssh;

use crate::db::Db;
use crate::process::manager::ProcessManager;
use crate::pty::backpressure::IpcPipe;

pub struct AppState {
    pub db: Db,
    pub processes: ProcessManager,
    pub ipc: IpcPipe,
    pub backend: std::sync::Arc<dyn crate::process::backend::TerminalBackend>,
}
