//! The program itself, started as the user starts it. In a file of its own: a
//! process holds the open files of the one that started it for a moment, and
//! with them the locks of data folders. So a test that starts a process never
//! runs in one program with tests that open a folder again.

#[expect(dead_code, reason = "only server.rs looks at the headers of answers")]
mod common;

use common::{parts, Client, Folder};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

/// The program itself, stopped at the end.
struct Program(Child);
impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn program(folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bookweave"));
    command
        // Without it the icon appears and the browser opens.
        .arg("--no-icon")
        .env("BOOKWEAVE_DATA", folder)
        .env("LC_ALL", "ru_RU.UTF-8");
    command
}

/// Starts the program and reads the two lines it prints.
fn running(folder: &Path) -> (Program, Vec<String>) {
    let mut child = program(folder).stdout(Stdio::piped()).spawn().unwrap();
    let out = child.stdout.take().unwrap();
    let program = Program(child);
    let lines = BufReader::new(out).lines().take(2);
    (program, lines.map(Result::unwrap).collect())
}

#[test]
fn a_second_start_finds_the_first() {
    let folder = Folder::new();
    // Left by an earlier start: nobody answers there.
    fs::create_dir_all(&folder.0).unwrap();
    let file = folder.0.join("server.json");
    fs::write(&file, r#"{"address":"http://127.0.0.1:1","token":"00"}"#).unwrap();

    let (first, lines) = running(&folder.0);
    assert_eq!(lines[0], "BookWeave запущен. Откройте в браузере:");

    let second = program(&folder.0).output().unwrap();
    assert!(second.status.success());
    let said = String::from_utf8(second.stdout).unwrap();
    assert_eq!(
        said,
        format!(
            "BookWeave уже запущен. Откройте в браузере:\n{}\n",
            lines[1]
        )
    );

    let (host, token) = parts(&lines[1]);
    let client = Client { host, token };
    assert_eq!(
        client.send("GET /api/status", "").json()["name"],
        "BookWeave"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    // A killed program leaves the folder free.
    drop(first);
    let (_third, lines) = running(&folder.0);
    assert_eq!(lines[0], "BookWeave запущен. Откройте в браузере:");
}

#[test]
fn an_unknown_argument_starts_nothing() {
    let folder = Folder::new();
    let output = program(&folder.0).arg("--icon").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr)
        .unwrap()
        .contains("--no-icon"));
    assert!(!folder.0.exists());
}
