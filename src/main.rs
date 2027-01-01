// Windows would open a console window beside the icon.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod terminal;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod tray;

use bookweave::book::Lang;
use std::process::ExitCode;

/// Starts BookWeave without the icon and the window.
const NO_ICON: &str = "--no-icon";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        [] => tray::run(),
        #[cfg(target_os = "windows")]
        [tray::AT_LOGIN] => tray::run(),
        #[cfg(target_os = "windows")]
        [bookweave::update::AFTER_UPDATE] => tray::run_after_update(),
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        [] => terminal::run(),
        [NO_ICON] => terminal::run(),
        ["--version" | "-V"] => terminal::version(),
        _ => terminal::help(),
    }
}

fn say(lang: Lang, ru: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Ru => ru,
        Lang::En => en,
    }
}
