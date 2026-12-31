#![cfg(unix)]

use command_manager_lib::pty_host::protocol::*;
use command_manager_lib::pty_host::server::{serve, ServerConfig};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

type Chunks = Vec<(u64, Vec<u8>)>;

struct TestHost {
    _dir: tempfile::TempDir,
    path: PathBuf,
    thread: Option<std::thread::JoinHandle<command_manager_lib::error::Result<()>>>,
}

fn start_host(idle_secs: u64) -> TestHost {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("run").join("host.sock");
    let mut config = ServerConfig::new(path.clone());
    config.idle_timeout = Duration::from_secs(idle_secs);
    config.host_id = "test-host".into();
    let thread = std::thread::spawn(move || serve(config));
    for _ in 0..200 {
        if path.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    TestHost {
        _dir: dir,
        path,
        thread: Some(thread),
    }
}

impl TestHost {
    fn client(&self) -> Client {
        Client::connect(&self.path)
    }
    fn join(&mut self, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        while Instant::now() < deadline {
            if self.thread.as_ref().unwrap().is_finished() {
                self.thread.take().unwrap().join().unwrap().unwrap();
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

struct Client {
    stream: UnixStream,
    decoder: FrameDecoder,
    queue: VecDeque<Frame>,
}

impl Client {
    fn connect(path: &PathBuf) -> Self {
        let stream = UnixStream::connect(path).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        Self {
            stream,
            decoder: FrameDecoder::new(),
            queue: VecDeque::new(),
        }
    }

    fn send(&mut self, msg: ClientMsg) {
        self.send_frame(Frame::Control(Control::Client(msg)));
    }

    fn send_frame(&mut self, frame: Frame) {
        self.stream.write_all(&encode(&frame)).unwrap();
    }

    fn hello(&mut self) -> (String, Vec<TerminalInfo>) {
        self.send(ClientMsg::Hello {
            protocol: PROTOCOL_VERSION,
            app_version: "test".into(),
        });
        match self.next(Duration::from_secs(5)).expect("welcome") {
            Frame::Control(Control::Host(HostMsg::Welcome {
                host_id, terminals, ..
            })) => (host_id, terminals),
            other => panic!("expected Welcome, got {other:?}"),
        }
    }

    /// Next frame, or None on timeout/EOF.
    fn next(&mut self, within: Duration) -> Option<Frame> {
        let deadline = Instant::now() + within;
        let mut buf = [0u8; 65536];
        loop {
            if let Some(f) = self.queue.pop_front() {
                return Some(f);
            }
            if Instant::now() > deadline {
                return None;
            }
            match self.stream.read(&mut buf) {
                Ok(0) => return None,
                Ok(n) => self
                    .queue
                    .extend(self.decoder.push(&buf[..n]).expect("valid frames")),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => return None,
            }
        }
    }

    fn is_eof(&mut self, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        let mut buf = [0u8; 4096];
        while Instant::now() < deadline {
            match self.stream.read(&mut buf) {
                Ok(0) => return true,
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => return true,
            }
        }
        false
    }

    fn spawn(&mut self, ticket: u64, id: &str, kind: SpawnKind) -> HostMsg {
        self.send(ClientMsg::Spawn {
            ticket,
            ids: ids(id),
            kind,
            cols: 80,
            rows: 24,
            buffer_bytes: 1 << 20,
        });
        loop {
            match self.next(Duration::from_secs(10)).expect("spawn reply") {
                Frame::Control(Control::Host(m @ HostMsg::Spawned { .. }))
                | Frame::Control(Control::Host(m @ HostMsg::SpawnFailed { .. })) => return m,
                _ => {}
            }
        }
    }

    /// Collect output (seq, data) for `id` until Exited or timeout.
    fn collect_until_exit(&mut self, id: &str, within: Duration) -> (Chunks, Option<Option<i32>>) {
        let deadline = Instant::now() + within;
        let mut out = Vec::new();
        while Instant::now() < deadline {
            match self.next(Duration::from_millis(200)) {
                Some(Frame::Output {
                    run_event_id,
                    seq,
                    data,
                }) if run_event_id == id => out.push((seq, data)),
                Some(Frame::Control(Control::Host(HostMsg::Exited { run_event_id, code })))
                    if run_event_id == id =>
                {
                    return (out, Some(code));
                }
                _ => {}
            }
        }
        (out, None)
    }
}

fn ids(id: &str) -> TerminalIds {
    TerminalIds {
        run_event_id: id.into(),
        command_id: "c".into(),
        session_id: "s".into(),
        group_id: "g".into(),
    }
}

fn sh(script: &str) -> SpawnKind {
    SpawnKind::Argv {
        argv: vec!["sh".into(), "-c".into(), script.into()],
    }
}

fn shutdown(host: &mut TestHost, client: &mut Client) {
    client.send(ClientMsg::Shutdown {
        stop_terminals: true,
    });
    assert!(host.join(Duration::from_secs(10)), "host did not exit");
}

fn assert_contiguous(chunks: &[(u64, Vec<u8>)]) -> Vec<u8> {
    let mut expected = chunks.first().map(|c| c.0).unwrap_or(0);
    let mut all = Vec::new();
    for (seq, data) in chunks {
        assert_eq!(*seq, expected, "gap or duplicate in output");
        expected += data.len() as u64;
        all.extend_from_slice(data);
    }
    all
}

#[test]
fn output_seqs_are_contiguous() {
    let mut host = start_host(60);
    let mut c = host.client();
    let (host_id, terminals) = c.hello();
    assert_eq!(host_id, "test-host");
    assert!(terminals.is_empty());

    match c.spawn(5, "t1", sh("printf a; sleep 0.2; printf b")) {
        HostMsg::Spawned { ticket, info } => {
            assert_eq!(ticket, 5);
            assert_eq!(info.ids.run_event_id, "t1");
            assert_eq!(info.exited, None);
        }
        other => panic!("{other:?}"),
    }
    c.send(ClientMsg::Subscribe {
        run_event_id: "t1".into(),
        from_offset: 0,
    });
    let (chunks, code) = c.collect_until_exit("t1", Duration::from_secs(10));
    assert_eq!(code, Some(Some(0)));
    assert_eq!(assert_contiguous(&chunks), b"ab");
    assert_eq!(chunks[0].0, 0);

    c.send(ClientMsg::List);
    loop {
        if let Frame::Control(Control::Host(HostMsg::Terminals { terminals })) =
            c.next(Duration::from_secs(5)).unwrap()
        {
            assert_eq!(terminals.len(), 1);
            assert_eq!(terminals[0].exited, Some(Some(0)));
            assert_eq!(terminals[0].next_seq, 2);
            break;
        }
    }
    shutdown(&mut host, &mut c);
}

#[test]
fn spawn_failure_echoes_ticket() {
    let mut host = start_host(60);
    let mut c = host.client();
    c.hello();
    match c.spawn(
        9,
        "bad",
        SpawnKind::Argv {
            argv: vec!["/definitely/not/a/binary".into()],
        },
    ) {
        HostMsg::SpawnFailed { ticket, .. } => assert_eq!(ticket, 9),
        HostMsg::Spawned { .. } => {
            // Some platforms report the exec failure only through the exit code.
            let (_, code) = c.collect_until_exit("bad", Duration::from_secs(5));
            assert!(matches!(code, Some(Some(c)) if c != 0));
        }
        other => panic!("{other:?}"),
    }
    shutdown(&mut host, &mut c);
}

#[test]
fn resume_with_from_offset_has_no_gap_or_duplicate() {
    let mut host = start_host(60);
    let mut c = host.client();
    c.hello();
    c.spawn(
        1,
        "t1",
        sh("printf one; sleep 0.6; printf two; sleep 0.6; printf three"),
    );
    c.send(ClientMsg::Subscribe {
        run_event_id: "t1".into(),
        from_offset: 0,
    });
    let mut got: Vec<(u64, Vec<u8>)> = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while got.iter().map(|c| c.1.len()).sum::<usize>() < 3 && Instant::now() < deadline {
        if let Some(Frame::Output { seq, data, .. }) = c.next(Duration::from_millis(200)) {
            got.push((seq, data));
        }
    }
    let first = assert_contiguous(&got);
    assert_eq!(first, b"one");
    drop(c);

    // Output produced while no client is attached must still be delivered.
    std::thread::sleep(Duration::from_millis(300));
    let mut c = host.client();
    let (_, terminals) = c.hello();
    assert_eq!(terminals.len(), 1);
    assert!(terminals[0].next_seq >= 3);
    c.send(ClientMsg::Subscribe {
        run_event_id: "t1".into(),
        from_offset: first.len() as u64,
    });
    match c.next(Duration::from_secs(5)).unwrap() {
        Frame::Control(Control::Host(HostMsg::Subscribed { start_seq, .. })) => {
            assert_eq!(start_seq, 3)
        }
        other => panic!("{other:?}"),
    }
    let (chunks, code) = c.collect_until_exit("t1", Duration::from_secs(10));
    assert_eq!(code, Some(Some(0)));
    assert_eq!(chunks[0].0, 3);
    assert_eq!(assert_contiguous(&chunks), b"twothree");
    shutdown(&mut host, &mut c);
}

#[test]
fn subscribe_clamps_to_buffer_and_snapshot_works() {
    let mut host = start_host(60);
    let mut c = host.client();
    c.hello();
    c.spawn(1, "t1", sh("printf hello"));
    let (_, code) = {
        c.send(ClientMsg::Subscribe {
            run_event_id: "t1".into(),
            from_offset: 0,
        });
        c.collect_until_exit("t1", Duration::from_secs(5))
    };
    assert_eq!(code, Some(Some(0)));
    c.send(ClientMsg::Snapshot {
        run_event_id: "t1".into(),
    });
    loop {
        if let Frame::Snapshot {
            start_seq, data, ..
        } = c.next(Duration::from_secs(5)).unwrap()
        {
            assert_eq!(start_seq, 0);
            assert_eq!(data, b"hello");
            break;
        }
    }
    c.send(ClientMsg::Subscribe {
        run_event_id: "t1".into(),
        from_offset: 9999,
    });
    loop {
        if let Frame::Control(Control::Host(HostMsg::Subscribed { start_seq, .. })) =
            c.next(Duration::from_secs(5)).unwrap()
        {
            assert_eq!(start_seq, 5);
            break;
        }
    }
    shutdown(&mut host, &mut c);
}

#[test]
fn stop_terminates_a_sleeping_process() {
    let mut host = start_host(60);
    let mut c = host.client();
    c.hello();
    c.spawn(
        1,
        "t1",
        SpawnKind::Argv {
            argv: vec!["sleep".into(), "30".into()],
        },
    );
    c.send(ClientMsg::Stop {
        run_event_id: "t1".into(),
        force: false,
    });
    let started = Instant::now();
    let (_, code) = c.collect_until_exit("t1", Duration::from_secs(10));
    assert!(code.is_some(), "no Exited after Stop");
    assert!(started.elapsed() < Duration::from_secs(8));
    // Forgetting a finished terminal removes it from the list.
    c.send(ClientMsg::Unsubscribe {
        run_event_id: "t1".into(),
    });
    c.send(ClientMsg::List);
    loop {
        if let Frame::Control(Control::Host(HostMsg::Terminals { terminals })) =
            c.next(Duration::from_secs(5)).unwrap()
        {
            assert!(terminals.is_empty());
            break;
        }
    }
    shutdown(&mut host, &mut c);
}

#[test]
fn input_reaches_the_pty() {
    let mut host = start_host(60);
    let mut c = host.client();
    c.hello();
    c.spawn(1, "t1", sh("read x; printf \"got:%s\" \"$x\""));
    c.send(ClientMsg::Subscribe {
        run_event_id: "t1".into(),
        from_offset: 0,
    });
    c.send_frame(Frame::Input {
        run_event_id: "t1".into(),
        data: b"abc\r".to_vec(),
    });
    let (chunks, code) = c.collect_until_exit("t1", Duration::from_secs(10));
    assert_eq!(code, Some(Some(0)));
    let text = String::from_utf8_lossy(&assert_contiguous(&chunks)).to_string();
    assert!(text.contains("got:abc"), "{text:?}");
    shutdown(&mut host, &mut c);
}

fn have(bin: &str) -> bool {
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {bin}"))
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn next_history(c: &mut Client, within: Duration) -> Option<(u64, HistoryRecord)> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if let Some(Frame::Control(Control::Host(HostMsg::History { id, record, .. }))) =
            c.next(Duration::from_millis(200))
        {
            return Some((id, record));
        }
    }
    None
}

#[test]
fn interactive_history_is_queued_acked_and_resent() {
    if !have("bash") && !have("zsh") {
        eprintln!("skipping: no bash or zsh");
        return;
    }
    let mut host = start_host(60);
    let mut c = host.client();
    c.hello();
    let kind = SpawnKind::Interactive {
        integration_root: None,
        preferred_shell: Some(if have("bash") { "bash" } else { "zsh" }.into()),
        load_powershell_profile: false,
        cwd: None,
    };
    match c.spawn(1, "i1", kind) {
        HostMsg::Spawned { info, .. } => assert!(info.history_level >= 1),
        other => panic!("{other:?}"),
    }
    c.send(ClientMsg::Subscribe {
        run_event_id: "i1".into(),
        from_offset: 0,
    });
    // Wait for the first prompt marker before typing.
    let mut seen = Vec::new();
    let mut early: Vec<(u64, HistoryRecord)> = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline && !String::from_utf8_lossy(&seen).contains("633;B") {
        match c.next(Duration::from_millis(200)) {
            Some(Frame::Output { data, .. }) => seen.extend(data),
            Some(Frame::Control(Control::Host(HostMsg::History { id, record, .. }))) => {
                early.push((id, record))
            }
            _ => {}
        }
    }
    assert!(
        String::from_utf8_lossy(&seen).contains("633;B"),
        "no prompt"
    );
    std::thread::sleep(Duration::from_millis(1500)); // let the shell finish its startup
    c.send_frame(Frame::Input {
        run_event_id: "i1".into(),
        data: b"echo history-probe\r".to_vec(),
    });
    // Some bash integrations report a command only when the next prompt appears.
    std::thread::sleep(Duration::from_millis(1000));
    c.send_frame(Frame::Input {
        run_event_id: "i1".into(),
        data: b"true\r".to_vec(),
    });

    // The user's own prompt hooks may produce records too; find ours.
    let mut seen_ids: Vec<u64> = early.iter().map(|r| r.0).collect();
    let (id, record) = loop {
        let Some((id, record)) = next_history(&mut c, Duration::from_secs(15)) else {
            panic!(
                "no history record; early={early:?} seen={:?}",
                String::from_utf8_lossy(&seen)
            );
        };
        seen_ids.push(id);
        if record.command_line.contains("echo history-probe") {
            break (id, record);
        }
    };
    assert!(
        seen_ids.windows(2).all(|w| w[0] < w[1]),
        "ids must increase"
    );
    drop(c);

    // Not acknowledged: resent after reconnect with the same id and content.
    let mut c = host.client();
    c.hello();
    let mut resent = Vec::new();
    while let Some(item) = next_history(&mut c, Duration::from_secs(2)) {
        resent.push(item);
    }
    assert!(resent.contains(&(id, record.clone())), "{resent:?}");
    let max_id = resent.iter().map(|r| r.0).max().unwrap();
    c.send(ClientMsg::AckHistory { up_to: max_id });
    c.send(ClientMsg::Ping { n: 1 });
    loop {
        if let Frame::Control(Control::Host(HostMsg::Pong { .. })) =
            c.next(Duration::from_secs(5)).unwrap()
        {
            break;
        }
    }
    drop(c);

    let mut c = host.client();
    c.hello();
    while let Some((again, _)) = next_history(&mut c, Duration::from_secs(1)) {
        assert!(again > max_id, "acked record {again} came back");
    }
    shutdown(&mut host, &mut c);
}

#[test]
fn second_client_replaces_the_first() {
    let mut host = start_host(60);
    let mut first = host.client();
    first.hello();
    first.spawn(
        1,
        "t1",
        SpawnKind::Argv {
            argv: vec!["sleep".into(), "30".into()],
        },
    );
    let mut second = host.client();
    let (_, terminals) = second.hello();
    assert_eq!(terminals.len(), 1);
    assert!(
        first.is_eof(Duration::from_secs(5)),
        "old client was not closed"
    );
    second.send(ClientMsg::Ping { n: 3 });
    assert!(matches!(
        second.next(Duration::from_secs(5)),
        Some(Frame::Control(Control::Host(HostMsg::Pong { n: 3 })))
    ));
    shutdown(&mut host, &mut second);
}

#[test]
fn wrong_protocol_hello_is_rejected() {
    let mut host = start_host(60);
    let mut bad = host.client();
    bad.send(ClientMsg::Hello {
        protocol: PROTOCOL_VERSION + 1,
        app_version: "x".into(),
    });
    assert!(matches!(
        bad.next(Duration::from_secs(5)),
        Some(Frame::Control(Control::Host(HostMsg::Error { .. })))
    ));
    assert!(bad.is_eof(Duration::from_secs(5)));

    // Anything before Hello is rejected too.
    let mut early = host.client();
    early.send(ClientMsg::List);
    assert!(matches!(
        early.next(Duration::from_secs(5)),
        Some(Frame::Control(Control::Host(HostMsg::Error { .. })))
    ));

    let mut good = host.client();
    good.hello();
    shutdown(&mut host, &mut good);
}

#[test]
fn garbage_closes_only_that_connection() {
    let mut host = start_host(60);
    let mut good = host.client();
    good.hello();

    let mut raw = UnixStream::connect(&host.path).unwrap();
    raw.write_all(&[0xff, 0xff, 0xff, 0xff, 1, 2, 3]).unwrap();
    raw.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut sink = Vec::new();
    let _ = raw.read_to_end(&mut sink);

    let mut raw2 = UnixStream::connect(&host.path).unwrap();
    raw2.write_all(&encode(&Frame::Control(Control::Client(
        ClientMsg::Hello {
            protocol: PROTOCOL_VERSION,
            app_version: "x".into(),
        },
    ))))
    .unwrap();
    raw2.write_all(&[3, 0, 0, 0, 9, 9, 9]).unwrap(); // unknown frame kind after Hello
    raw2.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let _ = raw2.read_to_end(&mut sink);

    let mut again = host.client();
    again.hello();
    again.send(ClientMsg::Ping { n: 8 });
    assert!(matches!(
        again.next(Duration::from_secs(5)),
        Some(Frame::Control(Control::Host(HostMsg::Pong { n: 8 })))
    ));
    shutdown(&mut host, &mut again);
}

#[test]
fn socket_permissions_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let mut host = start_host(60);
    let mode = std::fs::metadata(&host.path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let dir_mode = std::fs::metadata(host.path.parent().unwrap())
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(dir_mode, 0o700);
    let mut c = host.client();
    c.hello();
    shutdown(&mut host, &mut c);
    assert!(!host.path.exists(), "socket file left behind");
}

#[test]
fn detach_keeps_terminals_and_idle_exit_waits_for_them() {
    let mut host = start_host(1);
    let mut c = host.client();
    c.hello();
    c.spawn(
        1,
        "t1",
        SpawnKind::Argv {
            argv: vec!["sleep".into(), "30".into()],
        },
    );
    c.send(ClientMsg::Shutdown {
        stop_terminals: false,
    });
    assert!(c.is_eof(Duration::from_secs(5)));
    // A running terminal keeps the host alive past the idle timeout.
    assert!(
        !host.join(Duration::from_millis(2500)),
        "host exited with a live terminal"
    );
    let mut c = host.client();
    let (_, terminals) = c.hello();
    assert_eq!(terminals.len(), 1);
    shutdown(&mut host, &mut c);
}

#[test]
fn idle_host_exits() {
    let mut host = start_host(1);
    assert!(host.join(Duration::from_secs(6)), "idle host did not exit");
}
