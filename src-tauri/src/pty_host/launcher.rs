//! Socket location and permissions, starting a detached host, peer
//! authentication, stale-socket cleanup.
//!
//! The launcher only gets a *connectable, same-uid* socket in front of the
//! caller. The protocol handshake (`Hello`/`Welcome`) is the client's job;
//! [`decide`] encodes the version policy the client applies to the answer.
//!
//! Unix only for now; on other platforms the entry points return
//! [`LauncherError::Unsupported`].

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// File name of the host executable (next to the app executable).
#[cfg(windows)]
pub const HOST_BIN_NAME: &str = "cm-pty-host.exe";
#[cfg(not(windows))]
pub const HOST_BIN_NAME: &str = "cm-pty-host";

/// Default idle exit passed to the host (`--idle-secs`).
pub const DEFAULT_IDLE_SECS: u64 = 600;
/// Default time to wait for a freshly spawned host to accept connections.
pub const DEFAULT_STARTUP_TIMEOUT: Duration = Duration::from_secs(5);
/// Default time to wait for the start lock held by another instance.
pub const DEFAULT_LOCK_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum LauncherError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("{0}")]
    Insecure(String),
    #[error("{0}")]
    HostBinaryNotFound(String),
    #[error("timed out: {0}")]
    Timeout(String),
    #[error("pty host failed to start: {0}")]
    StartFailed(String),
    #[error("pty host is not supported on this platform yet")]
    Unsupported,
}

pub type Result<T> = std::result::Result<T, LauncherError>;

/// A host that accepted a raw connection from the same uid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostEndpoint {
    pub socket: PathBuf,
}

/// What the app should do with a host that answered the handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostDecision {
    /// Same protocol, or one version behind: talk to it.
    Reuse,
    /// Host is older than the supported window: start a new host on
    /// `pty-host-<protocol>.sock` and leave the old one to wind down
    /// (it exits when its terminals are gone).
    StartAlongside,
    /// Host speaks a newer protocol than this app: do not use it, and do not
    /// replace it either; the user should update the app.
    Incompatible,
}

/// Version policy: a host whose protocol is within `N-1..=N` of the app's
/// is reused.
pub fn decide(app_protocol: u32, host_protocol: u32) -> HostDecision {
    if host_protocol > app_protocol {
        HostDecision::Incompatible
    } else if app_protocol - host_protocol <= 1 {
        HostDecision::Reuse
    } else {
        HostDecision::StartAlongside
    }
}

/// Look for the host binary next to `exe` (installed layout), and, when `exe`
/// is a cargo test/example binary under `target/<profile>/deps|examples`, in
/// the profile directory.
pub fn find_host_binary_from(exe: &Path) -> Result<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(dir) = exe.parent() {
        candidates.push(dir.join(HOST_BIN_NAME));
        let name = dir.file_name().and_then(|n| n.to_str());
        if matches!(name, Some("deps") | Some("examples")) {
            if let Some(profile) = dir.parent() {
                candidates.push(profile.join(HOST_BIN_NAME));
            }
        }
    }
    if let Some(found) = candidates.iter().find(|c| c.is_file()) {
        return Ok(found.clone());
    }
    let searched: Vec<String> = candidates.iter().map(|c| c.display().to_string()).collect();
    Err(LauncherError::HostBinaryNotFound(format!(
        "{HOST_BIN_NAME} not found; searched: {}",
        searched.join(", ")
    )))
}

/// [`find_host_binary_from`] for the running executable.
pub fn find_host_binary() -> Result<PathBuf> {
    find_host_binary_from(&std::env::current_exe()?)
}

#[derive(Debug, Clone)]
pub struct EnsureOptions {
    /// Socket to use; its parent directory is created/validated (0700).
    pub socket: PathBuf,
    /// Host executable; `None` = [`find_host_binary`].
    pub host_exe: Option<PathBuf>,
    pub idle_secs: u64,
    pub startup_timeout: Duration,
    pub lock_timeout: Duration,
    /// Where the host's stdout/stderr go (`None` = /dev/null).
    pub log_file: Option<PathBuf>,
}

