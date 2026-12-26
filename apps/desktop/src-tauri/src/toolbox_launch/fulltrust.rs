// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! Talking to the FullTrust helper over its named pipe. The helper starts the
//! game suspended and loads the libraries into it, so this app needs no code
//! of its own inside the game.
//!
//! Protocol: a 16-byte header `[version, packet type, command, content type,
//! content length (i32 LE), checksum (u64 LE)]`, `checksum` being XXH64 of
//! the content with seed 0; the content is UTF-8 JSON with PascalCase names.

use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::win;

pub const PIPE_NAME: &str = r"\\.\pipe\Snap.Hutao.Remastered.PrivateFullTrustNamedPipe";
const PROTOCOL_VERSION: u8 = 1;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

const TYPE_REQUEST: u8 = 1;
const TYPE_RESPONSE: u8 = 2;
const TYPE_SESSION_TERMINATION: u8 = 3;

const CMD_CREATE: u8 = 1;
const CMD_START_PROCESS: u8 = 2;
const CMD_LOAD_LIBRARY: u8 = 3;
const CMD_RESUME_MAIN_THREAD: u8 = 4;

const CONTENT_JSON: u8 = 1;
/// The largest reply the helper is expected to send.
const MAX_CONTENT: i32 = 1024 * 1024;

/// Why talking to the helper failed, as the page gets it.
#[derive(Debug)]
pub enum FulltrustError {
    /// The helper does the work of an administrator; this app is not one.
    NotElevated,
    /// The helper did not answer in time: not running, or not elevated.
    NotRunning(String),
    /// The helper refused a step, and said why (in its own words).
    Refused(String),
    /// The pipe broke or carried something unexpected.
    Protocol(String),
    /// The helper could not be started.
    Start(String),
}

fn protocol(message: impl Into<String>) -> FulltrustError {
    FulltrustError::Protocol(message.into())
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct CreateRequest<'a> {
    application_name: &'a str,
    command_line: &'a str,
    /// CREATE_SUSPENDED: the libraries go in before the game runs.
    creation_flags: u32,
    current_directory: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct LoadLibraryRequest<'a> {
    library_name: &'a str,
    library_path: &'a str,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct Reply {
    succeeded: bool,
    error_message: Option<String>,
    process_id: u32,
}

impl Reply {
    fn checked(self, step: &str) -> Result<Self, FulltrustError> {
        if self.succeeded {
            return Ok(self);
        }
        Err(FulltrustError::Refused(format!(
            "{step}: {}",
            self.error_message.unwrap_or_default()
        )))
    }
}

struct Header {
    packet_type: u8,
    command: u8,
    content_length: i32,
    checksum: u64,
}

/// A connection to the helper, for one game start.
pub struct FullTrustClient {
    pipe: std::fs::File,
}

impl FullTrustClient {
    /// Starts the helper, which needs this app to be elevated (it inherits
    /// the token), and connects to its pipe.
    pub fn start_and_connect(helper: &Path, working_dir: &Path) -> Result<Self, FulltrustError> {
        if !win::grant::elevated() {
            return Err(FulltrustError::NotElevated);
        }
        // The child inherits this app's token, which is the elevated one:
        // the app is the only thing that gets an administrator's rights.
        std::process::Command::new(helper)
            .current_dir(working_dir)
            .spawn()
            .map_err(|err| FulltrustError::Start(err.to_string()))?;
        Self::connect()
    }

