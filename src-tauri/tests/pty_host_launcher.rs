//! End-to-end `ensure_host` with stand-in hosts (no dependency on the real
//! `cm-pty-host`). Unix only; needs python3 for the listening stand-in.
#![cfg(unix)]

use command_manager_lib::pty_host::launcher::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

fn python_ok() -> bool {
    Command::new("python3")
        .args(["-c", "pass"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn script(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Listens on --socket, appends a line to <socket>.starts per start.
const LISTENER: &str = r#"#!/usr/bin/env python3
import socket, sys, time, os
a = sys.argv
path = a[a.index("--socket") + 1]
idle = int(a[a.index("--idle-secs") + 1])
open(path + ".starts", "a").write("start\n")
time.sleep(float(os.environ.get("HOST_DELAY", "0")))
s = socket.socket(socket.AF_UNIX)
s.bind(path)
s.listen(8)
s.settimeout(idle)
try:
    while True:
        c, _ = s.accept()
        c.close()
except Exception:
    pass
"#;

fn opts(dir: &Path, exe: &Path) -> EnsureOptions {
    let mut o = EnsureOptions::new(dir.join("pty-host.sock"));
    o.host_exe = Some(exe.to_path_buf());
    o.idle_secs = 3;
    o.startup_timeout = Duration::from_secs(5);
    o
}

fn starts(sock: &Path) -> usize {
    fs::read_to_string(format!("{}.starts", sock.display()))
        .map(|s| s.lines().count())
        .unwrap_or(0)
}

#[test]
fn ensure_host_starts_then_reuses() {
    if !python_ok() {
        eprintln!("python3 unavailable; skipping");
        return;
    }
    let t = tempfile::tempdir().unwrap();
    let exe = t.path().join("fake-host");
    script(&exe, LISTENER);
    let o = opts(&t.path().join("run"), &exe);

    let ep = ensure_host(&o).unwrap();
    assert_eq!(ep.socket, o.socket);
    assert_eq!(starts(&o.socket), 1);
    let ep2 = ensure_host(&o).unwrap();
    assert_eq!(ep2, ep);
    assert_eq!(starts(&o.socket), 1, "live host must be reused, not restarted");
}

#[test]
fn ensure_host_replaces_stale_socket() {
    if !python_ok() {
        return;
    }
    let t = tempfile::tempdir().unwrap();
    let exe = t.path().join("fake-host");
    script(&exe, LISTENER);
    let dir = t.path().join("run");
    let o = opts(&dir, &exe);
    prepare_dir(&dir).unwrap();
    drop(std::os::unix::net::UnixListener::bind(&o.socket).unwrap()); // stale file
    assert!(o.socket.exists());
    ensure_host(&o).unwrap();
    assert_eq!(starts(&o.socket), 1);
}

#[test]
fn concurrent_ensure_starts_exactly_one_host() {
    if !python_ok() {
        return;
    }
    let t = tempfile::tempdir().unwrap();
    let exe = t.path().join("fake-host");
    script(&exe, LISTENER);
    let o = opts(&t.path().join("run"), &exe);
    let hs: Vec<_> = (0..5)
        .map(|_| {
            let o = o.clone();
            std::thread::spawn(move || ensure_host(&o).unwrap())
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    assert_eq!(starts(&o.socket), 1);
}

#[test]
fn ensure_host_times_out_and_kills_stuck_host() {
    let t = tempfile::tempdir().unwrap();
    let exe = t.path().join("stuck-host");
    script(&exe, "#!/bin/sh\nsleep 30\n");
    let mut o = opts(&t.path().join("run"), &exe);
    o.startup_timeout = Duration::from_millis(300);
    let began = Instant::now();
    let err = ensure_host(&o).unwrap_err();
    assert!(matches!(err, LauncherError::Timeout(_)), "{err}");
    assert!(began.elapsed() < Duration::from_secs(5));
}

#[test]
fn ensure_host_reports_early_exit() {
    let t = tempfile::tempdir().unwrap();
    let exe = t.path().join("dying-host");
    script(&exe, "#!/bin/sh\nexit 3\n");
    let o = opts(&t.path().join("run"), &exe);
    let began = Instant::now();
    let err = ensure_host(&o).unwrap_err();
    assert!(matches!(err, LauncherError::StartFailed(_)), "{err}");
    assert!(began.elapsed() < Duration::from_secs(3), "must not wait for the full timeout");
}

#[test]
fn ensure_host_refuses_open_directory() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("run");
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    let o = opts(&dir, &t.path().join("never-run"));
    assert!(matches!(ensure_host(&o), Err(LauncherError::Insecure(_))));
}

#[test]
fn ensure_host_missing_binary_lists_places() {
    let t = tempfile::tempdir().unwrap();
    let mut o = EnsureOptions::new(t.path().join("run").join("s.sock"));
    o.host_exe = Some(t.path().join("does-not-exist"));
    assert!(matches!(ensure_host(&o), Err(LauncherError::StartFailed(_))));
}
