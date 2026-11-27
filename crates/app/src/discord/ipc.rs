//! Discord's local IPC: the desktop client listens on a named pipe
//! (Windows) or a Unix socket (`discord-ipc-0` … `discord-ipc-9`). Each
//! message is a frame: opcode and length as little-endian `u32`s, then that
//! many bytes of JSON.

use serde_json::Value;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};

/// A frame bigger than this is not from Discord; reading it would only
/// waste memory.
const MAX_FRAME: u32 = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op {
    Handshake = 0,
    Frame = 1,
    Close = 2,
    Ping = 3,
    Pong = 4,
}

impl Op {
    fn from_u32(op: u32) -> Option<Self> {
        Some(match op {
            0 => Self::Handshake,
            1 => Self::Frame,
            2 => Self::Close,
            3 => Self::Ping,
            4 => Self::Pong,
            _ => return None,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error("Discord is not running")]
    NotRunning,
    #[error("connection: {0}")]
    Io(#[from] std::io::Error),
    #[error("Discord sent something unreadable: {0}")]
    Protocol(String),
}

pub(super) trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

/// One frame, ready to write.
pub(super) fn encode(op: Op, payload: &Value) -> Vec<u8> {
    let body = payload.to_string().into_bytes();
    let len = u32::try_from(body.len()).unwrap_or(u32::MAX);
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&(op as u32).to_le_bytes());
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(&body);
    frame
}

pub(super) async fn write(
    stream: &mut (impl AsyncWrite + Unpin),
    op: Op,
    payload: &Value,
) -> Result<(), Error> {
    stream.write_all(&encode(op, payload)).await?;
    stream.flush().await?;
    Ok(())
}

pub(super) async fn read(stream: &mut (impl AsyncRead + Unpin)) -> Result<(Op, Value), Error> {
    let mut header = [0u8; 8];
    stream.read_exact(&mut header).await?;
    let (op, len) = header.split_at(4);
    let op = u32::from_le_bytes(op.try_into().unwrap_or_default());
    let len = u32::from_le_bytes(len.try_into().unwrap_or_default());
    let op = Op::from_u32(op).ok_or_else(|| Error::Protocol(format!("opcode {op}")))?;
    if len > MAX_FRAME {
        return Err(Error::Protocol(format!("a {len}-byte frame")));
    }
    let mut body = vec![0u8; len as usize];
    stream.read_exact(&mut body).await?;
    let value = serde_json::from_slice(&body).map_err(|e| Error::Protocol(e.to_string()))?;
    Ok((op, value))
}

/// Opens the first of Discord's ten sockets that answers.
///
/// `JELLYRS_DISCORD_PIPE=N` uses socket `N` only — e.g. `1` for a second
/// Discord (Canary or PTB, signed in to another account) on the same PC.
pub(super) async fn connect() -> Result<Box<dyn Stream>, Error> {
    let only = std::env::var("JELLYRS_DISCORD_PIPE")
        .ok()
        .and_then(|n| n.trim().parse::<u8>().ok());
    for n in 0..10 {
        if only.is_some_and(|only| only != n) {
            continue;
        }
        if let Some(stream) = open(n).await {
            return Ok(stream);
        }
    }
    Err(Error::NotRunning)
}

#[cfg(windows)]
#[allow(
    clippy::unused_async,
    reason = "the same signature as the Unix one, which waits"
)]
async fn open(n: u8) -> Option<Box<dyn Stream>> {
    let path = format!(r"\\.\pipe\discord-ipc-{n}");
    tokio::net::windows::named_pipe::ClientOptions::new()
        .open(path)
        .ok()
        .map(|pipe| Box::new(pipe) as Box<dyn Stream>)
}

#[cfg(unix)]
async fn open(n: u8) -> Option<Box<dyn Stream>> {
    let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(std::env::var_os)
        .map_or_else(|| std::path::PathBuf::from("/tmp"), Into::into);
    // Discord installed as a Flatpak or a Snap puts its socket one level down.
    for dir in ["", "app/com.discordapp.Discord", "snap.discord"] {
        let path = base.join(dir).join(format!("discord-ipc-{n}"));
        if let Ok(socket) = tokio::net::UnixStream::connect(path).await {
            return Some(Box::new(socket));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn a_frame_reads_back_as_it_was_written() {
        let (mut ours, mut theirs) = tokio::io::duplex(1024);
        let payload = json!({ "v": 1, "client_id": "123" });
        write(&mut ours, Op::Handshake, &payload).await.unwrap();
        assert_eq!(read(&mut theirs).await.unwrap(), (Op::Handshake, payload));
    }

    #[test]
    fn the_header_is_opcode_then_length_little_endian() {
        let frame = encode(Op::Frame, &json!({}));
        assert_eq!(frame, [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
    }
}
