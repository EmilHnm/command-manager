//! Host side: accept loop, terminal registry, output sequencing.
//!
//! Design notes:
//! - The PTY reader thread only appends to the terminal's ring buffer (which
//!   counts bytes ever pushed, the `seq` of the protocol) and pokes the active
//!   connection. It never blocks on a client.
//! - Each connection has a writer thread. A subscription is a cursor into the
//!   ring buffer; the writer pulls chunks from it, so a slow client lags and
//!   only loses bytes if it lags beyond the buffer (the `seq` then jumps).
//! - One client is active at a time; a new `Hello` replaces the old one.

use crate::error::{Error, Result};
use std::path::PathBuf;
use std::time::Duration;

/// How the host process is configured (tests run it in-process).
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub socket_path: PathBuf,
    /// Exit after this long with no running terminal and no client.
    pub idle_timeout: Duration,
    pub host_id: String,
    pub host_version: String,
}

impl ServerConfig {
    pub fn new(socket_path: impl Into<PathBuf>) -> Self {
        Self {
            socket_path: socket_path.into(),
            idle_timeout: Duration::from_secs(300),
            host_id: uuid::Uuid::new_v4().to_string(),
            host_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

#[cfg(not(unix))]
pub fn serve(_config: ServerConfig) -> Result<()> {
    Err(Error::msg(
        "cm-pty-host is not supported on this platform yet",
    ))
}

#[cfg(unix)]
pub use unix_impl::serve;

#[cfg(unix)]
mod unix_impl {
    use super::*;
    use crate::process::shutdown::stop_and_wait;
    use crate::pty::osc::{ShellHistoryRecord, ShellTracker};
    use crate::pty::session::{self, PtySession};
    use crate::pty_host::protocol::*;
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::io::{Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard};
    use std::time::Instant;

    const MAX_FINISHED_KEPT: usize = 16;
    const MAX_RING_BYTES: u64 = 256 * 1024 * 1024;
    const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

    fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---- wake-up primitive -------------------------------------------------

    #[derive(Default)]
    struct Wake {
        flag: Mutex<bool>,
        cv: Condvar,
    }

    impl Wake {
        fn notify(&self) {
            *lock(&self.flag) = true;
            self.cv.notify_all();
        }
        fn clear(&self) {
            *lock(&self.flag) = false;
        }
        fn wait(&self, timeout: Duration) {
            let guard = lock(&self.flag);
            let _ = self.cv.wait_timeout_while(guard, timeout, |set| !*set);
        }
    }

    // ---- terminals ---------------------------------------------------------

    struct Terminal {
        ids: TerminalIds,
        created: u64,
        pid: u32,
        shell_kind: String,
        history_level: u8,
        pty: Arc<PtySession>,
        size: Mutex<(u16, u16)>,
        exited: Mutex<Option<Option<i32>>>,
        reader_done: AtomicBool,
        tracker: Mutex<Option<ShellTracker>>,
    }

    impl Terminal {
        fn info(&self) -> TerminalInfo {
            let (total, oldest) = {
                let ring = lock(&self.pty.buffer);
                (ring.total_pushed(), ring.oldest_offset())
            };
            let (cols, rows) = *lock(&self.size);
            TerminalInfo {
                ids: self.ids.clone(),
                pid: self.pid,
                shell_kind: self.shell_kind.clone(),
                history_level: self.history_level,
                cols,
                rows,
                next_seq: total,
                oldest_seq: oldest,
                exited: *lock(&self.exited),
            }
        }

        fn is_exited(&self) -> bool {
            lock(&self.exited).is_some()
        }
    }

    // ---- history queue -----------------------------------------------------

    #[derive(Default)]
    struct HistoryQueue {
        next_id: u64,
        pending: VecDeque<(u64, String, HistoryRecord)>,
    }

    // ---- connections -------------------------------------------------------

    struct Cursor {
        term: Arc<Terminal>,
        pos: u64,
    }

    #[derive(Default)]
    struct ConnInner {
        outbox: Vec<Vec<u8>>,
        subs: HashMap<String, Cursor>,
        exit_sent: HashSet<String>,
        history_sent: u64,
    }

    struct Conn {
        stream: UnixStream,
        wake: Wake,
        closed: AtomicBool,
        inner: Mutex<ConnInner>,
    }

    impl Conn {
        fn close(&self) {
            if !self.closed.swap(true, Ordering::SeqCst) {
                let _ = self.stream.shutdown(std::net::Shutdown::Both);
            }
            self.wake.notify();
        }

        fn is_closed(&self) -> bool {
            self.closed.load(Ordering::SeqCst)
        }

        fn send(&self, msg: HostMsg) {
            lock(&self.inner)
                .outbox
                .push(encode(&Frame::Control(Control::Host(msg))));
            self.wake.notify();
        }

        fn send_error(&self, message: impl Into<String>) {
            self.send(HostMsg::Error {
                message: message.into(),
            });
        }
    }

    // ---- host state --------------------------------------------------------

    struct Host {
        config: ServerConfig,
        terminals: Mutex<HashMap<String, Arc<Terminal>>>,
        finished: Mutex<VecDeque<String>>,
        history: Mutex<HistoryQueue>,
        active: Mutex<Option<Arc<Conn>>>,
        quit: AtomicBool,
        counter: AtomicU64,
    }

    impl Host {
        fn wake_active(&self) {
            if let Some(conn) = lock(&self.active).as_ref() {
                conn.wake.notify();
            }
        }

        fn infos(&self) -> Vec<TerminalInfo> {
            let mut all: Vec<Arc<Terminal>> = lock(&self.terminals).values().cloned().collect();
            all.sort_by_key(|t| t.created);
            all.iter().map(|t| t.info()).collect()
        }

        fn running_count(&self) -> usize {
            lock(&self.terminals)
                .values()
                .filter(|t| !t.is_exited())
                .count()
        }

        fn find(&self, id: &str) -> Option<Arc<Terminal>> {
            lock(&self.terminals).get(id).cloned()
        }
    }

    // ---- serve -------------------------------------------------------------

    pub fn serve(config: ServerConfig) -> Result<()> {
        let path = config.socket_path.clone();
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            if !dir.exists() {
                std::fs::create_dir_all(dir)?;
                std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
            }
        }
        if path.exists() {
            if UnixStream::connect(&path).is_ok() {
                return Err(Error::msg(format!(
                    "another pty host is already listening on {}",
                    path.display()
                )));
            }
            std::fs::remove_file(&path)?;
        }
        let listener = UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;

        let host = Arc::new(Host {
            config,
            terminals: Mutex::new(HashMap::new()),
            finished: Mutex::new(VecDeque::new()),
            history: Mutex::new(HistoryQueue {
                next_id: 1,
                pending: VecDeque::new(),
            }),
            active: Mutex::new(None),
            quit: AtomicBool::new(false),
            counter: AtomicU64::new(0),
        });

        let mut idle_since: Option<Instant> = Some(Instant::now());
        while !host.quit.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let host = Arc::clone(&host);
                    std::thread::spawn(move || handle_connection(host, stream));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
            let has_client = lock(&host.active).as_ref().is_some_and(|c| !c.is_closed());
            if has_client || host.running_count() > 0 {
                idle_since = None;
            } else {
                let since = *idle_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= host.config.idle_timeout {
                    break;
                }
            }
        }

        host.quit.store(true, Ordering::SeqCst);
        if let Some(conn) = lock(&host.active).take() {
            conn.close();
        }
        drop(listener);
        let _ = std::fs::remove_file(&path);
        Ok(())
    }

    // ---- peer authentication -----------------------------------------------

    fn peer_uid(stream: &UnixStream) -> Option<u32> {
        use std::os::fd::AsRawFd;
        let fd = stream.as_raw_fd();
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
            let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
            let rc = unsafe {
                libc::getsockopt(
                    fd,
                    libc::SOL_SOCKET,
                    libc::SO_PEERCRED,
                    &mut cred as *mut _ as *mut libc::c_void,
                    &mut len,
                )
            };
            (rc == 0).then_some(cred.uid)
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        {
            let (mut uid, mut gid): (libc::uid_t, libc::gid_t) = (0, 0);
            let rc = unsafe { libc::getpeereid(fd, &mut uid, &mut gid) };
            (rc == 0).then_some(uid)
        }
    }

    // ---- connection handling -----------------------------------------------

    fn write_direct(stream: &UnixStream, msg: HostMsg) {
        let mut s = stream;
        let _ = s.write_all(&encode(&Frame::Control(Control::Host(msg))));
    }

    fn handle_connection(host: Arc<Host>, stream: UnixStream) {
        let _ = stream.set_nonblocking(false);
        if peer_uid(&stream) != Some(unsafe { libc::geteuid() }) {
            return;
        }
        let Ok(write_half) = stream.try_clone() else {
            return;
        };
        let conn = Arc::new(Conn {
            stream: write_half,
            wake: Wake::default(),
            closed: AtomicBool::new(false),
            inner: Mutex::new(ConnInner::default()),
        });
        let _ = stream.set_read_timeout(Some(HELLO_TIMEOUT));
        let mut reader = stream;
        let mut decoder = FrameDecoder::new();
        let mut buf = vec![0u8; 64 * 1024];
        let mut hello_done = false;
        let mut writer_started = false;

        'outer: loop {
            let n = match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            let frames = match decoder.push(&buf[..n]) {
                Ok(f) => f,
                Err(e) => {
                    let msg = HostMsg::Error {
                        message: format!("protocol error: {e}"),
                    };
                    if hello_done {
                        conn.send(msg);
                        std::thread::sleep(Duration::from_millis(50));
                    } else {
                        write_direct(&conn.stream, msg);
                    }
                    break;
                }
            };
            for frame in frames {
                if !hello_done {
                    match frame {
                        Frame::Control(Control::Client(ClientMsg::Hello { protocol, .. })) => {
                            if protocol != PROTOCOL_VERSION {
                                write_direct(
                                    &conn.stream,
                                    HostMsg::Error {
                                        message: format!(
                                            "unsupported protocol {protocol}, host speaks {PROTOCOL_VERSION}"
                                        ),
                                    },
                                );
                                break 'outer;
                            }
                            hello_done = true;
                            let _ = reader.set_read_timeout(None);
                            activate(&host, &conn);
                            if !writer_started {
                                writer_started = true;
                                let (h, c) = (Arc::clone(&host), Arc::clone(&conn));
                                std::thread::spawn(move || writer_loop(h, c));
                            }
                        }
                        _ => {
                            write_direct(
                                &conn.stream,
                                HostMsg::Error {
                                    message: "expected Hello first".into(),
                                },
                            );
                            break 'outer;
                        }
                    }
                    continue;
                }
                if conn.is_closed() {
                    break 'outer;
                }
                if !handle_frame(&host, &conn, frame) {
                    break 'outer;
                }
            }
        }

        conn.close();
        let mut active = lock(&host.active);
        if active.as_ref().is_some_and(|a| Arc::ptr_eq(a, &conn)) {
            *active = None;
        }
    }