    fn connect() -> Result<Self, FulltrustError> {
        let deadline = Instant::now() + CONNECT_TIMEOUT;
        loop {
            match OpenOptions::new().read(true).write(true).open(PIPE_NAME) {
                Ok(pipe) => return Ok(Self { pipe }),
                Err(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(err) => {
                    return Err(FulltrustError::NotRunning(err.to_string()));
                }
            }
        }
    }

    /// Creates the game's process, suspended, with `args` on its command line.
    pub fn create(&mut self, exe: &str, args: &str, dir: &str) -> Result<(), FulltrustError> {
        self.send_json(
            CMD_CREATE,
            &CreateRequest {
                application_name: exe,
                command_line: args,
                creation_flags: 4,
                current_directory: dir,
            },
        )?;
        self.expect(CMD_CREATE)?;
        Ok(())
    }

    /// Lets the process run; its ID.
    pub fn start_process(&mut self) -> Result<u32, FulltrustError> {
        self.send_packet(TYPE_REQUEST, CMD_START_PROCESS, 0, &[])?;
        let header = self.expect(CMD_START_PROCESS)?;
        let reply: Reply = self.read_json(&header)?;
        let pid = reply.checked("starting the game")?.process_id;
        if pid == 0 {
            return Err(protocol("the helper started no process"));
        }
        Ok(pid)
    }

    /// Loads the DLL at `path` into the game.
    pub fn load_library(&mut self, name: &str, path: &str) -> Result<(), FulltrustError> {
        self.send_json(
            CMD_LOAD_LIBRARY,
            &LoadLibraryRequest {
                library_name: name,
                library_path: path,
            },
        )?;
        let header = self.expect(CMD_LOAD_LIBRARY)?;
        self.read_json::<Reply>(&header)?
            .checked("loading a library")
            .map(drop)
    }

    /// Resumes the game's main thread and ends the session.
    pub fn resume_main_thread(&mut self) -> Result<(), FulltrustError> {
        self.send_packet(TYPE_REQUEST, CMD_RESUME_MAIN_THREAD, 0, &[])?;
        let header = self.expect(CMD_RESUME_MAIN_THREAD)?;
        self.read_json::<Reply>(&header)?
            .checked("resuming the game")
            .map(drop)?;
        self.send_packet(TYPE_SESSION_TERMINATION, 0, 0, &[])
    }

    fn send_json<T: Serialize>(&mut self, command: u8, payload: &T) -> Result<(), FulltrustError> {
        let bytes = serde_json::to_vec(payload).map_err(|err| protocol(err.to_string()))?;
        self.send_packet(TYPE_REQUEST, command, CONTENT_JSON, &bytes)
    }

    fn send_packet(
        &mut self,
        packet_type: u8,
        command: u8,
        content_type: u8,
        content: &[u8],
    ) -> Result<(), FulltrustError> {
        let length = i32::try_from(content.len()).map_err(|_| protocol("request too large"))?;
        let mut header = [0u8; 16];
        header[0] = PROTOCOL_VERSION;
        header[1] = packet_type;
        header[2] = command;
        header[3] = content_type;
        header[4..8].copy_from_slice(&length.to_le_bytes());
        header[8..16].copy_from_slice(&xxh64(content).to_le_bytes());
        self.pipe
            .write_all(&header)
            .and_then(|()| self.pipe.write_all(content))
            .and_then(|()| self.pipe.flush())
            .map_err(|err| FulltrustError::Protocol(format!("writing to the helper: {err}")))
    }

    /// Reads the reply to `command`, and its header.
    fn expect(&mut self, command: u8) -> Result<Header, FulltrustError> {
        let mut buffer = [0u8; 16];
        self.pipe
            .read_exact(&mut buffer)
            .map_err(|err| FulltrustError::Protocol(format!("reading the helper: {err}")))?;
        let header = Header {
            packet_type: buffer[1],
            command: buffer[2],
            content_length: i32::from_le_bytes(
                buffer[4..8]
                    .try_into()
                    .map_err(|_| protocol("header size"))?,
            ),
            checksum: u64::from_le_bytes(
                buffer[8..16]
                    .try_into()
                    .map_err(|_| protocol("header size"))?,
            ),
        };
        if buffer[0] != PROTOCOL_VERSION || header.packet_type != TYPE_RESPONSE {
            return Err(protocol("a packet of another version or type"));
        }
        if header.command != command {
            return Err(protocol("a reply to another request"));
        }
        if !(0..=MAX_CONTENT).contains(&header.content_length) {
            return Err(protocol("a reply of an impossible size"));
        }
        Ok(header)
    }

    fn read_json<T: DeserializeOwned>(&mut self, header: &Header) -> Result<T, FulltrustError> {
        if header.content_length == 0 {
            return serde_json::from_slice(b"{}").map_err(|err| protocol(err.to_string()));
        }
        let mut content = vec![0u8; header.content_length as usize];
        self.pipe
            .read_exact(&mut content)
            .map_err(|err| FulltrustError::Protocol(format!("reading the helper: {err}")))?;
        if xxh64(&content) != header.checksum {
            return Err(protocol("a reply whose checksum does not match"));
        }
        serde_json::from_slice(&content).map_err(|err| protocol(format!("reply: {err}")))
    }
}

/// XXH64 with seed 0, as Yann Collet's xxHash defines it, written out here
/// so the helper's protocol needs no dependency. Messages of 32 bytes and
/// more go through four accumulators; the rest are mixed into a seed.
fn xxh64(input: &[u8]) -> u64 {
    const P1: u64 = 0x9E37_79B1_85EB_CA87;
    const P2: u64 = 0xC2B2_AE3D_27D4_EB4F;
    const P3: u64 = 0x1656_67B1_9E37_79F9;
    const P4: u64 = 0x85EB_CA77_C2B2_AE63;
    const P5: u64 = 0x27D4_EB2F_1656_67C5;

    fn round(acc: u64, lane: u64) -> u64 {
        acc.wrapping_add(lane.wrapping_mul(P2))
            .rotate_left(31)
            .wrapping_mul(P1)
    }

    fn read(input: &[u8], at: usize) -> u64 {
        u64::from_le_bytes(input[at..at + 8].try_into().expect("a full 8-byte lane"))
    }

    let mut rest = input;
    let mut acc = if input.len() >= 32 {
        let mut v1 = P1.wrapping_add(P2);
        let mut v2 = P2;
        let mut v3 = 0u64;
        let mut v4 = 0u64.wrapping_sub(P1);
        while rest.len() >= 32 {
            v1 = round(v1, read(rest, 0));
            v2 = round(v2, read(rest, 8));
            v3 = round(v3, read(rest, 16));
            v4 = round(v4, read(rest, 24));
            rest = &rest[32..];
        }
        let mut merged = v1
            .rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
        for v in [v1, v2, v3, v4] {
            merged ^= round(0, v);
            merged = merged.wrapping_mul(P1).wrapping_add(P4);
        }
        merged
    } else {
        P5
    };
    acc = acc.wrapping_add(input.len() as u64);
    while rest.len() >= 8 {
        acc ^= round(0, read(rest, 0));
        acc = acc.rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
        rest = &rest[8..];
    }
    if rest.len() >= 4 {
        acc ^= u64::from(u32::from_le_bytes(
            rest[..4].try_into().expect("four bytes"),
        ))
        .wrapping_mul(P1);
        acc = acc.rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
        rest = &rest[4..];
    }
    for &byte in rest {
        acc ^= u64::from(byte).wrapping_mul(P5);
        acc = acc.rotate_left(11).wrapping_mul(P1);
    }
    acc ^= acc >> 33;
    acc = acc.wrapping_mul(P2);
    acc ^= acc >> 29;
    acc = acc.wrapping_mul(P3);
    acc ^= acc >> 32;
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xxh64_matches_the_reference_digests() {
        // The digests the xxHash reference lists for seed 0.
        assert_eq!(xxh64(b""), 0xEF46_DB37_51D8_E999);
        assert_eq!(xxh64(b"a"), 0xD24E_C4F1_A98C_6E5B);
        assert_eq!(xxh64(b"abc"), 0x44BC_2CF5_AD77_0999);
        assert_eq!(
            xxh64(b"Nobody inspects the spammish repetition"),
            0xFBCE_A83C_8A37_8BF1
        );
        // Every length class: below 4, 4 to 8, 9 to 16, 17 to 32, past 32.
        let counts = (0..70).filter(|&n| xxh64(&vec![b'x'; n]) != 0).count();
        assert_eq!(counts, 70);
    }

    #[test]
    fn the_wire_shape_is_pascal_case_without_optional_fields() {
        let create = CreateRequest {
            application_name: r"C:\Game\YuanShen.exe",
            command_line: "-screen-fullscreen 1",
            creation_flags: 4,
            current_directory: r"C:\Game",
        };
        let value = serde_json::to_value(&create).unwrap();
        assert_eq!(value["ApplicationName"], r"C:\Game\YuanShen.exe");
        assert_eq!(value["CreationFlags"], 4);
        assert!(value.get("application_name").is_none());
        let load = LoadLibraryRequest {
            library_name: "Island",
            library_path: r"C:\x.dll",
        };
        let value = serde_json::to_value(&load).unwrap();
        assert_eq!(value["LibraryName"], "Island");
        assert_eq!(value.as_object().unwrap().len(), 2);

        let refused: Reply =
            serde_json::from_str(r#"{"Succeeded":false,"ErrorMessage":"no"}"#).unwrap();
        assert!(refused.checked("x").is_err());
        let started: Reply = serde_json::from_str(r#"{"Succeeded":true,"ProcessId":42}"#).unwrap();
        assert_eq!(started.checked("x").unwrap().process_id, 42);
    }
}