impl EnsureOptions {
    pub fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            host_exe: None,
            idle_secs: DEFAULT_IDLE_SECS,
            startup_timeout: DEFAULT_STARTUP_TIMEOUT,
            lock_timeout: DEFAULT_LOCK_TIMEOUT,
            log_file: None,
        }
    }
}

#[cfg(unix)]
pub use unix_impl::*;

#[cfg(not(unix))]
pub fn ensure_host(_opts: &EnsureOptions) -> Result<HostEndpoint> {
    Err(LauncherError::Unsupported)
}

#[cfg(unix)]
mod unix_impl {
    use super::*;
    use std::fs::{self, File, OpenOptions};
    use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::os::unix::net::UnixStream;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, ExitStatus, Stdio};
    use std::sync::{Arc, OnceLock};
    use std::time::Instant;

    /// Longest socket path `sockaddr_un` can hold (portable lower bound).
    const MAX_SOCKET_PATH: usize = 100;
    const POLL_INTERVAL: Duration = Duration::from_millis(25);

    pub fn current_uid() -> u32 {
        // SAFETY: getuid never fails and has no preconditions.
        unsafe { libc::getuid() }
    }

    /// Directory holding the socket, lock and log of one user's hosts.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HostPaths {
        dir: PathBuf,
    }

    impl HostPaths {
        /// `$XDG_RUNTIME_DIR/command-manager`, else `/tmp/command-manager-<uid>`.
        pub fn for_current_user() -> Self {
            Self::resolve(std::env::var_os("XDG_RUNTIME_DIR").as_deref(), current_uid())
        }

        pub(crate) fn resolve(xdg: Option<&std::ffi::OsStr>, uid: u32) -> Self {
            let dir = match xdg.map(Path::new) {
                Some(p) if p.is_absolute() => p.join("command-manager"),
                _ => PathBuf::from(format!("/tmp/command-manager-{uid}")),
            };
            Self { dir }
        }

        /// Use `dir` as-is (tests, custom setups).
        pub fn in_dir(dir: impl Into<PathBuf>) -> Self {
            Self { dir: dir.into() }
        }

        pub fn dir(&self) -> &Path {
            &self.dir
        }

        /// Default socket (`pty-host.sock`).
        pub fn socket_path(&self) -> PathBuf {
            self.dir.join("pty-host.sock")
        }

        /// Socket for a host speaking `protocol` (`pty-host-<protocol>.sock`),
        /// used when starting alongside an older, winding-down host.
        pub fn socket_path_for_protocol(&self, protocol: u32) -> PathBuf {
            self.dir.join(format!("pty-host-{protocol}.sock"))
        }

        pub fn lock_path(&self) -> PathBuf {
            lock_path_for(&self.socket_path())
        }

        pub fn log_path(&self) -> PathBuf {
            self.dir.join("pty-host.log")
        }

        /// Create (0700) or validate the directory; see [`prepare_dir`].
        pub fn prepare(&self) -> Result<()> {
            prepare_dir(&self.dir)
        }
    }

    /// Lock file belonging to a socket: same name with `.lock`.
    pub fn lock_path_for(socket: &Path) -> PathBuf {
        socket.with_extension("lock")
    }

    /// Create `dir` with mode 0700 if missing, then require that it is a real
    /// directory (not a symlink), owned by us and not group/world accessible.
    pub fn prepare_dir(dir: &Path) -> Result<()> {
        if let Some(parent) = dir.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent)?;
            }
        }
        match fs::DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
        let md = fs::symlink_metadata(dir)?;
        if !md.file_type().is_dir() {
            return Err(LauncherError::Insecure(format!(
                "{} is not a directory (symlink or file)",
                dir.display()
            )));
        }
        if md.uid() != current_uid() {
            return Err(LauncherError::Insecure(format!(
                "{} is owned by uid {}, not by us (uid {})",
                dir.display(),
                md.uid(),
                current_uid()
            )));
        }
        if md.mode() & 0o077 != 0 {
            return Err(LauncherError::Insecure(format!(
                "{} is accessible by group/others (mode {:o}); expected 0700",
                dir.display(),
                md.mode() & 0o777
            )));
        }
        Ok(())
    }

    /// Exclusive start lock (`flock`) so two instances never start two hosts.
    /// Released on drop (or when the process dies).
    #[derive(Debug)]
    pub struct StartLock {
        _file: File,
    }

    fn open_lock_file(path: &Path) -> io::Result<File> {
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .mode(0o600)
            .open(path)
    }

    fn flock_nb(file: &File) -> io::Result<bool> {
        use std::os::fd::AsRawFd;
        loop {
            // SAFETY: valid fd owned by `file`.
            let r = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
            if r == 0 {
                return Ok(true);
            }
            let e = io::Error::last_os_error();
            match e.raw_os_error() {
                Some(libc::EWOULDBLOCK) => return Ok(false),
                Some(libc::EINTR) => continue,
                _ => return Err(e),
            }
        }
    }

    impl StartLock {
        /// One non-blocking attempt; `Ok(None)` if someone else holds it.
        pub fn try_acquire(path: &Path) -> Result<Option<StartLock>> {
            let file = open_lock_file(path)?;
            Ok(flock_nb(&file)?.then_some(StartLock { _file: file }))
        }

        /// Retry until `timeout` elapses.
        pub fn acquire(path: &Path, timeout: Duration) -> Result<StartLock> {
            let deadline = Instant::now() + timeout;
            loop {
                if let Some(l) = Self::try_acquire(path)? {
                    return Ok(l);
                }
                if Instant::now() >= deadline {
                    return Err(LauncherError::Timeout(format!(
                        "start lock {} is held by another instance",
                        path.display()
                    )));
                }
                std::thread::sleep(POLL_INTERVAL);
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SocketState {
        /// Nothing at the path.
        Missing,
        /// Something accepted a connection.
        Live,
        /// A socket file nobody listens on (removed by [`probe_socket`]).
        Stale,
    }

    /// Connect-probe `path`. A refused socket file is removed; a live one is
    /// left alone. A non-socket file at the path is an error, never deleted.
    pub fn probe_socket(path: &Path) -> Result<SocketState> {
        let md = match fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(SocketState::Missing),
            Err(e) => return Err(e.into()),
        };
        if !md.file_type().is_socket() {
            return Err(LauncherError::Insecure(format!(
                "{} exists and is not a socket",
                path.display()
            )));
        }
        match UnixStream::connect(path) {
            Ok(_) => Ok(SocketState::Live),
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
                match fs::remove_file(path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.into()),
                }
                Ok(SocketState::Stale)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(SocketState::Missing),
            Err(e) => Err(e.into()),
        }
    }

    /// Uid of the process at the other end of `stream` (`SO_PEERCRED`).
    pub fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
        use std::os::fd::AsRawFd;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            let mut cred = libc::ucred { pid: 0, uid: 0, gid: 0 };
            let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
            // SAFETY: `cred`/`len` are valid for the call.
            let r = unsafe {
                libc::getsockopt(
                    stream.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_PEERCRED,
                    &mut cred as *mut _ as *mut libc::c_void,
                    &mut len,
                )
            };
            if r != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(cred.uid)
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        {
            let (mut uid, mut gid) = (0 as libc::uid_t, 0 as libc::gid_t);
            // SAFETY: out-pointers are valid.
            let r = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
            if r != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(uid)
        }
    }

    /// True only when the peer's uid equals ours (false on any error).
    pub fn verify_peer_uid(stream: &UnixStream) -> bool {
        peer_uid(stream).map(|u| u == current_uid()).unwrap_or(false)
    }

    /// A spawned, detached host. The process is no longer our child in any
    /// way that matters: it leads its own session and a background thread
    /// reaps it if it dies while we are alive.
    #[derive(Debug, Clone)]
    pub struct DetachedHost {
        pub pid: u32,
        /// Set by the reaper thread once the host has exited.
        pub exit: Arc<OnceLock<ExitStatus>>,
    }

    /// Start `exe --socket <socket> --idle-secs <n>` in a new session, cwd `/`,
    /// stdin from /dev/null, stdout/stderr to `log` (append) or /dev/null.
    pub fn spawn_detached_host(
        exe: &Path,
        socket: &Path,
        idle_secs: u64,
        log: Option<&Path>,
    ) -> Result<DetachedHost> {
        let out = |log: Option<&Path>| -> io::Result<Stdio> {
            match log {
                Some(p) => Ok(Stdio::from(
                    OpenOptions::new().create(true).append(true).mode(0o600).open(p)?,
                )),
                None => Ok(Stdio::null()),
            }
        };
        let mut cmd = Command::new(exe);
        cmd.arg("--socket")
            .arg(socket)
            .arg("--idle-secs")
            .arg(idle_secs.to_string())
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(out(log)?)
            .stderr(out(log)?);
        // SAFETY: setsid is async-signal-safe and only touches the child.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| LauncherError::StartFailed(format!("{}: {e}", exe.display())))?;
        let pid = child.id();
        let exit = Arc::new(OnceLock::new());
        let exit2 = exit.clone();
        std::thread::Builder::new()
            .name("pty-host-reaper".into())
            .spawn(move || {
                if let Ok(st) = child.wait() {
                    let _ = exit2.set(st);
                }
            })?;
        Ok(DetachedHost { pid, exit })
    }

    fn describe_exit(st: &ExitStatus) -> String {
        st.to_string()
    }

    /// Make sure a host accepts connections on `opts.socket` and return it.
    ///
    /// Takes the start lock, reuses a live socket, otherwise removes a stale
    /// one, spawns a detached host and waits (up to `startup_timeout`) until
    /// it accepts a connection from our own uid. No protocol handshake.
    pub fn ensure_host(opts: &EnsureOptions) -> Result<HostEndpoint> {
        if opts.socket.as_os_str().len() >= MAX_SOCKET_PATH {
            return Err(LauncherError::Insecure(format!(
                "socket path too long for a unix socket: {}",
                opts.socket.display()
            )));
        }
        let dir = opts
            .socket
            .parent()
            .ok_or_else(|| LauncherError::Insecure("socket path has no parent".into()))?;
        prepare_dir(dir)?;
        let _lock = StartLock::acquire(&lock_path_for(&opts.socket), opts.lock_timeout)?;
        let endpoint = HostEndpoint { socket: opts.socket.clone() };

        if probe_socket(&opts.socket)? == SocketState::Live {
            check_peer(&opts.socket)?;
            return Ok(endpoint);
        }

        let exe = match &opts.host_exe {
            Some(e) => e.clone(),
            None => find_host_binary()?,
        };
        let host = spawn_detached_host(&exe, &opts.socket, opts.idle_secs, opts.log_file.as_deref())?;

        let deadline = Instant::now() + opts.startup_timeout;
        loop {
            match UnixStream::connect(&opts.socket) {
                Ok(s) => {
                    if !verify_peer_uid(&s) {
                        kill_quietly(host.pid);
                        return Err(LauncherError::Insecure(format!(
                            "{} is served by a different user",
                            opts.socket.display()
                        )));
                    }
                    return Ok(endpoint);
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) => {}
                Err(e) => return Err(e.into()),
            }
            if let Some(st) = host.exit.get() {
                return Err(LauncherError::StartFailed(format!(
                    "host exited before listening ({})",
                    describe_exit(st)
                )));
            }
            if Instant::now() >= deadline {
                kill_quietly(host.pid);
                return Err(LauncherError::Timeout(format!(
                    "host (pid {}) did not accept connections on {} within {:?}",
                    host.pid,
                    opts.socket.display(),
                    opts.startup_timeout
                )));
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    fn check_peer(socket: &Path) -> Result<()> {
        let s = UnixStream::connect(socket)?;
        if verify_peer_uid(&s) {
            Ok(())
        } else {
            Err(LauncherError::Insecure(format!(
                "{} is served by a different user",
                socket.display()
            )))
        }
    }

    fn kill_quietly(pid: u32) {
        // SAFETY: plain signal to a pid we just spawned (a session leader we own).
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGKILL);
        }
    }

    /// Restrict a path to 0600 (helper for callers creating sibling files).
    pub fn set_private(path: &Path) -> io::Result<()> {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::net::UnixListener;
        use std::sync::atomic::{AtomicUsize, Ordering};

        fn tmp() -> tempfile::TempDir {
            tempfile::tempdir().unwrap()
        }

        fn write_script(path: &Path, body: &str) {
            fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }

        fn python_ok() -> bool {
            Command::new("python3")
                .args(["-c", "pass"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }

        #[test]
        fn paths_prefer_xdg_then_tmp_fallback() {
            let p = HostPaths::resolve(Some("/run/user/1000".as_ref()), 1000);
            assert_eq!(p.dir(), Path::new("/run/user/1000/command-manager"));
            assert_eq!(p.socket_path(), Path::new("/run/user/1000/command-manager/pty-host.sock"));
            assert_eq!(p.lock_path(), Path::new("/run/user/1000/command-manager/pty-host.lock"));
            assert_eq!(
                p.socket_path_for_protocol(2),
                Path::new("/run/user/1000/command-manager/pty-host-2.sock")
            );
            let q = HostPaths::resolve(None, 42);
            assert_eq!(q.dir(), Path::new("/tmp/command-manager-42"));
            // Relative / empty XDG values are not trusted.
            let r = HostPaths::resolve(Some("relative".as_ref()), 42);
            assert_eq!(r.dir(), Path::new("/tmp/command-manager-42"));
            let r = HostPaths::resolve(Some("".as_ref()), 42);
            assert_eq!(r.dir(), Path::new("/tmp/command-manager-42"));
        }

        #[test]
        fn prepare_dir_creates_0700() {
            let t = tmp();
            let d = t.path().join("a").join("cm");
            prepare_dir(&d).unwrap();
            let md = fs::metadata(&d).unwrap();
            assert_eq!(md.mode() & 0o777, 0o700);
            assert_eq!(md.uid(), current_uid());
            // idempotent
            prepare_dir(&d).unwrap();
        }

        #[test]
        fn prepare_dir_refuses_open_modes() {
            let t = tmp();
            let d = t.path().join("cm");
            fs::create_dir(&d).unwrap();
            for mode in [0o750, 0o705, 0o770, 0o777] {
                fs::set_permissions(&d, fs::Permissions::from_mode(mode)).unwrap();
                assert!(
                    matches!(prepare_dir(&d), Err(LauncherError::Insecure(_))),
                    "mode {mode:o} must be refused"
                );
            }
        }

        #[test]
        fn prepare_dir_refuses_symlink_and_file() {
            let t = tmp();
            let real = t.path().join("real");
            fs::create_dir(&real).unwrap();
            let link = t.path().join("link");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            assert!(matches!(prepare_dir(&link), Err(LauncherError::Insecure(_))));
            let f = t.path().join("file");
            fs::write(&f, b"x").unwrap();
            assert!(prepare_dir(&f).is_err());
        }

        #[test]
        fn prepare_dir_refuses_foreign_owner() {
            // /proc is owned by root, mode 0555: refused either for owner or
            // mode. Only meaningful when we are not root.
            if current_uid() == 0 {
                return;
            }
            assert!(matches!(
                prepare_dir(Path::new("/usr")),
                Err(LauncherError::Insecure(m)) if m.contains("owned by uid")
            ));
        }

        #[test]
        fn probe_missing_stale_live() {
            let t = tmp();
            let sock = t.path().join("s.sock");
            assert_eq!(probe_socket(&sock).unwrap(), SocketState::Missing);

            let l = UnixListener::bind(&sock).unwrap();
            assert_eq!(probe_socket(&sock).unwrap(), SocketState::Live);
            assert!(sock.exists(), "live socket must be kept");
            drop(l); // file stays behind: stale
            assert!(sock.exists());
            assert_eq!(probe_socket(&sock).unwrap(), SocketState::Stale);
            assert!(!sock.exists(), "stale socket must be removed");
        }

        #[test]
        fn probe_never_deletes_regular_files() {
            let t = tmp();
            let f = t.path().join("not-a-socket");
            fs::write(&f, b"data").unwrap();
            assert!(probe_socket(&f).is_err());
            assert!(f.exists());
        }

        #[test]
        fn peer_uid_matches_on_real_pair() {
            let (a, b) = UnixStream::pair().unwrap();
            assert_eq!(peer_uid(&a).unwrap(), current_uid());
            assert!(verify_peer_uid(&a));
            assert!(verify_peer_uid(&b));

            let t = tmp();
            let sock = t.path().join("p.sock");
            let l = UnixListener::bind(&sock).unwrap();
            let c = UnixStream::connect(&sock).unwrap();
            let (s, _) = l.accept().unwrap();
            assert!(verify_peer_uid(&c));
            assert!(verify_peer_uid(&s));
        }

        #[test]
        fn verify_peer_uid_false_on_bad_fd() {
            // A pair whose fd was closed under us cannot be built safely;
            // use a non-socket stream instead: getsockopt fails -> false.
            use std::os::fd::{FromRawFd, IntoRawFd};
            let f = File::open("/dev/null").unwrap();
            // SAFETY: we own the fd; UnixStream only calls getsockopt here.
            let s = unsafe { UnixStream::from_raw_fd(f.into_raw_fd()) };
            assert!(!verify_peer_uid(&s));
        }

        #[test]
        fn start_lock_excludes_threads() {
            let t = tmp();
            let path = t.path().join("l.lock");
            let first = StartLock::try_acquire(&path).unwrap().expect("free lock");
            assert!(StartLock::try_acquire(&path).unwrap().is_none());
            let p2 = path.clone();
            let h = std::thread::spawn(move || StartLock::acquire(&p2, Duration::from_millis(150)));
            assert!(matches!(h.join().unwrap(), Err(LauncherError::Timeout(_))));
            drop(first);
            assert!(StartLock::try_acquire(&path).unwrap().is_some());
        }

        #[test]
        fn start_lock_serialises_critical_sections() {
            let t = tmp();
            let path = Arc::new(t.path().join("c.lock"));
            let inside = Arc::new(AtomicUsize::new(0));
            let max = Arc::new(AtomicUsize::new(0));
            let hs: Vec<_> = (0..6)
                .map(|_| {
                    let (path, inside, max) = (path.clone(), inside.clone(), max.clone());
                    std::thread::spawn(move || {
                        let _l = StartLock::acquire(&path, Duration::from_secs(10)).unwrap();
                        let n = inside.fetch_add(1, Ordering::SeqCst) + 1;
                        max.fetch_max(n, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(20));
                        inside.fetch_sub(1, Ordering::SeqCst);
                    })
                })
                .collect();
            for h in hs {
                h.join().unwrap();
            }
            assert_eq!(max.load(Ordering::SeqCst), 1);
        }

        #[test]
        fn start_lock_excludes_other_process() {
            if !python_ok() {
                eprintln!("python3 unavailable; skipping");
                return;
            }
            use std::io::{BufRead, BufReader};
            let t = tmp();
            let path = t.path().join("x.lock");
            let mut child = Command::new("python3")
                .args([
                    "-c",
                    "import fcntl,sys,time\nf=open(sys.argv[1],'a')\nfcntl.flock(f,fcntl.LOCK_EX)\nprint('locked',flush=True)\ntime.sleep(1.0)",
                ])
                .arg(&path)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut line = String::new();
            BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
            assert_eq!(line.trim(), "locked");
            assert!(StartLock::try_acquire(&path).unwrap().is_none());
            // Becomes available once the other process exits.
            let l = StartLock::acquire(&path, Duration::from_secs(5)).unwrap();
            drop(l);
            child.wait().unwrap();
        }

        #[test]
        fn find_host_binary_layouts() {
            let t = tmp();
            let bin = t.path().join("usr").join("bin");
            fs::create_dir_all(&bin).unwrap();
            let app = bin.join("command-manager");
            fs::write(&app, b"").unwrap();

            let err = find_host_binary_from(&app).unwrap_err();
            let msg = err.to_string();
            assert!(msg.contains(HOST_BIN_NAME) && msg.contains(bin.to_str().unwrap()), "{msg}");

            let host = bin.join(HOST_BIN_NAME);
            fs::write(&host, b"").unwrap();
            assert_eq!(find_host_binary_from(&app).unwrap(), host);

            // cargo layout: test binary in target/debug/deps, host in target/debug.
            let profile = t.path().join("target").join("debug");
            let deps = profile.join("deps");
            fs::create_dir_all(&deps).unwrap();
            let test_exe = deps.join("lib-123abc");
            fs::write(&test_exe, b"").unwrap();
            assert!(find_host_binary_from(&test_exe).is_err());
            let h2 = profile.join(HOST_BIN_NAME);
            fs::write(&h2, b"").unwrap();
            assert_eq!(find_host_binary_from(&test_exe).unwrap(), h2);
        }

        #[test]
        fn decide_policy() {
            assert_eq!(decide(3, 3), HostDecision::Reuse);
            assert_eq!(decide(3, 2), HostDecision::Reuse);
            assert_eq!(decide(3, 1), HostDecision::StartAlongside);
            assert_eq!(decide(3, 0), HostDecision::StartAlongside);
            assert_eq!(decide(3, 4), HostDecision::Incompatible);
            assert_eq!(decide(0, 0), HostDecision::Reuse);
        }

        fn pid_alive(pid: u32) -> bool {
            // SAFETY: signal 0 only probes.
            unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
        }

        #[test]
        fn spawn_detached_host_new_session_and_survives() {
            let t = tmp();
            let out = t.path().join("out.txt");
            let exe = t.path().join("fake-host");
            write_script(
                &exe,
                &format!(
                    "echo \"$$ $(ps -o sid= -p $$ | tr -d ' ') $(pwd) $@\" > {}\nsleep 3",
                    out.display()
                ),
            );
            let sock = t.path().join("h.sock");
            let host = spawn_detached_host(&exe, &sock, 42, None).unwrap();

            let deadline = Instant::now() + Duration::from_secs(5);
            while fs::read_to_string(&out).map(|s| s.is_empty()).unwrap_or(true) {
                assert!(Instant::now() < deadline, "stand-in never ran");
                std::thread::sleep(Duration::from_millis(20));
            }
            let text = fs::read_to_string(&out).unwrap();
            let f: Vec<&str> = text.split_whitespace().collect();
            let sid: i32 = f[1].parse().unwrap();
            // SAFETY: getsid(0) queries our own session.
            let our_sid = unsafe { libc::getsid(0) };
            assert_ne!(sid, our_sid, "host must not share our session");
            assert_eq!(sid as u32, host.pid, "host leads its own session");
            assert_eq!(f[2], "/");
            assert_eq!(f[3], "--socket");
            assert_eq!(f[4], sock.to_str().unwrap());
            assert_eq!(f[5], "--idle-secs");
            assert_eq!(f[6], "42");
            // spawner has returned and the host keeps running
            assert!(pid_alive(host.pid));
            assert!(host.exit.get().is_none());
            kill_quietly(host.pid);
        }

        #[test]
        fn spawn_detached_host_reaps_and_reports_exit() {
            let t = tmp();
            let exe = t.path().join("quick");
            write_script(&exe, "exit 7");
            let host = spawn_detached_host(&exe, &t.path().join("s"), 1, None).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            while host.exit.get().is_none() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(host.exit.get().unwrap().code(), Some(7));
            assert!(!pid_alive(host.pid), "no zombie left behind");
        }

        #[test]
        fn spawn_detached_host_logs_to_file() {
            let t = tmp();
            let exe = t.path().join("noisy");
            write_script(&exe, "echo hello-from-host; echo oops >&2");
            let log = t.path().join("host.log");
            let host = spawn_detached_host(&exe, &t.path().join("s"), 1, Some(&log)).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            while host.exit.get().is_none() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
            let s = fs::read_to_string(&log).unwrap();
            assert!(s.contains("hello-from-host") && s.contains("oops"));
            assert_eq!(fs::metadata(&log).unwrap().mode() & 0o777, 0o600);
        }

        #[test]
        fn spawn_missing_binary_is_start_failed() {
            let t = tmp();
            let e = spawn_detached_host(&t.path().join("nope"), &t.path().join("s"), 1, None)
                .unwrap_err();
            assert!(matches!(e, LauncherError::StartFailed(_)));
        }
    }
}