    /// Make `conn` the active client (closing the previous one) and greet it.
    fn activate(host: &Arc<Host>, conn: &Arc<Conn>) {
        let terminals = host.infos();
        {
            let mut inner = lock(&conn.inner);
            inner.exit_sent = terminals
                .iter()
                .filter(|t| t.exited.is_some())
                .map(|t| t.ids.run_event_id.clone())
                .collect();
        }
        conn.send(HostMsg::Welcome {
            protocol: PROTOCOL_VERSION,
            host_version: host.config.host_version.clone(),
            host_id: host.config.host_id.clone(),
            terminals,
        });
        let old = lock(&host.active).replace(Arc::clone(conn));
        if let Some(old) = old {
            old.close();
        }
    }

    /// Returns false when the connection should end.
    fn handle_frame(host: &Arc<Host>, conn: &Arc<Conn>, frame: Frame) -> bool {
        match frame {
            Frame::Input { run_event_id, data } => match host.find(&run_event_id) {
                Some(t) => {
                    if !t.is_exited() {
                        let _ = t.pty.write(&data);
                    }
                }
                None => conn.send_error(format!("unknown terminal {run_event_id}")),
            },
            Frame::Output { .. } | Frame::Snapshot { .. } | Frame::Control(Control::Host(_)) => {
                conn.send_error("frame not allowed from a client");
                return false;
            }
            Frame::Control(Control::Client(msg)) => return handle_msg(host, conn, msg),
        }
        true
    }

