//! The PTY host: a small separate process that owns the terminals so the app
//! can be restarted without losing them. See `docs/pty-host-plan.md`.
//!
//! - `protocol`: wire format shared by both sides (frozen contract).
//! - `server`: the host process' accept loop and terminal registry.
//! - `client`: the app's connection to the host and `HostedTerminal`.
//! - `launcher`: finding, starting and authenticating the host.

pub mod client;
pub mod launcher;
pub mod protocol;
pub mod server;
