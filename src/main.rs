use bookweave::book::Lang;
use bookweave::{server, store};
use std::process::ExitCode;

fn main() -> ExitCode {
    let lang = lang();
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {}
        ["--version" | "-V"] => {
            println!("BookWeave {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{}", say(lang, "BookWeave запускают без параметров; --version показывает версию. Папку данных задаёт переменная BOOKWEAVE_DATA.", "BookWeave is started without arguments; --version shows the version. The variable BOOKWEAVE_DATA names the data folder."));
            return ExitCode::from(2);
        }
    }
    match serve(lang) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", e.message(lang));
            ExitCode::FAILURE
        }
    }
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
            server.run()?;
        }
    }
    Ok(())
}

fn say(lang: Lang, ru: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Ru => ru,
        Lang::En => en,
    }
}

/// The language of the terminal. Windows has no such variables: English.
fn lang() -> Lang {
    let set = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty());
    match set {
        Some(value) if value.starts_with("ru") => Lang::Ru,
        _ => Lang::En,
    }
}
