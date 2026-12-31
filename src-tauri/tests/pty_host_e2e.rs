//! Real `HostClient` against the real host server (no fakes on either side):
//! the scenario the whole feature exists for.
#![cfg(unix)]

use command_manager_lib::pty::backpressure::IpcPipe;
use command_manager_lib::pty::terminal_io::TerminalIo;
use command_manager_lib::pty_host::client::HostClient;
use command_manager_lib::pty_host::protocol::{SpawnKind, TerminalIds};
use command_manager_lib::pty_host::server::{serve, ServerConfig};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

struct Host {
    _dir: tempfile::TempDir,
    path: PathBuf,
}

fn start_host() -> Host {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("run").join("host.sock");
    let mut config = ServerConfig::new(path.clone());
    config.idle_timeout = Duration::from_secs(60);
    std::thread::spawn(move || serve(config));
    for _ in 0..300 {
        if path.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Host { _dir: dir, path }
}

fn ids(name: &str) -> TerminalIds {
    TerminalIds {
        run_event_id: format!("run:{name}"),
        command_id: "1".into(),
        session_id: "s".into(),
        group_id: "g".into(),
    }
}

fn argv(script: &str) -> SpawnKind {
    SpawnKind::Argv {
        argv: vec!["sh".into(), "-c".into(), script.into()],
    }
}

fn pipe() -> (IpcPipe, tokio::sync::mpsc::Receiver<(String, Vec<u8>)>) {
    let (tx, rx) = tokio::sync::mpsc::channel(4096);
    (IpcPipe::new(tx), rx)
}

/// Collect output until `until` matches or the deadline passes.
fn collect(
    rx: &mut tokio::sync::mpsc::Receiver<(String, Vec<u8>)>,
    within: Duration,
    until: impl Fn(&[u8]) -> bool,
) -> Vec<u8> {
    let deadline = Instant::now() + within;
    let mut all = Vec::new();
    while Instant::now() < deadline && !until(&all) {
        match rx.try_recv() {
            Ok((_, bytes)) => all.extend(bytes),
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    all
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    String::from_utf8_lossy(haystack).contains(needle)
}

#[test]
fn output_and_exit_reach_the_client() {
    let host = start_host();
    let client = HostClient::connect(&host.path).unwrap();
    let (pipe, mut rx) = pipe();
    client.set_output(pipe);
    let (exit_tx, exit_rx) = mpsc::channel();
    client.on_exit("run:a", move |code| {
        let _ = exit_tx.send(code);
    });
    client
        .spawn(ids("a"), argv("printf one; sleep 0.3; printf two"), 80, 24, 1 << 16)
        .unwrap();

    let out = collect(&mut rx, Duration::from_secs(5), |o| contains(o, "onetwo"));
    assert!(contains(&out, "onetwo"), "got {:?}", String::from_utf8_lossy(&out));
    assert_eq!(exit_rx.recv_timeout(Duration::from_secs(5)).unwrap(), Some(0));
}

#[test]
fn a_new_app_instance_adopts_the_terminals_the_old_one_left_running() {
    let host = start_host();

    // "Old app": starts a terminal that keeps printing, then goes away.
    let seen_before = {
        let client = HostClient::connect(&host.path).unwrap();
        let (pipe, mut rx) = pipe();
        client.set_output(pipe);
        client
            .spawn(ids("b"), argv("i=0; while true; do i=$((i+1)); echo tick$i; sleep 0.05; done"), 80, 24, 1 << 20)
            .unwrap();
        let out = collect(&mut rx, Duration::from_secs(5), |o| contains(o, "tick3"));
        assert!(contains(&out, "tick3"));
        client.shutdown(false); // detach only: the host and the shell stay
        out
    };
    assert!(!seen_before.is_empty());

    // "New app": adopts it and sees the history and the live stream.
    let client = HostClient::connect(&host.path).unwrap();
    let (pipe, mut rx) = pipe();
    client.set_output(pipe);
    let adopted = client.adopt_existing().unwrap();
    assert_eq!(adopted.len(), 1, "the terminal should have survived");
    let (info, terminal) = &adopted[0];
    assert_eq!(info.ids.run_event_id, "run:b");
    assert!(info.exited.is_none());

    let snapshot = terminal.snapshot().unwrap();
    assert!(contains(&snapshot, "tick1"), "ring buffer replay must contain the start");
    let live = collect(&mut rx, Duration::from_secs(5), |o| !o.is_empty());
    assert!(!live.is_empty(), "live output continues after re-adopting");

    let (exit_tx, exit_rx) = mpsc::channel();
    client.on_exit("run:b", move |code| {
        let _ = exit_tx.send(code);
    });
    assert!(terminal.stop(true));
    exit_rx.recv_timeout(Duration::from_secs(10)).expect("terminal stopped");
}

#[test]
fn input_reaches_the_shell_and_resize_is_accepted() {
    let host = start_host();
    let client = HostClient::connect(&host.path).unwrap();
    let (pipe, mut rx) = pipe();
    client.set_output(pipe);
    client
        .spawn(ids("c"), argv("read line; echo got:$line"), 80, 24, 1 << 16)
        .unwrap();
    let terminal = client.terminal("run:c").unwrap();
    terminal.resize(100, 30).unwrap();
    terminal.write(b"hello\r").unwrap();
    let out = collect(&mut rx, Duration::from_secs(5), |o| contains(o, "got:hello"));
    assert!(contains(&out, "got:hello"), "got {:?}", String::from_utf8_lossy(&out));
}

#[test]
fn the_hosted_backend_plugs_in_where_the_in_process_one_does() {
    use command_manager_lib::process::backend::{SpawnRequest, TerminalBackend};
    use command_manager_lib::process::hosted::HostedBackend;

    let host = start_host();
    let client = HostClient::connect(&host.path).unwrap();
    let (pipe, mut rx) = pipe();
    client.set_output(pipe.clone());
    let backend = HostedBackend::new(client.clone());

    let (exit_tx, exit_rx) = mpsc::channel();
    let spawned = backend
        .spawn(
            SpawnRequest {
                kind: argv("read x; echo back:$x; exit 7"),
                cols: 80,
                rows: 24,
                buffer_bytes: 1 << 16,
                run_event_id: "terminal:zz".into(),
            },
            pipe,
            Box::new(move |code| {
                let _ = exit_tx.send(code);
            }),
            None,
        )
        .unwrap();
    assert!(spawned.pid > 0, "the host reports the child's pid");
    assert!(spawned.killer.is_none(), "the host owns the child");
    assert!(spawned.pty.is_remote(), "stop goes through the terminal, not a pid");

    spawned.pty.write(b"hi\r").unwrap();
    let out = collect(&mut rx, Duration::from_secs(5), |o| contains(o, "back:hi"));
    assert!(contains(&out, "back:hi"), "got {:?}", String::from_utf8_lossy(&out));
    assert_eq!(exit_rx.recv_timeout(Duration::from_secs(5)).unwrap(), Some(7));

    // The ids the app derives are stored with the terminal.
    let listed = client.list().unwrap();
    let ours = listed.iter().find(|t| t.ids.run_event_id == "terminal:zz").unwrap();
    assert_eq!(ours.ids.session_id, "terminal-session:zz");
}
