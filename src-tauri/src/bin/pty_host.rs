//! `cm-pty-host`: owns terminals so the app can restart without losing them.
//! Usage: `cm-pty-host --socket PATH [--idle-secs N]`

use command_manager_lib::pty_host::server::{serve, ServerConfig};
use std::time::Duration;

fn main() {
    let mut socket = None;
    let mut idle_secs = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => socket = args.next(),
            "--idle-secs" => idle_secs = args.next().and_then(|v| v.parse::<u64>().ok()),
            other => {
                eprintln!("cm-pty-host: unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    let Some(socket) = socket else {
        eprintln!("usage: cm-pty-host --socket PATH [--idle-secs N]");
        std::process::exit(2);
    };
    let mut config = ServerConfig::new(socket);
    if let Some(secs) = idle_secs {
        config.idle_timeout = Duration::from_secs(secs);
    }
    if let Err(error) = serve(config) {
        eprintln!("cm-pty-host: {error}");
        std::process::exit(1);
    }
}
