//! Where the running program is: `server.json` in the data folder.
//!
//! The token in it opens everything, so only the user may read the file. On
//! Windows the folder for the data of programs is already private.

use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

const FILE: &str = "server.json";
/// The other program may have the folder and not answer yet:
/// bringing a large database up to date takes a while.
const PATIENCE: Duration = Duration::from_secs(15);

/// What the user opens.
pub fn address(host: &str, token: &str) -> String {
    format!("http://{host}/?token={token}")
}

pub fn write(folder: &Path, host: &str, token: &str) -> io::Result<()> {
    let part = folder.join("server.json.part");
    // One that is left over could have other rights.
    match fs::remove_file(&part) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let text = json!({ "address": format!("http://{host}"), "token": token });
    options
        .open(&part)?
        .write_all(format!("{text}\n").as_bytes())?;
    fs::rename(&part, folder.join(FILE))
}

/// The address of the program that has the folder, once it has answered.
pub fn find(folder: &Path) -> Option<String> {
    let end = Instant::now() + PATIENCE;
    loop {
        // The file may still be the one of an earlier start.
        if let Some((host, token)) = read(folder) {
            if answers(host, &token).unwrap_or(false) {
                return Some(address(&host.to_string(), &token));
            }
        }
        if Instant::now() > end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn read(folder: &Path) -> Option<(SocketAddr, String)> {
    let text = fs::read(folder.join(FILE)).ok()?;
    let value: Value = serde_json::from_slice(&text).ok()?;
    let host = value["address"].as_str()?.strip_prefix("http://")?;
    let host: SocketAddr = host.parse().ok()?;
    let token = value["token"].as_str()?;
    let good = host.ip().is_loopback() && token.bytes().all(|b| b.is_ascii_hexdigit());
    good.then(|| (host, token.to_string()))
}

/// Asks the running program for its window. False when it has none: an older
/// version, or one started with `--no-icon`.
pub fn show(address: &str) -> bool {
    let parts = || {
        let (host, token) = address.strip_prefix("http://")?.split_once("/?token=")?;
        Some((host.parse().ok()?, token))
    };
    parts().is_some_and(|(host, token)| {
        ask(host, token, "POST /api/window").is_ok_and(|a| a.starts_with("HTTP/1.1 200 "))
    })
}

/// Is it BookWeave that answers there, with this token?
fn answers(host: SocketAddr, token: &str) -> io::Result<bool> {
    let answer = ask(host, token, "GET /api/status")?;
    Ok(answer.starts_with("HTTP/1.1 200 ") && answer.contains("\"name\":\"BookWeave\""))
}

fn ask(host: SocketAddr, token: &str, call: &str) -> io::Result<String> {
    let wait = Duration::from_secs(2);
    let mut stream = TcpStream::connect_timeout(&host, wait)?;
    stream.set_read_timeout(Some(wait))?;
    stream.set_write_timeout(Some(wait))?;
    write!(
        stream,
        "{call} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )?;
    let mut answer = String::new();
    stream.take(10_000).read_to_string(&mut answer)?;
    Ok(answer)
}