    fn handle_msg(host: &Arc<Host>, conn: &Arc<Conn>, msg: ClientMsg) -> bool {
        match msg {
            ClientMsg::Hello { .. } => conn.send_error("already greeted"),
            ClientMsg::Ping { n } => conn.send(HostMsg::Pong { n }),
            ClientMsg::List => conn.send(HostMsg::Terminals {
                terminals: host.infos(),
            }),
            ClientMsg::Spawn {
                ticket,
                ids,
                kind,
                cols,
                rows,
                buffer_bytes,
            } => {
                match spawn_terminal(host, ids, kind, cols, rows, buffer_bytes) {
                    Ok(term) => conn.send(HostMsg::Spawned {
                        ticket,
                        info: term.info(),
                    }),
                    Err(e) => conn.send(HostMsg::SpawnFailed {
                        ticket,
                        error: e.to_string(),
                    }),
                }
                conn.wake.notify();
            }
            ClientMsg::Resize {
                run_event_id,
                cols,
                rows,
            } => match host.find(&run_event_id) {
                Some(t) => match t.pty.resize(cols, rows) {
                    Ok(()) => *lock(&t.size) = (cols, rows),
                    Err(e) => conn.send_error(format!("resize failed: {e}")),
                },
                None => conn.send_error(format!("unknown terminal {run_event_id}")),
            },
            ClientMsg::Stop {
                run_event_id,
                force,
            } => match host.find(&run_event_id) {
                Some(t) => {
                    std::thread::spawn(move || stop_terminal(&t, force));
                }
                None => conn.send_error(format!("unknown terminal {run_event_id}")),
            },
            ClientMsg::Subscribe {
                run_event_id,
                from_offset,
            } => match host.find(&run_event_id) {
                Some(term) => {
                    let mut inner = lock(&conn.inner);
                    let start = {
                        let ring = lock(&term.pty.buffer);
                        from_offset.clamp(ring.oldest_offset(), ring.total_pushed())
                    };
                    inner.outbox.push(encode(&Frame::Control(Control::Host(
                        HostMsg::Subscribed {
                            run_event_id: run_event_id.clone(),
                            start_seq: start,
                        },
                    ))));
                    inner.subs.insert(run_event_id, Cursor { term, pos: start });
                    drop(inner);
                    conn.wake.notify();
                }
                None => conn.send_error(format!("unknown terminal {run_event_id}")),
            },
            ClientMsg::Unsubscribe { run_event_id } => {
                lock(&conn.inner).subs.remove(&run_event_id);
                if let Some(t) = host.find(&run_event_id) {
                    if t.is_exited() {
                        forget(host, &run_event_id);
                    }
                }
            }
            ClientMsg::Snapshot { run_event_id } => match host.find(&run_event_id) {
                Some(t) => {
                    let (start_seq, data) = {
                        let ring = lock(&t.pty.buffer);
                        let keep = ring.len().min(MAX_FRAME_BYTES - 4096);
                        let skip = ring.len() - keep;
                        (ring.oldest_offset() + skip as u64, ring.read_at(skip, keep))
                    };
                    lock(&conn.inner).outbox.push(encode(&Frame::Snapshot {
                        run_event_id,
                        start_seq,
                        data,
                    }));
                    conn.wake.notify();
                }
                None => conn.send_error(format!("unknown terminal {run_event_id}")),
            },
            ClientMsg::AckHistory { up_to } => {
                lock(&host.history).pending.retain(|(id, _, _)| *id > up_to);
            }
            ClientMsg::Shutdown { stop_terminals } => {
                let is_active = lock(&host.active)
                    .as_ref()
                    .is_some_and(|a| Arc::ptr_eq(a, conn));
                if !is_active {
                    return false;
                }
                if stop_terminals {
                    stop_all(host, conn);
                    host.quit.store(true, Ordering::SeqCst);
                }
                return false;
            }
        }
        true
    }

