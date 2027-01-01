//! BookWeave without the icon: for the terminal, for tests, and on Linux.

use crate::say;
use bookweave::book::Lang;
use bookweave::{server, store};
use std::process::ExitCode;

/// Answers until it is stopped, and prints the address for the browser.
pub fn run() -> ExitCode {
    attach();
    let lang = lang();
    match serve(lang) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", e.message(lang));
            ExitCode::FAILURE
        }
    }
}

pub fn version() -> ExitCode {
    attach();
    println!("BookWeave {}", env!("CARGO_PKG_VERSION"));
    ExitCode::SUCCESS
}

pub fn help() -> ExitCode {
    attach();
    let text = say(
        lang(),
        "BookWeave запускают без параметров. С параметром --no-icon он работает в терминале, без значка и без окна; --version показывает версию. Папку данных задаёт переменная BOOKWEAVE_DATA.",
        "BookWeave is started without arguments. With --no-icon it runs in the terminal, without the icon and the window; --version shows the version. The variable BOOKWEAVE_DATA names the data folder.",
    );
    eprintln!("{text}");
    ExitCode::from(2)
}

fn serve(lang: Lang) -> Result<(), server::Error> {
    let folder = store::default_folder().map_err(server::Error::Store)?;
    match server::start(&folder, server::PORT)? {
        server::Start::Running(address) => {
            let text = say(
                lang,
                "BookWeave уже запущен. Откройте в браузере:",
                "BookWeave is already running. Open in the browser:",
            );
            println!("{text}\n{address}");
        }
        server::Start::Ready(server) => {
            let text = say(
                lang,
                "BookWeave запущен. Откройте в браузере:",
                "BookWeave is running. Open in the browser:",
            );
            println!("{text}\n{}", server.address());
            server.with_pictures().run()?;
        }
    }
    Ok(())
}

/// The language of the terminal. Without its variables that of the system,
/// where we can ask for it.
fn lang() -> Lang {
    let set = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty());
    match set {
        Some(value) if value.starts_with("ru") => Lang::Ru,
        Some(_) => Lang::En,
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        None => crate::tray::system_lang(),
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        None => Lang::En,
    }
}

/// A Windows program without a console window has to ask for the terminal it
/// was started from. Output that goes to a file or another program stays there.
fn attach() {
    #[cfg(windows)]
    // SAFETY: takes no pointers. It fails when there is no terminal.
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
