//! App side of the PTY host connection: handshake, request/response, the
//! output/exit/history event stream, reconnect and `HostedTerminal`.
//!
//! Threading: one supervisor thread per client owns the read side of the
//! socket (decoding frames, delivering output, running exit callbacks and
//! history sinks) and reconnects with backoff when the socket drops. Any
//! thread may write; frames are serialized under one lock. Callbacks and
//! history sinks run on the supervisor thread and must not block for long or
//! call back into registration functions from inside a history sink.

#[cfg(unix)]
pub use imp::*;
#[cfg(not(unix))]
pub use stub::*;

#[cfg(not(unix))]
mod stub {
    use crate::error::{Error, Result};
    use crate::pty::terminal_io::TerminalIo;
    use std::path::Path;
    use std::sync::Arc;

    /// The host client is Unix-only in this wave.
    pub struct HostClient;
    pub struct HostedTerminal;

    impl HostClient {
        pub fn connect(_path: &Path) -> Result<Arc<HostClient>> {
            Err(Error::msg("the PTY host is not supported on this platform yet"))
        }
    }

    impl TerminalIo for HostedTerminal {
        fn write(&self, _bytes: &[u8]) -> Result<()> {
            Err(Error::msg("unsupported"))
        }
        fn resize(&self, _cols: u16, _rows: u16) -> Result<()> {
            Err(Error::msg("unsupported"))
        }
        fn snapshot(&self) -> Result<Vec<u8>> {
            Err(Error::msg("unsupported"))
        }
        fn buffer_len(&self) -> usize {
            0
        }
        fn is_remote(&self) -> bool {
            true
        }
    }
}

#[cfg(unix)]
mod imp {
    use crate::error::{Error, Result};
    use crate::pty::backpressure::IpcPipe;
    use crate::pty::terminal_io::TerminalIo;
    use crate::pty_host::protocol::{
        encode, ClientMsg, Control, Frame, FrameDecoder, HistoryRecord, HostMsg,
        SpawnKind, TerminalIds, TerminalInfo, MAX_DATA_CHUNK, PROTOCOL_VERSION,
    };
    use std::collections::{BTreeMap, HashMap, HashSet};
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    type ExitCb = Box<dyn FnOnce(Option<i32>) + Send>;
    type HistorySink = Box<dyn FnMut(HistoryRecord) + Send>;
    type SnapshotWaiter = (u64, Sender<Vec<u8>>);
    type GapCb = Arc<dyn Fn(&str, u64, u64) + Send + Sync>;

    #[derive(Clone, Debug)]
    pub struct ClientOptions {
        /// Spawn / list / snapshot replies.
        pub request_timeout: Duration,
        pub handshake_timeout: Duration,
        pub reconnect_initial: Duration,
        pub reconnect_max: Duration,
        pub app_version: String,
    }

    impl Default for ClientOptions {
        fn default() -> Self {
            Self {
                request_timeout: Duration::from_secs(10),
                handshake_timeout: Duration::from_secs(5),
                reconnect_initial: Duration::from_millis(100),
                reconnect_max: Duration::from_secs(2),
                app_version: env!("CARGO_PKG_VERSION").to_string(),
            }
        }
    }

    struct Term {
        info: TerminalInfo,
        /// Offset of the next output byte the app expects.
        next_expected: u64,
        /// Ring-buffer capacity (`u64::MAX` when unknown, e.g. adopted).
        capacity: u64,
        exited: Option<Option<i32>>,
        /// Exit reported by the host while output up to `.1` is still to
        /// be replayed; fired once the replay has caught up.
        deferred_exit: Option<(Option<i32>, u64)>,
    }

    struct PendingSpawn {
        tx: Sender<std::result::Result<TerminalInfo, String>>,
        buffer_bytes: u64,
    }

    #[derive(Default)]
    struct Core {
        terminals: HashMap<String, Term>,
        spawns: HashMap<u64, PendingSpawn>,
        snapshots: HashMap<String, Vec<SnapshotWaiter>>,
        lists: Vec<Sender<Vec<TerminalInfo>>>,
    }

    #[derive(Default)]
    struct HistState {
        acked: u64,
        max_processed: u64,
        seen: HashSet<u64>,
        parked: BTreeMap<u64, (String, HistoryRecord)>,
    }

    struct Inner {
        path: PathBuf,
        opts: ClientOptions,
        writer: Mutex<Option<UnixStream>>,
        connected: AtomicBool,
        shutting_down: AtomicBool,
        next_id: AtomicU64,
        host_id: Mutex<String>,
        host_version: Mutex<String>,
        welcome_terminals: Mutex<Vec<TerminalInfo>>,
        core: Mutex<Core>,
        hist: Mutex<HistState>,
        history_sinks: Mutex<HashMap<String, HistorySink>>,
        exit_cbs: Mutex<HashMap<String, ExitCb>>,
        output: Mutex<Option<IpcPipe>>,
        gap_cb: Mutex<Option<GapCb>>,
    }

    fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|p| p.into_inner())
    }

    struct Connection {
        stream: UnixStream,
        decoder: FrameDecoder,
        pending: Vec<Frame>,
        welcome: Vec<TerminalInfo>,
    }

    fn connect_and_handshake(inner: &Inner) -> Result<(Connection, HostWelcome)> {
        let mut stream = UnixStream::connect(&inner.path)
            .map_err(|e| Error::msg(format!("cannot connect to the PTY host: {e}")))?;
        stream.set_read_timeout(Some(inner.opts.handshake_timeout))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let hello = Frame::Control(Control::Client(ClientMsg::Hello {
            protocol: PROTOCOL_VERSION,
            app_version: inner.opts.app_version.clone(),
        }));
        stream.write_all(&encode(&hello))?;
        let mut decoder = FrameDecoder::new();
        let mut buf = [0u8; 8192];
        let mut pending: Vec<Frame> = Vec::new();
        let welcome = loop {
            let n = stream
                .read(&mut buf)
                .map_err(|e| Error::msg(format!("PTY host handshake failed: {e}")))?;
            if n == 0 {
                return Err(Error::msg("PTY host closed the connection during handshake"));
            }
            let frames = decoder
                .push(&buf[..n])
                .map_err(|e| Error::msg(format!("bad frame from PTY host: {e}")))?;
            let mut found = None;
            for frame in frames {
                match (&found, frame) {
                    (None, Frame::Control(Control::Host(HostMsg::Welcome {
                        protocol,
                        host_version,
                        host_id,
                        terminals,
                    }))) => found = Some((protocol, host_version, host_id, terminals)),
                    (None, Frame::Control(Control::Host(HostMsg::Error { message }))) => {
                        return Err(Error::msg(format!("PTY host refused the connection: {message}")))
                    }
                    (_, other) => pending.push(other),
                }
            }
            if let Some(w) = found {
                break w;
            }
        };
        let (protocol, host_version, host_id, terminals) = welcome;
        if protocol != PROTOCOL_VERSION {
            return Err(Error::msg(format!(
                "PTY host protocol mismatch: host speaks v{protocol}, app speaks v{PROTOCOL_VERSION} (host {host_version})"
            )));
        }
        stream.set_read_timeout(None)?;
        Ok((
            Connection { stream, decoder, pending, welcome: terminals },
            HostWelcome { host_id, host_version },
        ))
    }

    struct HostWelcome {
        host_id: String,
        host_version: String,
    }

    impl Inner {
        fn send_frame(&self, frame: &Frame) -> Result<()> {
            self.send_bytes(&encode(frame))
        }

        fn send_bytes(&self, bytes: &[u8]) -> Result<()> {
            let mut guard = lock(&self.writer);
            let Some(stream) = guard.as_mut() else {
                return Err(Error::msg("PTY host is disconnected"));
            };
            if let Err(error) = stream.write_all(bytes) {
                // Wake the reader so the supervisor reconnects.
                let _ = stream.shutdown(std::net::Shutdown::Both);
                *guard = None;
                self.connected.store(false, Ordering::SeqCst);
                return Err(Error::msg(format!("PTY host write failed: {error}")));
            }
            Ok(())
        }

        fn send_msg(&self, msg: ClientMsg) -> Result<()> {
            self.send_frame(&Frame::Control(Control::Client(msg)))
        }

        fn report_gap(&self, id: &str, expected: u64, got: u64) {
            let cb = lock(&self.gap_cb).clone();
            match cb {
                Some(cb) => cb(id, expected, got),
                None => eprintln!(
                    "pty-host: output gap on {id}: expected offset {expected}, got {got}"
                ),
            }
        }

        fn finish(&self, id: &str, code: Option<i32>) {
            let cb = {
                let mut core = lock(&self.core);
                let Some(term) = core.terminals.get_mut(id) else { return };
                if term.exited.is_some() {
                    return;
                }
                term.exited = Some(code);
                term.info.exited = Some(code);
                term.deferred_exit = None;
                lock(&self.exit_cbs).remove(id)
            };
            if let Some(cb) = cb {
                cb(code);
            }
        }

        /// Merge a host-reported snapshot of a terminal into our cache.
        fn apply_info(&self, info: TerminalInfo) {
            let id = info.ids.run_event_id.clone();
            let fire = {
                let mut core = lock(&self.core);
                let Some(term) = core.terminals.get_mut(&id) else { return };
                let exited = info.exited;
                let next_seq = info.next_seq;
                term.info = info;
                match exited {
                    Some(code) if term.exited.is_none() => {
                        if term.next_expected >= next_seq {
                            Some(code)
                        } else {
                            term.deferred_exit = Some((code, next_seq));
                            None
                        }
                    }
                    _ => {
                        term.info.exited = term.exited;
                        None
                    }
                }
            };
            if let Some(code) = fire {
                self.finish(&id, code);
            }
        }

        fn register(&self, info: TerminalInfo, next_expected: u64, capacity: u64) {
            let id = info.ids.run_event_id.clone();
            let exited = info.exited;
            lock(&self.core).terminals.insert(
                id.clone(),
                Term {
                    info: TerminalInfo { exited: None, ..info },
                    next_expected,
                    capacity,
                    exited: None,
                    deferred_exit: None,
                },
            );
            if let Some(code) = exited {
                self.finish(&id, code);
            }
        }

        fn deliver_output(&self, id: &str, seq: u64, mut data: Vec<u8>) {
            let mut gap = None;
            let fire;
            {
                let mut core = lock(&self.core);
                let Some(term) = core.terminals.get_mut(id) else { return };
                let end = seq + data.len() as u64;
                if end <= term.next_expected {
                    return; // duplicate
                }
                if seq < term.next_expected {
                    data.drain(..(term.next_expected - seq) as usize); // overlap
                } else if seq > term.next_expected {
                    gap = Some((term.next_expected, seq));
                }
                term.next_expected = end;
                fire = match term.deferred_exit {
                    Some((code, at)) if end >= at => Some(code),
                    _ => None,
                };
            }
            if let Some((expected, got)) = gap {
                self.report_gap(id, expected, got);
            }
            if let Some(pipe) = lock(&self.output).as_ref() {
                pipe.push(id.to_string(), data);
            }
            if let Some(code) = fire {
                self.finish(id, code);
            }
        }

        fn handle_history(&self, id: u64, run_event_id: String, record: HistoryRecord) {
            {
                let hist = lock(&self.hist);
                if id <= hist.acked || hist.seen.contains(&id) || hist.parked.contains_key(&id) {
                    return;
                }
            }
            let mut sinks = lock(&self.history_sinks);
            match sinks.get_mut(&run_event_id) {
                Some(sink) => {
                    sink(record);
                    {
                        let mut hist = lock(&self.hist);
                        hist.seen.insert(id);
                        hist.max_processed = hist.max_processed.max(id);
                    }
                    drop(sinks);
                    self.maybe_ack();
                }
                None => {
                    lock(&self.hist).parked.insert(id, (run_event_id, record));
                }
            }
        }

        fn maybe_ack(&self) {
            let target = {
                let hist = lock(&self.hist);
                let target = match hist.parked.keys().next() {
                    Some(first) => first - 1,
                    None => hist.max_processed,
                };
                if target <= hist.acked {
                    return;
                }
                target
            };
            if self.send_msg(ClientMsg::AckHistory { up_to: target }).is_ok() {
                let mut hist = lock(&self.hist);
                hist.acked = hist.acked.max(target);
                let acked = hist.acked;
                hist.seen.retain(|id| *id > acked);
            }
        }

        fn handle_frame(&self, frame: Frame) {
            match frame {
                Frame::Output { run_event_id, seq, data } => {
                    self.deliver_output(&run_event_id, seq, data)
                }
                Frame::Snapshot { run_event_id, data, .. } => {
                    let waiter = {
                        let mut core = lock(&self.core);
                        match core.snapshots.get_mut(&run_event_id) {
                            Some(list) if !list.is_empty() => Some(list.remove(0)),
                            _ => None,
                        }
                    };
                    if let Some((_, tx)) = waiter {
                        let _ = tx.send(data);
                    }
                }
                Frame::Input { .. } => {}
                Frame::Control(Control::Client(_)) => {}
                Frame::Control(Control::Host(msg)) => self.handle_host(msg),
            }
        }

        fn handle_host(&self, msg: HostMsg) {
            match msg {
                HostMsg::Welcome { .. } | HostMsg::Pong { .. } => {}
                HostMsg::Spawned { ticket, info } => {
                    let pending = lock(&self.core).spawns.remove(&ticket);
                    match pending {
                        Some(p) => {
                            self.register(info.clone(), 0, p.buffer_bytes);
                            let _ = p.tx.send(Ok(info));
                        }
                        None => {
                            // The caller gave up waiting: don't leak the terminal.
                            let _ = self.send_msg(ClientMsg::Stop {
                                run_event_id: info.ids.run_event_id,
                                force: true,
                            });
                        }
                    }
                }
                HostMsg::SpawnFailed { ticket, error } => {
                    if let Some(p) = lock(&self.core).spawns.remove(&ticket) {
                        let _ = p.tx.send(Err(error));
                    }
                }
                HostMsg::Terminals { terminals } => {
                    let waiters = std::mem::take(&mut lock(&self.core).lists);
                    for info in terminals.iter().cloned() {
                        self.apply_info(info);
                    }
                    for tx in waiters {
                        let _ = tx.send(terminals.clone());
                    }
                }
                HostMsg::Subscribed { run_event_id, start_seq } => {
                    let mut gap = None;
                    let fire;
                    {
                        let mut core = lock(&self.core);
                        let Some(term) = core.terminals.get_mut(&run_event_id) else { return };
                        if start_seq > term.next_expected {
                            gap = Some((term.next_expected, start_seq));
                            term.next_expected = start_seq;
                        }
                        fire = match term.deferred_exit {
                            Some((code, at)) if term.next_expected >= at => Some(code),
                            _ => None,
                        };
                    }
                    if let Some((expected, got)) = gap {
                        self.report_gap(&run_event_id, expected, got);
                    }
                    if let Some(code) = fire {
                        self.finish(&run_event_id, code);
                    }
                }
                HostMsg::Exited { run_event_id, code } => self.finish(&run_event_id, code),
                HostMsg::History { id, run_event_id, record } => {
                    self.handle_history(id, run_event_id, record)
                }
                HostMsg::Error { message } => eprintln!("pty-host: error from host: {message}"),
            }
        }

        fn on_disconnect(&self) {
            self.connected.store(false, Ordering::SeqCst);
            if let Some(stream) = lock(&self.writer).take() {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
            let mut core = lock(&self.core);
            for (_, p) in core.spawns.drain() {
                let _ = p.tx.send(Err("PTY host disconnected".into()));
            }
            core.snapshots.clear();
            core.lists.clear();
        }

        /// Make `conn` the live connection: publish the writer, reconcile our
        /// terminals with the host's list and resume every live stream.
        fn install(&self, conn: &Connection, reconnect: bool) {
            *lock(&self.writer) = conn.stream.try_clone().ok();
            self.connected.store(true, Ordering::SeqCst);
            if !reconnect {
                return;
            }
            let tracked: Vec<(String, u64, bool)> = lock(&self.core)
                .terminals
                .iter()
                .map(|(id, t)| (id.clone(), t.next_expected, t.exited.is_some()))
                .collect();
            for (id, next_expected, exited) in tracked {
                if exited {
                    continue;
                }
                match conn.welcome.iter().find(|i| i.ids.run_event_id == id) {
                    None => self.finish(&id, None), // host restarted: terminal is gone
                    Some(info) => {
                        self.apply_info(info.clone());
                        let _ = self.send_msg(ClientMsg::Subscribe {
                            run_event_id: id,
                            from_offset: next_expected,
                        });
                    }
                }
            }
            self.maybe_ack();
        }
    }

    fn read_loop(inner: &Inner, mut conn: Connection) {
        for frame in std::mem::take(&mut conn.pending) {
            inner.handle_frame(frame);
        }
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = match conn.stream.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            };
            match conn.decoder.push(&buf[..n]) {
                Ok(frames) => {
                    for frame in frames {
                        inner.handle_frame(frame);
                    }
                }
                Err(error) => {
                    eprintln!("pty-host: bad frame, dropping connection: {error}");
                    return;
                }
            }
        }
    }

    fn supervise(inner: Arc<Inner>, first: Connection) {
        let mut next = Some(first);
        loop {
            if let Some(conn) = next.take() {
                read_loop(&inner, conn);
            }
            inner.on_disconnect();
            if inner.shutting_down.load(Ordering::SeqCst) {
                return;
            }
            let mut delay = inner.opts.reconnect_initial;
            next = loop {
                if inner.shutting_down.load(Ordering::SeqCst) {
                    return;
                }
                match connect_and_handshake(&inner) {
                    Ok((conn, welcome)) => {
                        *lock(&inner.host_id) = welcome.host_id;
                        *lock(&inner.host_version) = welcome.host_version;
                        inner.install(&conn, true);
                        break Some(conn);
                    }
                    Err(error) => {
                        if error.to_string().contains("protocol mismatch") {
                            eprintln!("pty-host: giving up reconnecting: {error}");
                            return;
                        }
                        sleep_unless_shutdown(&inner, delay);
                        delay = (delay * 2).min(inner.opts.reconnect_max);
                    }
                }
            };
        }
    }

    fn sleep_unless_shutdown(inner: &Inner, total: Duration) {
        let end = Instant::now() + total;
        while Instant::now() < end && !inner.shutting_down.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10).min(total));
        }
    }

    pub struct HostClient {
        inner: Arc<Inner>,
    }

    impl HostClient {
        pub fn connect(path: &Path) -> Result<Arc<HostClient>> {
            Self::connect_with(path, ClientOptions::default())
        }

        /// Connect and handshake. Fails with a clear message on a protocol
        /// mismatch. Call [`HostClient::set_output`] right after, before
        /// spawning or adopting terminals.
        pub fn connect_with(path: &Path, opts: ClientOptions) -> Result<Arc<HostClient>> {
            let inner = Arc::new(Inner {
                path: path.to_path_buf(),
                opts,
                writer: Mutex::new(None),
                connected: AtomicBool::new(false),
                shutting_down: AtomicBool::new(false),
                next_id: AtomicU64::new(1),
                host_id: Mutex::new(String::new()),
                host_version: Mutex::new(String::new()),
                welcome_terminals: Mutex::new(Vec::new()),
                core: Mutex::new(Core::default()),
                hist: Mutex::new(HistState::default()),
                history_sinks: Mutex::new(HashMap::new()),
                exit_cbs: Mutex::new(HashMap::new()),
                output: Mutex::new(None),
                gap_cb: Mutex::new(None),
            });
            let (conn, welcome) = connect_and_handshake(&inner)?;
            *lock(&inner.host_id) = welcome.host_id;
            *lock(&inner.host_version) = welcome.host_version;
            *lock(&inner.welcome_terminals) = conn.welcome.clone();
            inner.install(&conn, false);
            let worker = inner.clone();
            std::thread::Builder::new()
                .name("pty-host-client".into())
                .spawn(move || supervise(worker, conn))
                .map_err(|e| Error::msg(format!("cannot start PTY host reader: {e}")))?;
            Ok(Arc::new(HostClient { inner }))
        }

        pub fn host_id(&self) -> String {
            lock(&self.inner.host_id).clone()
        }

        pub fn host_version(&self) -> String {
            lock(&self.inner.host_version).clone()
        }

        pub fn is_connected(&self) -> bool {
            self.inner.connected.load(Ordering::SeqCst)
        }

        /// Where `Output` frames go. Output arriving with no pipe set is
        /// counted as received but dropped (it stays in the host's ring and
        /// is available through `snapshot`).
        pub fn set_output(&self, pipe: IpcPipe) {
            *lock(&self.inner.output) = Some(pipe);
        }

        /// Called with `(run_event_id, expected_offset, received_offset)` when
        /// output bytes were skipped (ring overflow in the host). Default: log.
        pub fn on_gap(&self, cb: impl Fn(&str, u64, u64) + Send + Sync + 'static) {
            *lock(&self.inner.gap_cb) = Some(Arc::new(cb));
        }

        /// Fires once with the exit code. Works before or after spawn and for
        /// terminals that already exited (fires immediately).
        pub fn on_exit(&self, run_event_id: &str, cb: impl FnOnce(Option<i32>) + Send + 'static) {
            let core = lock(&self.inner.core);
            if let Some(code) = core.terminals.get(run_event_id).and_then(|t| t.exited) {
                drop(core);
                cb(code);
                return;
            }
            lock(&self.inner.exit_cbs).insert(run_event_id.to_string(), Box::new(cb));
        }

        /// Receives shell-integration records for a terminal; each is acked
        /// to the host only after the sink returns. Records that arrive
        /// before a sink exists are held (and not acked) until one is set.
        /// The sink runs on the reader thread.
        pub fn set_history_sink(
            &self,
            run_event_id: &str,
            mut sink: impl FnMut(HistoryRecord) + Send + 'static,
        ) {
            {
                let mut sinks = lock(&self.inner.history_sinks);
                let parked: Vec<(u64, HistoryRecord)> = {
                    let mut hist = lock(&self.inner.hist);
                    let ids: Vec<u64> = hist
                        .parked
                        .iter()
                        .filter(|(_, (run, _))| run == run_event_id)
                        .map(|(id, _)| *id)
                        .collect();
                    ids.into_iter()
                        .filter_map(|id| hist.parked.remove(&id).map(|(_, r)| (id, r)))
                        .collect()
                };
                for (id, record) in parked {
                    sink(record);
                    let mut hist = lock(&self.inner.hist);
                    hist.seen.insert(id);
                    hist.max_processed = hist.max_processed.max(id);
                }
                sinks.insert(run_event_id.to_string(), Box::new(sink));
            }
            self.inner.maybe_ack();
        }

        pub fn spawn(
            &self,
            ids: TerminalIds,
            kind: SpawnKind,
            cols: u16,
            rows: u16,
            buffer_bytes: u64,
        ) -> Result<TerminalInfo> {
            let ticket = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
            let run_event_id = ids.run_event_id.clone();
            let (tx, rx) = channel();
            lock(&self.inner.core)
                .spawns
                .insert(ticket, PendingSpawn { tx, buffer_bytes });
            let sent = self.inner.send_msg(ClientMsg::Spawn {
                ticket,
                ids,
                kind,
                cols,
                rows,
                buffer_bytes,
            });
            if let Err(error) = sent {
                lock(&self.inner.core).spawns.remove(&ticket);
                return Err(error);
            }
            match rx.recv_timeout(self.inner.opts.request_timeout) {
                Ok(Ok(info)) => {
                    // Output is streamed only after a subscription.
                    let _ = self.inner.send_msg(ClientMsg::Subscribe {
                        run_event_id,
                        from_offset: 0,
                    });
                    Ok(info)
                }
                Ok(Err(error)) => Err(Error::msg(format!("PTY host could not spawn: {error}"))),
                Err(_) => {
                    lock(&self.inner.core).spawns.remove(&ticket);
                    Err(Error::msg("PTY host did not answer the spawn request in time"))
                }
            }
        }

        /// The terminal handle for a spawned/adopted terminal.
        pub fn terminal(&self, run_event_id: &str) -> Option<Arc<HostedTerminal>> {
            lock(&self.inner.core)
                .terminals
                .contains_key(run_event_id)
                .then(|| self.handle(run_event_id))
        }

        fn handle(&self, run_event_id: &str) -> Arc<HostedTerminal> {
            Arc::new(HostedTerminal {
                inner: self.inner.clone(),
                run_event_id: run_event_id.to_string(),
            })
        }

        /// Drop our bookkeeping for a terminal that is finished and cleaned up.
        pub fn forget(&self, run_event_id: &str) {
            lock(&self.inner.core).terminals.remove(run_event_id);
            lock(&self.inner.exit_cbs).remove(run_event_id);
            lock(&self.inner.history_sinks).remove(run_event_id);
        }

        /// Ask the host for its terminals (also refreshes cached infos).
        pub fn list(&self) -> Result<Vec<TerminalInfo>> {
            let (tx, rx) = channel();
            lock(&self.inner.core).lists.push(tx);
            self.inner.send_msg(ClientMsg::List)?;
            rx.recv_timeout(self.inner.opts.request_timeout)
                .map_err(|_| Error::msg("PTY host did not answer the list request in time"))
        }

        /// Terminals the host already has that this client doesn't track yet
        /// (a new app instance after a restart): they are registered, streamed
        /// live from now on (use `snapshot` to redraw), and returned with a
        /// handle each. Exit callbacks registered afterwards fire immediately
        /// for terminals that already exited.
        pub fn adopt_existing(&self) -> Result<Vec<(TerminalInfo, Arc<HostedTerminal>)>> {
            let infos = match self.list() {
                Ok(infos) => infos,
                Err(_) => lock(&self.inner.welcome_terminals).clone(),
            };
            let mut adopted = Vec::new();
            for info in infos {
                let id = info.ids.run_event_id.clone();
                if lock(&self.inner.core).terminals.contains_key(&id) {
                    continue;
                }
                let exited = info.exited.is_some();
                let from = info.next_seq;
                self.inner.register(info.clone(), from, u64::MAX);
                if !exited {
                    let _ = self.inner.send_msg(ClientMsg::Subscribe {
                        run_event_id: id.clone(),
                        from_offset: from,
                    });
                }
                adopted.push((info, self.handle(&id)));
            }
            Ok(adopted)
        }

        /// `true`: ask the host to stop every terminal and exit. `false`:
        /// detach only; the host and its terminals keep running. Also ends
        /// reconnecting.
        pub fn shutdown(&self, stop_terminals: bool) {
            let inner = &self.inner;
            inner.shutting_down.store(true, Ordering::SeqCst);
            let _ = inner.send_msg(ClientMsg::Shutdown { stop_terminals });
            if let Some(stream) = lock(&inner.writer).take() {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
            inner.connected.store(false, Ordering::SeqCst);
        }
    }

    impl Drop for HostClient {
        fn drop(&mut self) {
            // Detach quietly; never stops terminals implicitly.
            self.inner.shutting_down.store(true, Ordering::SeqCst);
            if let Some(stream) = lock(&self.inner.writer).take() {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        }
    }

    pub struct HostedTerminal {
        inner: Arc<Inner>,
        run_event_id: String,
    }

    impl HostedTerminal {
        pub fn run_event_id(&self) -> &str {
            &self.run_event_id
        }

        /// Cached info with `next_seq` / `exited` kept current.
        pub fn info(&self) -> Option<TerminalInfo> {
            lock(&self.inner.core).terminals.get(&self.run_event_id).map(|t| {
                let mut info = t.info.clone();
                info.next_seq = info.next_seq.max(t.next_expected);
                info.exited = t.exited;
                info
            })
        }

        pub fn exit_status(&self) -> Option<Option<i32>> {
            lock(&self.inner.core)
                .terminals
                .get(&self.run_event_id)
                .and_then(|t| t.exited)
        }
    }

    impl TerminalIo for HostedTerminal {
        fn write(&self, bytes: &[u8]) -> Result<()> {
            let mut out = Vec::with_capacity(bytes.len() + 64);
            for chunk in bytes.chunks(MAX_DATA_CHUNK) {
                out.extend_from_slice(&encode(&Frame::Input {
                    run_event_id: self.run_event_id.clone(),
                    data: chunk.to_vec(),
                }));
            }
            if out.is_empty() {
                return Ok(());
            }
            self.inner.send_bytes(&out)
        }

        fn resize(&self, cols: u16, rows: u16) -> Result<()> {
            self.inner.send_msg(ClientMsg::Resize {
                run_event_id: self.run_event_id.clone(),
                cols,
                rows,
            })?;
            if let Some(t) = lock(&self.inner.core).terminals.get_mut(&self.run_event_id) {
                t.info.cols = cols;
                t.info.rows = rows;
            }
            Ok(())
        }

        fn snapshot(&self) -> Result<Vec<u8>> {
            let (tx, rx) = channel();
            let req = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
            lock(&self.inner.core)
                .snapshots
                .entry(self.run_event_id.clone())
                .or_default()
                .push((req, tx));
            let sent = self.inner.send_msg(ClientMsg::Snapshot {
                run_event_id: self.run_event_id.clone(),
            });
            let result = match sent {
                Ok(()) => rx
                    .recv_timeout(self.inner.opts.request_timeout)
                    .map_err(|_| Error::msg("PTY host did not answer the snapshot request in time")),
                Err(error) => Err(error),
            };
            if result.is_err() {
                if let Some(list) = lock(&self.inner.core).snapshots.get_mut(&self.run_event_id) {
                    list.retain(|(id, _)| *id != req);
                }
            }
            result
        }

        fn buffer_len(&self) -> usize {
            lock(&self.inner.core)
                .terminals
                .get(&self.run_event_id)
                .map(|t| {
                    let held = t.next_expected.max(t.info.next_seq).saturating_sub(t.info.oldest_seq);
                    held.min(t.capacity) as usize
                })
                .unwrap_or(0)
        }

        fn is_remote(&self) -> bool {
            true
        }

        /// Sends `Stop`. False when the host can no longer act on it: the
        /// terminal is unknown or already exited, or the host is unreachable.
        fn stop(&self, force: bool) -> bool {
            let live = lock(&self.inner.core)
                .terminals
                .get(&self.run_event_id)
                .is_some_and(|t| t.exited.is_none());
            live && self
                .inner
                .send_msg(ClientMsg::Stop { run_event_id: self.run_event_id.clone(), force })
                .is_ok()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::pty_host::protocol::{HostMsg, SpawnKind};
        use std::collections::VecDeque;
        use std::os::unix::net::UnixListener;
        use std::sync::mpsc;

        const WAIT: Duration = Duration::from_secs(5);

        struct Conn {
            stream: UnixStream,
            decoder: FrameDecoder,
            queue: VecDeque<Frame>,
        }

        impl Conn {
            fn recv_timeout(&mut self, timeout: Duration) -> Option<Frame> {
                let end = Instant::now() + timeout;
                loop {
                    if let Some(frame) = self.queue.pop_front() {
                        return Some(frame);
                    }
                    let left = end.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return None;
                    }
                    self.stream.set_read_timeout(Some(left)).unwrap();
                    let mut buf = [0u8; 65536];
                    match self.stream.read(&mut buf) {
                        Ok(0) | Err(_) => return None,
                        Ok(n) => self.queue.extend(self.decoder.push(&buf[..n]).unwrap()),
                    }
                }
            }

            fn recv(&mut self) -> Frame {
                self.recv_timeout(WAIT).expect("frame from client")
            }

            fn recv_client(&mut self) -> ClientMsg {
                match self.recv() {
                    Frame::Control(Control::Client(msg)) => msg,
                    other => panic!("expected control, got {other:?}"),
                }
            }

            fn send(&mut self, frame: Frame) {
                self.stream.write_all(&encode(&frame)).unwrap();
            }

            fn send_host(&mut self, msg: HostMsg) {
                self.send(Frame::Control(Control::Host(msg)));
            }

            fn kill(self) {
                let _ = self.stream.shutdown(std::net::Shutdown::Both);
            }
        }

        struct FakeHost {
            listener: UnixListener,
            path: PathBuf,
            _dir: tempfile::TempDir,
        }

        impl FakeHost {
            fn new() -> Self {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("h.sock");
                let listener = UnixListener::bind(&path).unwrap();
                Self { listener, path, _dir: dir }
            }

            fn accept_with(&self, protocol: u32, terminals: Vec<TerminalInfo>) -> Conn {
                let (stream, _) = self.listener.accept().unwrap();
                let mut conn = Conn { stream, decoder: FrameDecoder::new(), queue: VecDeque::new() };
                match conn.recv_client() {
                    ClientMsg::Hello { protocol, .. } => assert_eq!(protocol, PROTOCOL_VERSION),
                    other => panic!("expected Hello, got {other:?}"),
                }
                conn.send_host(HostMsg::Welcome {
                    protocol,
                    host_version: "test".into(),
                    host_id: "host-1".into(),
                    terminals,
                });
                conn
            }
        }

        fn fast() -> ClientOptions {
            ClientOptions {
                request_timeout: Duration::from_millis(500),
                handshake_timeout: Duration::from_secs(2),
                reconnect_initial: Duration::from_millis(20),
                reconnect_max: Duration::from_millis(50),
                app_version: "t".into(),
            }
        }

        fn setup(terminals: Vec<TerminalInfo>) -> (Arc<HostClient>, FakeHost, Conn) {
            let host = FakeHost::new();
            let path = host.path.clone();
            let handle = std::thread::spawn(move || HostClient::connect_with(&path, fast()));
            let conn = host.accept_with(PROTOCOL_VERSION, terminals);
            (handle.join().unwrap().unwrap(), host, conn)
        }

        fn ids(run: &str) -> TerminalIds {
            TerminalIds {
                run_event_id: run.into(),
                command_id: "1".into(),
                session_id: "s".into(),
                group_id: "g".into(),
            }
        }

        fn info(run: &str, next_seq: u64, exited: Option<Option<i32>>) -> TerminalInfo {
            TerminalInfo {
                ids: ids(run),
                pid: 42,
                shell_kind: "bash".into(),
                history_level: 1,
                cols: 80,
                rows: 24,
                next_seq,
                oldest_seq: 0,
                exited,
            }
        }

        /// Spawn `run` through the fake host; returns the terminal handle.
        fn spawn_term(client: &Arc<HostClient>, conn: &mut Conn, run: &str) -> Arc<HostedTerminal> {
            let c = client.clone();
            let id = ids(run);
            let t = std::thread::spawn(move || {
                c.spawn(id, SpawnKind::Argv { argv: vec!["sh".into()] }, 80, 24, 1 << 20)
            });
            let ticket = match conn.recv_client() {
                ClientMsg::Spawn { ticket, .. } => ticket,
                other => panic!("expected Spawn, got {other:?}"),
            };
            conn.send_host(HostMsg::Spawned { ticket, info: info(run, 0, None) });
            t.join().unwrap().unwrap();
            assert!(matches!(
                conn.recv_client(),
                ClientMsg::Subscribe { from_offset: 0, .. }
            ));
            client.terminal(run).unwrap()
        }

        fn pipe() -> (IpcPipe, tokio::sync::mpsc::Receiver<(String, Vec<u8>)>) {
            let (tx, rx) = tokio::sync::mpsc::channel(256);
            (IpcPipe::new(tx), rx)
        }

        fn out(rx: &mut tokio::sync::mpsc::Receiver<(String, Vec<u8>)>) -> (String, Vec<u8>) {
            let end = Instant::now() + WAIT;
            loop {
                if let Ok(v) = rx.try_recv() {
                    return v;
                }
                assert!(Instant::now() < end, "no output");
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        fn no_output(rx: &mut tokio::sync::mpsc::Receiver<(String, Vec<u8>)>) {
            std::thread::sleep(Duration::from_millis(100));
            assert!(rx.try_recv().is_err(), "unexpected output");
        }

        fn output(run: &str, seq: u64, data: &[u8]) -> Frame {
            Frame::Output { run_event_id: run.into(), seq, data: data.to_vec() }
        }

        #[test]
        fn handshake_exposes_host_identity() {
            let (client, _host, _conn) = setup(vec![]);
            assert!(client.is_connected());
            assert_eq!(client.host_id(), "host-1");
            assert_eq!(client.host_version(), "test");
        }

        #[test]
        fn protocol_mismatch_is_a_clear_error() {
            let host = FakeHost::new();
            let path = host.path.clone();
            let handle = std::thread::spawn(move || HostClient::connect_with(&path, fast()));
            let _conn = host.accept_with(PROTOCOL_VERSION + 1, vec![]);
            let error = handle.join().unwrap().err().expect("mismatch must fail");
            let text = error.to_string();
            assert!(text.contains("protocol mismatch"), "{text}");
        }

        #[test]
        fn spawn_ticket_roundtrip_and_failure() {
            let (client, _host, mut conn) = setup(vec![]);
            let term = spawn_term(&client, &mut conn, "run:1");
            assert!(term.is_remote());
            assert_eq!(term.info().unwrap().pid, 42);

            let c = client.clone();
            let t = std::thread::spawn(move || {
                c.spawn(ids("run:2"), SpawnKind::Argv { argv: vec![] }, 80, 24, 10)
            });
            let ticket = match conn.recv_client() {
                ClientMsg::Spawn { ticket, ids, cols, rows, buffer_bytes, .. } => {
                    assert_eq!(ids.run_event_id, "run:2");
                    assert_eq!((cols, rows, buffer_bytes), (80, 24, 10));
                    ticket
                }
                other => panic!("{other:?}"),
            };
            conn.send_host(HostMsg::SpawnFailed { ticket, error: "no such shell".into() });
            let error = t.join().unwrap().unwrap_err().to_string();
            assert!(error.contains("no such shell"), "{error}");
            assert!(client.terminal("run:2").is_none());
        }

        #[test]
        fn spawn_times_out_and_stops_a_late_terminal() {
            let (client, _host, mut conn) = setup(vec![]);
            let c = client.clone();
            let t = std::thread::spawn(move || {
                c.spawn(ids("run:late"), SpawnKind::Argv { argv: vec![] }, 80, 24, 10)
            });
            let ticket = match conn.recv_client() {
                ClientMsg::Spawn { ticket, .. } => ticket,
                other => panic!("{other:?}"),
            };
            assert!(t.join().unwrap().is_err());
            conn.send_host(HostMsg::Spawned { ticket, info: info("run:late", 0, None) });
            assert_eq!(
                conn.recv_client(),
                ClientMsg::Stop { run_event_id: "run:late".into(), force: true }
            );
        }

        #[test]
        fn input_resize_stop_framing() {
            let (client, _host, mut conn) = setup(vec![]);
            let term = spawn_term(&client, &mut conn, "run:1");

            let big = vec![b'x'; MAX_DATA_CHUNK * 2 + 10];
            term.write(&big).unwrap();
            let mut total = 0;
            for expected in [MAX_DATA_CHUNK, MAX_DATA_CHUNK, 10] {
                match conn.recv() {
                    Frame::Input { run_event_id, data } => {
                        assert_eq!(run_event_id, "run:1");
                        assert_eq!(data.len(), expected);
                        total += data.len();
                    }
                    other => panic!("{other:?}"),
                }
            }
            assert_eq!(total, big.len());

            term.resize(120, 40).unwrap();
            assert_eq!(
                conn.recv_client(),
                ClientMsg::Resize { run_event_id: "run:1".into(), cols: 120, rows: 40 }
            );
            assert_eq!(term.info().unwrap().cols, 120);

            assert!(term.stop(true));
            assert_eq!(
                conn.recv_client(),
                ClientMsg::Stop { run_event_id: "run:1".into(), force: true }
            );
            conn.send_host(HostMsg::Exited { run_event_id: "run:1".into(), code: Some(0) });
            let end = Instant::now() + WAIT;
            while term.exit_status().is_none() {
                assert!(Instant::now() < end);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(!term.stop(false), "nothing left to stop once exited");
        }

        #[test]
        fn output_is_ordered_deduplicated_and_gaps_reported() {
            let (client, _host, mut conn) = setup(vec![]);
            let (p, mut rx) = pipe();
            client.set_output(p);
            let gaps = Arc::new(Mutex::new(Vec::new()));
            let g = gaps.clone();
            client.on_gap(move |id, e, got| g.lock().unwrap().push((id.to_string(), e, got)));
            let term = spawn_term(&client, &mut conn, "run:1");

            conn.send(output("run:1", 0, b"abc"));
            conn.send(output("run:1", 0, b"abc")); // duplicate
            conn.send(output("run:1", 3, b"def"));
            conn.send(output("run:1", 2, b"cdefg")); // overlap: only "g" is new
            conn.send(output("run:1", 20, b"zz")); // gap 7..20
            assert_eq!(out(&mut rx), ("run:1".into(), b"abc".to_vec()));
            assert_eq!(out(&mut rx), ("run:1".into(), b"def".to_vec()));
            assert_eq!(out(&mut rx), ("run:1".into(), b"g".to_vec()));
            assert_eq!(out(&mut rx), ("run:1".into(), b"zz".to_vec()));
            no_output(&mut rx);
            assert_eq!(*gaps.lock().unwrap(), vec![("run:1".to_string(), 7, 20)]);
            assert_eq!(term.buffer_len(), 22);
        }

        #[test]
        fn reconnect_resumes_from_the_right_offset() {
            let (client, host, mut conn) = setup(vec![]);
            let (p, mut rx) = pipe();
            client.set_output(p);
            let _term = spawn_term(&client, &mut conn, "run:1");
            conn.send(output("run:1", 0, b"hello"));
            assert_eq!(out(&mut rx).1, b"hello");

            conn.kill();
            let mut conn = host.accept_with(PROTOCOL_VERSION, vec![info("run:1", 9, None)]);
            assert_eq!(
                conn.recv_client(),
                ClientMsg::Subscribe { run_event_id: "run:1".into(), from_offset: 5 }
            );
            conn.send_host(HostMsg::Subscribed { run_event_id: "run:1".into(), start_seq: 5 });
            conn.send(output("run:1", 3, b"lo!!!!")); // replay overlapping what we saw
            assert_eq!(out(&mut rx).1, b"!!!!");
            no_output(&mut rx);
            assert!(client.is_connected());
        }

        #[test]
        fn writes_fail_while_disconnected() {
            let (client, host, mut conn) = setup(vec![]);
            let term = spawn_term(&client, &mut conn, "run:1");
            conn.kill();
            let end = Instant::now() + WAIT;
            while client.is_connected() {
                assert!(Instant::now() < end);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(term.write(b"x").is_err());
            assert!(term.resize(1, 1).is_err());
            assert!(!term.stop(false));
            drop(host);
        }

        #[test]
        fn shutdown_stops_reconnecting() {
            let (client, host, conn) = setup(vec![]);
            client.shutdown(false);
            let mut conn = conn;
            assert_eq!(
                conn.recv_client(),
                ClientMsg::Shutdown { stop_terminals: false }
            );
            host.listener.set_nonblocking(true).unwrap();
            std::thread::sleep(Duration::from_millis(300));
            assert!(host.listener.accept().is_err(), "client reconnected after shutdown");
        }

        #[test]
        fn history_is_acked_only_after_the_sink_returns() {
            let (client, _host, mut conn) = setup(vec![]);
            let _term = spawn_term(&client, &mut conn, "run:1");
            let (started_tx, started_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel::<()>();
            let got = Arc::new(Mutex::new(Vec::new()));
            let g = got.clone();
            client.set_history_sink("run:1", move |record| {
                started_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                g.lock().unwrap().push(record.command_line);
            });
            let record = HistoryRecord {
                command_line: "ls".into(),
                shell_kind: "bash".into(),
                cwd: None,
                exit_code: Some(0),
            };
            conn.send_host(HostMsg::History { id: 1, run_event_id: "run:1".into(), record: record.clone() });
            started_rx.recv_timeout(WAIT).unwrap();
            assert!(
                conn.recv_timeout(Duration::from_millis(200)).is_none(),
                "acked before the sink returned"
            );
            release_tx.send(()).unwrap();
            assert_eq!(conn.recv_client(), ClientMsg::AckHistory { up_to: 1 });
            assert_eq!(*got.lock().unwrap(), vec!["ls".to_string()]);

            // A re-sent record (after reconnect) is neither re-run nor re-acked.
            conn.send_host(HostMsg::History { id: 1, run_event_id: "run:1".into(), record });
            assert!(conn.recv_timeout(Duration::from_millis(200)).is_none());
            assert_eq!(got.lock().unwrap().len(), 1);
        }

        #[test]
        fn history_without_a_sink_is_held_not_acked() {
            let (client, _host, mut conn) = setup(vec![]);
            let _term = spawn_term(&client, &mut conn, "run:1");
            let record = HistoryRecord {
                command_line: "pwd".into(),
                shell_kind: "bash".into(),
                cwd: None,
                exit_code: None,
            };
            conn.send_host(HostMsg::History { id: 1, run_event_id: "run:1".into(), record });
            assert!(conn.recv_timeout(Duration::from_millis(200)).is_none());
            let got = Arc::new(Mutex::new(Vec::new()));
            let g = got.clone();
            client.set_history_sink("run:1", move |r| g.lock().unwrap().push(r.command_line));
            assert_eq!(conn.recv_client(), ClientMsg::AckHistory { up_to: 1 });
            assert_eq!(*got.lock().unwrap(), vec!["pwd".to_string()]);
        }

        #[test]
        fn snapshot_roundtrip_and_timeout() {
            let (client, _host, mut conn) = setup(vec![]);
            let term = spawn_term(&client, &mut conn, "run:1");

            let t = term.clone();
            let h = std::thread::spawn(move || t.snapshot());
            assert!(matches!(conn.recv_client(), ClientMsg::Snapshot { .. }));
            conn.send(Frame::Snapshot { run_event_id: "run:1".into(), start_seq: 0, data: b"buf".to_vec() });
            assert_eq!(h.join().unwrap().unwrap(), b"buf");

            let started = Instant::now();
            let error = term.snapshot().unwrap_err().to_string();
            assert!(error.contains("in time"), "{error}");
            assert!(started.elapsed() < Duration::from_secs(3));
            // The stale request must not swallow the next answer.
            assert!(matches!(conn.recv_client(), ClientMsg::Snapshot { .. }));
            let t = term.clone();
            let h = std::thread::spawn(move || t.snapshot());
            assert!(matches!(conn.recv_client(), ClientMsg::Snapshot { .. }));
            conn.send(Frame::Snapshot { run_event_id: "run:1".into(), start_seq: 0, data: b"two".to_vec() });
            assert_eq!(h.join().unwrap().unwrap(), b"two");
        }

        #[test]
        fn exit_callbacks_before_and_after_spawn_and_for_exited_terminals() {
            let (client, _host, mut conn) = setup(vec![
                info("old:alive", 100, None),
                info("old:dead", 50, Some(Some(7))),
            ]);
            // Registered before the terminal is known.
            let (tx, rx) = mpsc::channel();
            let t1 = tx.clone();
            client.on_exit("run:1", move |c| t1.send(("run:1", c)).unwrap());
            let _t = spawn_term(&client, &mut conn, "run:1");

            let adopted = client.adopt_existing_with_list(&mut conn);
            assert_eq!(adopted.len(), 2);
            let t2 = tx.clone();
            client.on_exit("old:dead", move |c| t2.send(("old:dead", c)).unwrap());
            assert_eq!(rx.recv_timeout(WAIT).unwrap(), ("old:dead", Some(7)));

            // The live adopted one subscribes from its current end.
            assert_eq!(
                conn.recv_client(),
                ClientMsg::Subscribe { run_event_id: "old:alive".into(), from_offset: 100 }
            );
            let t3 = tx.clone();
            client.on_exit("old:alive", move |c| t3.send(("old:alive", c)).unwrap());
            conn.send_host(HostMsg::Exited { run_event_id: "old:alive".into(), code: None });
            assert_eq!(rx.recv_timeout(WAIT).unwrap(), ("old:alive", None));
            conn.send_host(HostMsg::Exited { run_event_id: "run:1".into(), code: Some(0) });
            assert_eq!(rx.recv_timeout(WAIT).unwrap(), ("run:1", Some(0)));
            // Fires once only.
            conn.send_host(HostMsg::Exited { run_event_id: "run:1".into(), code: Some(0) });
            assert!(rx.recv_timeout(Duration::from_millis(150)).is_err());
        }

        impl HostClient {
            /// Runs `adopt_existing` while answering its `List` from the fake host.
            fn adopt_existing_with_list(
                self: &Arc<Self>,
                conn: &mut Conn,
            ) -> Vec<(TerminalInfo, Arc<HostedTerminal>)> {
                let c = self.clone();
                let h = std::thread::spawn(move || c.adopt_existing());
                assert_eq!(conn.recv_client(), ClientMsg::List);
                conn.send_host(HostMsg::Terminals {
                    terminals: vec![
                        info("run:1", 0, None),
                        info("old:alive", 100, None),
                        info("old:dead", 50, Some(Some(7))),
                    ],
                });
                h.join().unwrap().unwrap()
            }
        }

        #[test]
        fn terminal_that_exited_while_disconnected_fires_after_replay() {
            let (client, host, mut conn) = setup(vec![]);
            let (p, mut rx) = pipe();
            client.set_output(p);
            let _t = spawn_term(&client, &mut conn, "run:1");
            let (tx, exit_rx) = mpsc::channel();
            client.on_exit("run:1", move |c| tx.send(c).unwrap());
            conn.kill();
            let mut conn = host.accept_with(PROTOCOL_VERSION, vec![info("run:1", 4, Some(Some(3)))]);
            assert_eq!(
                conn.recv_client(),
                ClientMsg::Subscribe { run_event_id: "run:1".into(), from_offset: 0 }
            );
            assert!(exit_rx.recv_timeout(Duration::from_millis(150)).is_err(), "exit before replay");
            conn.send(output("run:1", 0, b"tail"));
            assert_eq!(out(&mut rx).1, b"tail");
            assert_eq!(exit_rx.recv_timeout(WAIT).unwrap(), Some(3));
        }
    }
}
