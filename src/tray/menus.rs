//! The menus of macOS at the top of the screen, while the window is open.
//! Without them even ⌘C and ⌘V would do nothing in the page.

use super::Event;
use crate::say;
use bookweave::book::Lang;
use tray_icon::menu::accelerator::{Accelerator, Code, Modifiers};
use tray_icon::menu::{IsMenuItem, Menu, MenuId, MenuItem, PredefinedMenuItem as Usual, Submenu};

/// An entry, and what a press on it means.
pub type Entry = (MenuId, Event);

/// They work as long as the first part lives. The second says what the entries
/// of BookWeave itself do; the others belong to the system.
pub fn show(lang: Lang) -> Result<(Menu, Vec<Entry>), Box<dyn std::error::Error>> {
    let word = |ru, en| say(lang, ru, en);
    let mut ours = vec![];
    let mut entry = |text, key, event| {
        let key = Accelerator::new(Modifiers::META, key);
        let item = MenuItem::new(text, true, Some(key));
        ours.push((item.id().clone(), event));
        item
    };
    let quit = entry(
        word("Завершить BookWeave", "Quit BookWeave"),
        Code::KeyQ,
        Event::Quit,
    );
    let larger = entry(word("Крупнее", "Zoom In"), Code::Equal, Event::Zoom(1));
    let smaller = entry(word("Мельче", "Zoom Out"), Code::Minus, Event::Zoom(-1));
    let usual = entry(
        word("Обычный размер", "Actual Size"),
        Code::Digit0,
        Event::Zoom(0),
    );
    let help = entry(
        word("Помощь BookWeave", "BookWeave Help"),
        Code::Slash,
        Event::Help,
    );

    let line = Usual::separator;
    let part = |name: &str, items: &[&dyn IsMenuItem]| Submenu::with_items(name, true, items);
    let window = part(
        word("Окно", "Window"),
        &[
            &Usual::minimize(Some(word("Убрать в Dock", "Minimize"))),
            &Usual::zoom(Some(word("Изменить масштаб", "Zoom"))),
            &Usual::close_window(Some(word("Закрыть окно", "Close Window"))),
        ],
    )?;
    let menu = Menu::with_items(&[
        &part(
            "BookWeave",
            &[
                &Usual::about(Some(word("О программе BookWeave", "About BookWeave")), None),
                &line(),
                &Usual::hide(Some(word("Скрыть BookWeave", "Hide BookWeave"))),
                &Usual::hide_others(Some(word("Скрыть остальные", "Hide Others"))),
                &Usual::show_all(Some(word("Показать все", "Show All"))),
                &line(),
                &quit,
            ],
        )?,
        &part(
            word("Правка", "Edit"),
            &[
                &Usual::undo(Some(word("Отменить", "Undo"))),
                &Usual::redo(Some(word("Повторить", "Redo"))),
                &line(),
                &Usual::cut(Some(word("Вырезать", "Cut"))),
                &Usual::copy(Some(word("Скопировать", "Copy"))),
                &Usual::paste(Some(word("Вставить", "Paste"))),
                &Usual::select_all(Some(word("Выбрать все", "Select All"))),
            ],
        )?,
        &part(
            word("Вид", "View"),
            &[
                &usual,
                &larger,
                &smaller,
                &line(),
                &Usual::fullscreen(Some(word("Полноэкранный режим", "Full Screen"))),
            ],
        )?,
        &window,
        &part(word("Справка", "Help"), &[&help])?,
    ])?;
    menu.init_for_nsapp();
    window.set_as_windows_menu_for_nsapp();
    Ok((menu, ours))
}
