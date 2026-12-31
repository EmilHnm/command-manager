//! Wire protocol between the app and `cm-pty-host`.
//!
//! This file is the contract both sides are written against. Change it only
//! together with `PROTOCOL_VERSION`.
//!
//! # Framing
//! `u32 LE length` · `u8 kind` · `payload`, where `length` counts `kind` plus
//! `payload`. Kinds:
//! - `0` control: payload is a JSON-encoded [`Control`].
//! - `1` output (host → app): `u16 id_len, id, u64 seq, bytes`.
//! - `2` input (app → host): `u16 id_len, id, bytes`.
//! - `3` snapshot (host → app): `u16 id_len, id, u64 start_seq, bytes`.
//!
//! # Sequence numbers
//! Every terminal has a byte counter that starts at 0 when it is spawned and
//! never resets. `seq` of an output frame is the counter value of its first
//! byte, so the app can resume exactly where it stopped:
//! `Subscribe { from_offset }` replays from the ring buffer (or from the
//! oldest byte still kept, whichever is later) and then streams live. The
//! reply starts with a `Subscribed` control message carrying the offset the
//! replay really starts at, so a gap is visible.
//!
//! # History
//! Shell-integration records (OSC 633) are detected in the host. Each gets a
//! monotonically increasing `id`, is queued until the app acknowledges it
//! with `AckHistory { up_to }`, and is re-sent after a reconnect.

use serde::{Deserialize, Serialize};

/// Bump on any incompatible change of this file.
pub const PROTOCOL_VERSION: u32 = 1;
/// Largest frame either side accepts (kind + payload).
pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
/// Output/input are split into frames of at most this many data bytes.
pub const MAX_DATA_CHUNK: usize = 64 * 1024;

pub const KIND_CONTROL: u8 = 0;
pub const KIND_OUTPUT: u8 = 1;
pub const KIND_INPUT: u8 = 2;
pub const KIND_SNAPSHOT: u8 = 3;

/// Identifiers the app assigns; the host stores them so a new app instance
/// can rebuild its process table from [`HostMsg::Terminals`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalIds {
    pub run_event_id: String,
    pub command_id: String,
    pub session_id: String,
    pub group_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpawnKind {
    /// A saved command (`spawn::spawn`).
    Command {
        is_shell: bool,
        execution_string: String,
        shell_kind: Option<String>,
    },
    /// An argv vector (`spawn::spawn_argv`, system ssh).
    Argv { argv: Vec<String> },
    /// An interactive shell with shell integration (`spawn::spawn_interactive`).
    Interactive {
        integration_root: Option<String>,
        preferred_shell: Option<String>,
        load_powershell_profile: bool,
        cwd: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalInfo {
    pub ids: TerminalIds,
    pub pid: u32,
    pub shell_kind: String,
    pub history_level: u8,
    pub cols: u16,
    pub rows: u16,
    /// Counter value of the next byte the terminal will produce.
    pub next_seq: u64,
    /// Counter value of the oldest byte still in the ring buffer.
    pub oldest_seq: u64,
    /// `None` while running; `Some(code)` once exited (`code` is `None` when
    /// the exit status is unknown, i.e. stopped by a signal).
    pub exited: Option<Option<i32>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub command_line: String,
    pub shell_kind: String,
    pub cwd: Option<String>,
    pub exit_code: Option<i32>,
}

/// App → host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMsg {
    Hello { protocol: u32, app_version: String },
    /// `ticket` is echoed in `Spawned`/`SpawnFailed`.
    Spawn {
        ticket: u64,
        ids: TerminalIds,
        kind: SpawnKind,
        cols: u16,
        rows: u16,
        buffer_bytes: u64,
    },
    Resize { run_event_id: String, cols: u16, rows: u16 },
    Stop { run_event_id: String, force: bool },
    List,
    /// Replay from `from_offset`, then stream live (see module docs).
    Subscribe { run_event_id: String, from_offset: u64 },
    Unsubscribe { run_event_id: String },
    /// Ask for the ring buffer as one snapshot frame (`pty_reattach`).
    Snapshot { run_event_id: String },
    AckHistory { up_to: u64 },
    /// `stop_terminals: true` stops every terminal first; the host then exits.
    /// `false` detaches only: the host and its terminals keep running.
    Shutdown { stop_terminals: bool },
    Ping { n: u64 },
}

/// Host → app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostMsg {
    Welcome {
        protocol: u32,
        host_version: String,
        host_id: String,
        /// Terminals the host already has (empty on a fresh host).
        terminals: Vec<TerminalInfo>,
    },
    Spawned { ticket: u64, info: TerminalInfo },
    SpawnFailed { ticket: u64, error: String },
    Terminals { terminals: Vec<TerminalInfo> },
    /// First reply to `Subscribe`; replay frames follow, then live output.
    Subscribed { run_event_id: String, start_seq: u64 },
    Exited { run_event_id: String, code: Option<i32> },
    History { id: u64, run_event_id: String, record: HistoryRecord },
    Error { message: String },
    Pong { n: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "side", content = "msg")]
