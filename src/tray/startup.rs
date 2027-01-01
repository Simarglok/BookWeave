//! "Start with the computer" in the menu of the icon.
//!
//! The system alone keeps this setting: the program has no copy of it that
//! could differ, and asks each time the menu opens. `system` is what differs
//! between macOS and Windows.

#[cfg_attr(target_os = "macos", path = "startup_macos.rs")]
#[cfg_attr(target_os = "windows", path = "startup_windows.rs")]
mod system;

use crate::say;
use bookweave::book::Lang;
use tray_icon::menu::CheckMenuItem;

#[cfg(target_os = "windows")]
pub use system::ARGUMENT;
pub use system::{by_system, open_settings, put_right, watch};

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Off,
    On,
    /// Switched off in the settings of the system. Only the user may allow it
    /// again, and only there.
    Denied,
    /// This system or this copy of the program cannot do it.
    Impossible,
}

enum Problem {
    /// The program runs from a passing place: macOS puts a downloaded
    /// application there until the user has moved it, and the File Explorer
    /// what is opened inside a ZIP file.
    NotMoved,
    /// Windows takes no longer command.
    #[cfg(target_os = "windows")]
    LongPath,
    /// In the words of the system.
    Other(String),
}

/// What the user has to be told after a press.
pub enum Answer {
    Failed(String),
    /// The same, and then the settings of the system are of use.
    Allow(&'static str),
}

/// The entry of the menu, with the tick the system has.
pub fn entry(lang: Lang) -> CheckMenuItem {
    let state = system::state();
    let text = match system::NEEDS {
        Some(needs) if state == State::Impossible => format!("{} ({needs})", name(lang)),
        _ => name(lang).into(),
    };
    CheckMenuItem::new(text, state != State::Impossible, state == State::On, None)
}

pub fn refresh(entry: &CheckMenuItem) {
    entry.set_checked(system::state() == State::On);
}

/// The user has pressed the entry. The menu has changed the tick already, so
/// it is set again to what the system has.
pub fn pressed(lang: Lang, entry: &CheckMenuItem) -> Option<Answer> {
    let answer = switch(system::state(), system::turn, system::state);
    refresh(entry);
    let problem = match answer {
        Ok(State::Denied) => return Some(Answer::Allow(denied(lang))),
        Ok(_) => return None,
        Err(problem) => problem,
    };
    Some(Answer::Failed(match problem {
        Problem::NotMoved if cfg!(windows) => say(
            lang,
            "Сначала извлеките папку BookWeave из ZIP-файла туда, где она останется, и откройте BookWeave оттуда. Потом включите запуск вместе с компьютером.",
            "First extract the folder BookWeave from the ZIP file to a place where it can stay, and open BookWeave there. Then turn on starting with the computer.",
        )
        .into(),
        Problem::NotMoved => say(
            lang,
            "Сначала перенесите BookWeave в папку «Программы» и откройте его оттуда. Потом включите запуск вместе с компьютером.",
            "First move BookWeave to the Applications folder and open it there. Then turn on starting with the computer.",
        )
        .into(),
        #[cfg(target_os = "windows")]
        Problem::LongPath => say(
            lang,
            "Путь к папке BookWeave слишком длинный, Windows не сможет запускать его вместе с компьютером. Перенесите папку туда, где путь короче.",
            "The path of the folder BookWeave is too long for Windows to start it with the computer. Move the folder to a place with a shorter path.",
        )
        .into(),
        Problem::Other(detail) => format!(
            "{}: {detail}",
            say(
                lang,
                "Не удалось изменить запуск вместе с компьютером",
                "Starting with the computer could not be changed",
            )
        ),
    }))
}

/// Gives the state afterwards. A choice made in the settings of the system
/// stays as it is.
fn switch(
    before: State,
    turn: impl FnOnce(bool) -> Result<(), Problem>,
    after: impl FnOnce() -> State,
) -> Result<State, Problem> {
    if matches!(before, State::Denied | State::Impossible) {
        return Ok(before);
    }
    let on = before == State::Off;
    turn(on)?;
    match after() {
        State::Denied if on => Ok(State::Denied),
        state if (state == State::On) == on => Ok(state),
        state => Err(Problem::Other(format!("{state:?}"))),
    }
}

pub fn name(lang: Lang) -> &'static str {
    say(
        lang,
        "Запускать вместе с компьютером",
        "Start with the computer",
    )
}

fn denied(lang: Lang) -> &'static str {
    if cfg!(windows) {
        say(
            lang,
            "Запуск BookWeave вместе с компьютером выключен в параметрах Windows, и включить его можно только там: «Приложения» > «Автозагрузка». Этот раздел откроется после закрытия сообщения.",
            "Starting BookWeave with the computer is switched off in the settings of Windows and can be allowed only there: Apps > Startup. They open when you close this message.",
        )
    } else {
        say(
            lang,
            "Запуск BookWeave вместе с компьютером выключен в настройках macOS, и включить его можно только там: «Основные» > «Объекты входа». Этот раздел откроется после закрытия сообщения.",
            "Starting BookWeave with the computer is switched off in the settings of macOS and can be allowed only there: General > Login Items. They open when you close this message.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without touching the system.
    fn try_switch(before: State, after: State) -> (Option<bool>, Result<State, ()>) {
        let mut turned = None;
        let turn = |on| {
            turned = Some(on);
            Ok(())
        };
        let result = switch(before, turn, || after).map_err(drop);
        (turned, result)
    }

    #[test]
    fn a_press_turns_it_on_and_off() {
        use State::*;
        assert_eq!(try_switch(Off, On), (Some(true), Ok(On)));
        assert_eq!(try_switch(On, Off), (Some(false), Ok(Off)));
    }

    #[test]
    fn a_choice_in_the_settings_is_not_overruled() {
        use State::*;
        assert_eq!(try_switch(Denied, On), (None, Ok(Denied)));
        assert_eq!(try_switch(Impossible, On), (None, Ok(Impossible)));
        // Switched off there earlier, which shows only now.
        assert_eq!(try_switch(Off, Denied), (Some(true), Ok(Denied)));
    }

    #[test]
    fn a_change_without_effect_is_a_failure() {
        use State::*;
        assert_eq!(try_switch(Off, Off), (Some(true), Err(())));
        assert_eq!(try_switch(On, On), (Some(false), Err(())));
        let failed = switch(Off, |_| Err(Problem::Other("no".into())), || On);
        assert!(matches!(failed, Err(Problem::Other(text)) if text == "no"));
    }
}