    fn forget(host: &Host, id: &str) {
        lock(&host.terminals).remove(id);
        lock(&host.finished).retain(|f| f != id);
    }

    fn stop_terminal(term: &Terminal, force: bool) {
        if term.is_exited() {
            return;
        }
        let _ = stop_and_wait(term.pid, force);
    }

    /// Stop every running terminal, then give the writer a moment to tell the
    /// client about the exits.
    fn stop_all(host: &Arc<Host>, conn: &Arc<Conn>) {
        let running: Vec<Arc<Terminal>> = lock(&host.terminals)
            .values()
            .filter(|t| !t.is_exited())
            .cloned()
            .collect();
        let handles: Vec<_> = running
            .iter()
            .cloned()
            .map(|t| std::thread::spawn(move || stop_terminal(&t, false)))
            .collect();
        for h in handles {
            let _ = h.join();
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            let all_done = running.iter().all(|t| t.is_exited());
            let told = {
                let inner = lock(&conn.inner);
                running
                    .iter()
                    .all(|t| inner.exit_sent.contains(&t.ids.run_event_id))
            };
            if all_done && (told || conn.is_closed()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    // ---- writer ------------------------------------------------------------

    fn writer_loop(host: Arc<Host>, conn: Arc<Conn>) {
        let mut stream = &conn.stream;
        while !conn.is_closed() {
            conn.wake.clear();
            let batch = gather(&host, &conn);
            let did_work = !batch.is_empty();
            for bytes in batch {
                if stream.write_all(&bytes).is_err() {
                    conn.close();
                    return;
                }
            }
            if !did_work {
                conn.wake.wait(Duration::from_millis(500));
            }
        }
    }

    fn gather(host: &Host, conn: &Conn) -> Vec<Vec<u8>> {
        let mut inner = lock(&conn.inner);
        let mut batch: Vec<Vec<u8>> = std::mem::take(&mut inner.outbox);

        {
            let history = lock(&host.history);
            for (id, run_event_id, record) in history.pending.iter() {
                if *id > inner.history_sent {
                    batch.push(encode(&Frame::Control(Control::Host(HostMsg::History {
                        id: *id,
                        run_event_id: run_event_id.clone(),
                        record: record.clone(),
                    }))));
                    inner.history_sent = *id;
                }
            }
        }

        for (id, cursor) in inner.subs.iter_mut() {
            let ring = lock(&cursor.term.pty.buffer);
            let total = ring.total_pushed();
            let oldest = ring.oldest_offset();
            if cursor.pos < oldest {
                cursor.pos = oldest;
            }
            if cursor.pos < total {
                let data = ring.read_at((cursor.pos - oldest) as usize, MAX_DATA_CHUNK);
                let seq = cursor.pos;
                cursor.pos += data.len() as u64;
                batch.push(encode(&Frame::Output {
                    run_event_id: id.clone(),
                    seq,
                    data,
                }));
            }
        }

        let all: Vec<Arc<Terminal>> = lock(&host.terminals).values().cloned().collect();
        for term in all {
            let id = &term.ids.run_event_id;
            if inner.exit_sent.contains(id) {
                continue;
            }
            let Some(code) = *lock(&term.exited) else {
                continue;
            };
            if let Some(cursor) = inner.subs.get(id) {
                if cursor.pos < lock(&cursor.term.pty.buffer).total_pushed() {
                    continue;
                }
            }
            inner.exit_sent.insert(id.clone());
            batch.push(encode(&Frame::Control(Control::Host(HostMsg::Exited {
                run_event_id: id.clone(),
                code,
            }))));
        }
        batch
    }

    // ---- spawning ----------------------------------------------------------

    fn spawn_terminal(
        host: &Arc<Host>,
        ids: TerminalIds,
        kind: SpawnKind,
        cols: u16,
        rows: u16,
        buffer_bytes: u64,
    ) -> Result<Arc<Terminal>> {
        if lock(&host.terminals).contains_key(&ids.run_event_id) {
            return Err(Error::msg(format!(
                "terminal {} already exists",
                ids.run_event_id
            )));
        }
        let buffer_bytes = buffer_bytes.clamp(4096, MAX_RING_BYTES) as usize;
        let (pty, slave) = PtySession::open(cols, rows, buffer_bytes)?;

        let mut shell_kind = "command".to_string();
        let mut history_level = 0u8;
        let mut nonce = None;
        let mut child = match kind {
            SpawnKind::Command {
                is_shell,
                execution_string,
                shell_kind: kind,
            } => {
                if is_shell {
                    session::spawn_shell_on_slave(slave, kind.as_deref(), &execution_string)?
                } else {
                    session::spawn_on_slave(slave, false, &execution_string)?
                }
            }
            SpawnKind::Argv { argv } => session::spawn_argv_on_slave(slave, &argv)?,
            SpawnKind::Interactive {
                integration_root,
                preferred_shell,
                load_powershell_profile,
                cwd,
            } => {
                let meta = session::spawn_interactive_with_metadata(
                    slave,
                    integration_root.map(PathBuf::from),
                    preferred_shell,
                    load_powershell_profile,
                    cwd.as_deref().map(std::path::Path::new),
                )?;
                shell_kind = meta.shell_kind.as_str().to_string();
                history_level = meta.history_level;
                nonce = meta.nonce;
                meta.child
            }
        };
        let pid = child.process_id().unwrap_or(0);
        if let Err(error) = crate::process::platform::register_process(pid) {
            eprintln!("cm-pty-host: could not register child {pid}: {error}");
        }
        let reader = pty.clone_reader()?;

        let run_event_id = ids.run_event_id.clone();
        let tracker = nonce.map(|nonce| {
            let host = Arc::clone(host);
            let run_event_id = run_event_id.clone();
            ShellTracker::new(nonce, shell_kind.clone(), move |rec: ShellHistoryRecord| {
                {
                    let mut q = lock(&host.history);
                    let id = q.next_id;
                    q.next_id += 1;
                    q.pending.push_back((
                        id,
                        run_event_id.clone(),
                        HistoryRecord {
                            command_line: rec.command_line,
                            shell_kind: rec.shell_kind,
                            cwd: rec.cwd,
                            exit_code: rec.exit_code,
                        },
                    ));
                }
                host.wake_active();
            })
        });

        let term = Arc::new(Terminal {
            ids,
            created: host.counter.fetch_add(1, Ordering::SeqCst),
            pid,
            shell_kind,
            history_level,
            pty: Arc::new(pty),
            size: Mutex::new((cols, rows)),
            exited: Mutex::new(None),
            reader_done: AtomicBool::new(false),
            tracker: Mutex::new(tracker),
        });
        lock(&host.terminals).insert(run_event_id, Arc::clone(&term));

        {
            let (host, term) = (Arc::clone(host), Arc::clone(&term));
            std::thread::spawn(move || reader_loop(host, term, reader));
        }
        {
            let (host, term) = (Arc::clone(host), Arc::clone(&term));
            std::thread::spawn(move || {
                let code = child.wait().ok().map(|st| st.exit_code() as i32);
                // Let the reader drain what the child wrote; a grandchild that
                // keeps the PTY open must not delay the exit forever.
                let deadline = Instant::now() + Duration::from_millis(1500);
                while !term.reader_done.load(Ordering::SeqCst) && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(10));
                }
                finish_tracker(&term);
                *lock(&term.exited) = Some(code);
                let evict = {
                    let mut finished = lock(&host.finished);
                    finished.push_back(term.ids.run_event_id.clone());
                    let mut out = Vec::new();
                    while finished.len() > MAX_FINISHED_KEPT {
                        out.extend(finished.pop_front());
                    }
                    out
                };
                if !evict.is_empty() {
                    let mut terms = lock(&host.terminals);
                    for id in evict {
                        terms.remove(&id);
                    }
                }
                host.wake_active();
            });
        }
        Ok(term)
    }

    fn finish_tracker(term: &Terminal) {
        if let Some(mut tracker) = lock(&term.tracker).take() {
            tracker.finish();
        }
    }

    fn reader_loop(host: Arc<Host>, term: Arc<Terminal>, mut reader: Box<dyn Read + Send>) {
        let mut buf = [0u8; 16 * 1024];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let chunk = &buf[..n];
                    lock(&term.pty.buffer).push(chunk);
                    if let Some(tracker) = lock(&term.tracker).as_mut() {
                        tracker.feed(chunk);
                    }
                    host.wake_active();
                }
            }
        }
        term.reader_done.store(true, Ordering::SeqCst);
        finish_tracker(&term);
        host.wake_active();
    }
}