pub enum Control {
    Client(ClientMsg),
    Host(HostMsg),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Control(Control),
    Output { run_event_id: String, seq: u64, data: Vec<u8> },
    Input { run_event_id: String, data: Vec<u8> },
    Snapshot { run_event_id: String, start_seq: u64, data: Vec<u8> },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProtocolError {
    FrameTooLarge(usize),
    EmptyFrame,
    UnknownKind(u8),
    Truncated,
    BadControl(String),
    BadUtf8,
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ProtocolError {}

fn put_id(out: &mut Vec<u8>, id: &str) {
    out.extend_from_slice(&(id.len() as u16).to_le_bytes());
    out.extend_from_slice(id.as_bytes());
}

/// Serialize one frame, length prefix included.
pub fn encode(frame: &Frame) -> Vec<u8> {
    let mut body = Vec::new();
    match frame {
        Frame::Control(control) => {
            body.push(KIND_CONTROL);
            body.extend_from_slice(&serde_json::to_vec(control).expect("control serializes"));
        }
        Frame::Output { run_event_id, seq, data } => {
            body.push(KIND_OUTPUT);
            put_id(&mut body, run_event_id);
            body.extend_from_slice(&seq.to_le_bytes());
            body.extend_from_slice(data);
        }
        Frame::Input { run_event_id, data } => {
            body.push(KIND_INPUT);
            put_id(&mut body, run_event_id);
            body.extend_from_slice(data);
        }
        Frame::Snapshot { run_event_id, start_seq, data } => {
            body.push(KIND_SNAPSHOT);
            put_id(&mut body, run_event_id);
            body.extend_from_slice(&start_seq.to_le_bytes());
            body.extend_from_slice(data);
        }
    }
    let mut out = Vec::with_capacity(4 + body.len());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn take_id(bytes: &[u8]) -> Result<(String, &[u8]), ProtocolError> {
    if bytes.len() < 2 {
        return Err(ProtocolError::Truncated);
    }
    let len = u16::from_le_bytes([bytes[0], bytes[1]]) as usize;
    let rest = &bytes[2..];
    if rest.len() < len {
        return Err(ProtocolError::Truncated);
    }
    let id = std::str::from_utf8(&rest[..len]).map_err(|_| ProtocolError::BadUtf8)?;
    Ok((id.to_string(), &rest[len..]))
}

fn take_u64(bytes: &[u8]) -> Result<(u64, &[u8]), ProtocolError> {
    if bytes.len() < 8 {
        return Err(ProtocolError::Truncated);
    }
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes[..8]);
    Ok((u64::from_le_bytes(raw), &bytes[8..]))
}

/// Decode one frame body (without the length prefix).
pub fn decode_body(body: &[u8]) -> Result<Frame, ProtocolError> {
    let (&kind, payload) = body.split_first().ok_or(ProtocolError::EmptyFrame)?;
    match kind {
        KIND_CONTROL => serde_json::from_slice(payload)
            .map(Frame::Control)
            .map_err(|error| ProtocolError::BadControl(error.to_string())),
        KIND_OUTPUT => {
            let (run_event_id, rest) = take_id(payload)?;
            let (seq, data) = take_u64(rest)?;
            Ok(Frame::Output { run_event_id, seq, data: data.to_vec() })
        }
        KIND_INPUT => {
            let (run_event_id, data) = take_id(payload)?;
            Ok(Frame::Input { run_event_id, data: data.to_vec() })
        }
        KIND_SNAPSHOT => {
            let (run_event_id, rest) = take_id(payload)?;
            let (start_seq, data) = take_u64(rest)?;
            Ok(Frame::Snapshot { run_event_id, start_seq, data: data.to_vec() })
        }
        other => Err(ProtocolError::UnknownKind(other)),
    }
}

/// Incremental decoder: feed it whatever the socket returned, in any split.
#[derive(Default)]
pub struct FrameDecoder {
    buffer: Vec<u8>,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append bytes and return every frame that is now complete. After an
    /// error the connection must be closed: the stream is out of sync.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Frame>, ProtocolError> {
        self.buffer.extend_from_slice(bytes);
        let mut frames = Vec::new();
        let mut start = 0;
        loop {
            let rest = &self.buffer[start..];
            if rest.len() < 4 {
                break;
            }
            let len = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
            if len > MAX_FRAME_BYTES {
                return Err(ProtocolError::FrameTooLarge(len));
            }
            if rest.len() < 4 + len {
                break;
            }
            frames.push(decode_body(&rest[4..4 + len])?);
            start += 4 + len;
        }
        self.buffer.drain(..start);
        Ok(frames)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> TerminalIds {
        TerminalIds {
            run_event_id: "run:1".into(),
            command_id: "1".into(),
            session_id: "s".into(),
            group_id: "g".into(),
        }
    }

    fn samples() -> Vec<Frame> {
        vec![
            Frame::Control(Control::Client(ClientMsg::Hello {
                protocol: PROTOCOL_VERSION,
                app_version: "1.2.0".into(),
            })),
            Frame::Control(Control::Client(ClientMsg::Spawn {
                ticket: 7,
                ids: ids(),
                kind: SpawnKind::Argv { argv: vec!["sh".into(), "-c".into(), "echo xin chào".into()] },
                cols: 100,
                rows: 30,
                buffer_bytes: 1 << 20,
            })),
            Frame::Control(Control::Host(HostMsg::Exited { run_event_id: "run:1".into(), code: Some(3) })),
            Frame::Output { run_event_id: "run:1".into(), seq: u64::MAX - 1, data: vec![0, 255, 10, 13] },
            Frame::Input { run_event_id: "run:1".into(), data: b"ls\r".to_vec() },
            Frame::Snapshot { run_event_id: "run:é".into(), start_seq: 42, data: vec![] },
        ]
    }

    #[test]
    fn every_frame_round_trips() {
        for frame in samples() {
            let bytes = encode(&frame);
            let mut decoder = FrameDecoder::new();
            assert_eq!(decoder.push(&bytes).unwrap(), vec![frame]);
        }
    }

    #[test]
    fn frames_survive_being_cut_at_every_byte() {
        let frames = samples();
        let stream: Vec<u8> = frames.iter().flat_map(encode).collect();
        for split in 0..=stream.len() {
            let mut decoder = FrameDecoder::new();
            let mut got = decoder.push(&stream[..split]).unwrap();
            got.extend(decoder.push(&stream[split..]).unwrap());
            assert_eq!(got, frames, "split at {split}");
        }
    }

    #[test]
    fn one_byte_at_a_time() {
        let frames = samples();
        let stream: Vec<u8> = frames.iter().flat_map(encode).collect();
        let mut decoder = FrameDecoder::new();
        let mut got = Vec::new();
        for byte in &stream {
            got.extend(decoder.push(std::slice::from_ref(byte)).unwrap());
        }
        assert_eq!(got, frames);
    }

    #[test]
    fn oversized_and_malformed_frames_are_errors() {
        let mut decoder = FrameDecoder::new();
        let too_big = ((MAX_FRAME_BYTES + 1) as u32).to_le_bytes();
        assert_eq!(decoder.push(&too_big), Err(ProtocolError::FrameTooLarge(MAX_FRAME_BYTES + 1)));

        let mut decoder = FrameDecoder::new();
        assert_eq!(decoder.push(&[1, 0, 0, 0, 9]), Err(ProtocolError::UnknownKind(9)));

        let mut decoder = FrameDecoder::new();
        assert_eq!(decoder.push(&[0, 0, 0, 0]), Err(ProtocolError::EmptyFrame));

        let mut decoder = FrameDecoder::new();
        assert_eq!(decoder.push(&[3, 0, 0, 0, KIND_OUTPUT, 5, 0]), Err(ProtocolError::Truncated));
    }
}
