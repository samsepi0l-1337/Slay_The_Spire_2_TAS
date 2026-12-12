//! Named pipe (Windows, `pipe:sts2-tas`) or TCP (`tcp:host:port`) line transport to the bridge.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::json;

use crate::snapshot::{Action, FrameReader, Snapshot};

pub type Reader = Box<dyn BufRead + Send>;
pub type Writer = Box<dyn Write + Send>;

pub fn connect(spec: &str, timeout: Duration) -> Result<(Reader, Writer)> {
    if let Some(address) = spec.strip_prefix("tcp:") {
        let addr = std::net::ToSocketAddrs::to_socket_addrs(address)?
            .next()
            .context("no tcp address")?;
        let stream = TcpStream::connect_timeout(&addr, timeout)?;
        return Ok((
            Box::new(BufReader::new(stream.try_clone()?)),
            Box::new(stream),
        ));
    }
    if let Some(name) = spec.strip_prefix("pipe:") {
        return connect_pipe(name, timeout);
    }
    bail!("unsupported transport {spec}; use pipe:NAME or tcp:HOST:PORT")
}

#[cfg(windows)]
fn connect_pipe(name: &str, timeout: Duration) -> Result<(Reader, Writer)> {
    let path = format!(r"\\.\pipe\{name}");
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
        {
            Ok(file) => return Ok((Box::new(BufReader::new(file.try_clone()?)), Box::new(file))),
            Err(error) if std::time::Instant::now() >= deadline => return Err(error.into()),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

#[cfg(not(windows))]
fn connect_pipe(_name: &str, _timeout: Duration) -> Result<(Reader, Writer)> {
    bail!("named pipes require Windows")
}

/// Valid snapshots in order; corrupt, duplicate and out-of-order frames are skipped.
pub fn frames(reader: Reader) -> impl Iterator<Item = Snapshot> {
    let mut frames = FrameReader::default();
    reader
        .lines()
        .map_while(Result::ok)
        .filter(|line| !line.trim().is_empty())
        .filter_map(move |line| match frames.accept(&line) {
            Ok(snapshot) => Some(snapshot),
            Err(error) => {
                eprintln!("skip frame: {error}");
                None
            }
        })
}

pub fn action_line(action: &Action) -> String {
    json!({ "action": action, "source": "sts2-tas" }).to_string()
}

pub fn control_line(character: &str) -> String {
    json!({ "character": character }).to_string()
}
