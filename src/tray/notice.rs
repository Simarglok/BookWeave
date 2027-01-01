//! Telling of new chapters while nobody looks at the window: a notification of
//! the system, and a dot on the icon, which needs no permission of anybody.
//!
//! What the reader has not seen yet is one list, and it makes one notification.
//! The checks come at least 20 minutes apart, so a later find renews the
//! notification that is there: with a banner at most once an hour, in between
//! quietly. `unread.json` in the data folder keeps the list until the window is
//! opened; if it is lost, only the dot is.
//!
//! `system` is what differs between macOS and Windows.

#[cfg_attr(target_os = "macos", path = "notice_macos.rs")]
#[cfg_attr(target_os = "windows", path = "notice_windows.rs")]
mod system;

use crate::say;
use bookweave::book::Lang;
use bookweave::follow::announce::Fresh;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

pub use system::{allowed, ask, open_settings, Poster};

const FILE: &str = "unread.json";
/// Between two banners.
const QUIET: Duration = Duration::from_secs(60 * 60);
/// So many works are named. macOS and Windows show about four lines.
const NAMED: usize = 3;

#[derive(Debug, Default)]
pub struct Unread {
    works: Vec<Fresh>,
    banner: Option<Instant>,
}

impl Unread {
    pub fn read(folder: &Path) -> Self {
        let text = fs::read(folder.join(FILE)).unwrap_or_default();
        let value: Value = serde_json::from_slice(&text).unwrap_or_default();
        let work = |one: &Value| {
            let text = |name: &str| one[name].as_str().map(str::to_string);
            Some(Fresh {
                site: text("site")?,
                id: text("id")?,
                title: text("title")?,
                new: usize::try_from(one["new"].as_u64()?).ok()?,
            })
        };
        let all = value["works"].as_array().into_iter().flatten();
        Self {
            works: all.filter_map(work).collect(),
            banner: None,
        }
    }

    /// Losing this is no reason to disturb the reader.
    pub fn write(&self, folder: &Path) {
        if self.works.is_empty() {
            let _ = fs::remove_file(folder.join(FILE));
            return;
        }
        let work =
            |w: &Fresh| json!({ "site": w.site, "id": w.id, "title": w.title, "new": w.new });
        let value = json!({ "works": self.works.iter().map(work).collect::<Vec<_>>() });
        let part = folder.join("unread.json.part");
        if fs::write(&part, format!("{value}\n")).is_ok() {
            let _ = fs::rename(&part, folder.join(FILE));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.works.is_empty()
    }

    pub fn add(&mut self, fresh: Fresh) {
        let mut all = self.works.iter_mut();
        match all.find(|w| (&w.site, &w.id) == (&fresh.site, &fresh.id)) {
            Some(work) => {
                work.new += fresh.new;
                work.title = fresh.title;
            }
            None => self.works.push(fresh),
        }
    }

    /// Whether the next notification may show a banner. If so, it does.
    pub fn loud(&mut self, now: Instant) -> bool {
        let loud = self.banner.is_none_or(|last| now - last >= QUIET);
        if loud {
            self.banner = Some(now);
        }
        loud
    }

    /// The reader has the list in front of them. Gives the works they have not
    /// seen before.
    pub fn take(&mut self) -> Vec<(String, String)> {
        self.banner = None;
        let works = std::mem::take(&mut self.works);
        works.into_iter().map(|w| (w.site, w.id)).collect()
    }

    /// Title and text of the notification.
    pub fn text(&self, lang: Lang) -> (String, String) {
        let quoted = |title: &str| match lang {
            Lang::Ru => format!("«{title}»"),
            Lang::En => format!("“{title}”"),
        };
        // Without a title, which a broken library may cause, it only says how many.
        let named = |w: &&Fresh| !w.title.is_empty();
        if let [work] = &self.works[..] {
            let text = match (lang, work.new) {
                (Lang::Ru, 1) => "Вышла новая глава".into(),
                (Lang::Ru, n) => format!("{} {}", out(n), chapters(lang, n)),
                (Lang::En, 1) => "A new chapter is out".into(),
                (Lang::En, n) => format!("{} are out", chapters(lang, n)),
            };
            return match work.title.is_empty() {
                true => (text, String::new()),
                false => (quoted(&work.title), text),
            };
        }
        let count = self.works.len();
        let title = match lang {
            Lang::Ru if form(count) == 0 => format!("Новые главы в {count} работе"),
            Lang::Ru => format!("Новые главы в {count} работах"),
            Lang::En => format!("New chapters in {count} works"),
        };
        let line = |w: &Fresh| format!("{} – {}", quoted(&w.title), chapters(lang, w.new));
        // The newest ones first.
        let mut lines: Vec<String> = self
            .works
            .iter()
            .rev()
            .filter(named)
            .take(NAMED)
            .map(line)
            .collect();
        if count > lines.len() && !lines.is_empty() {
            let more = count - lines.len();
            lines.push(match lang {
                Lang::Ru => format!("и ещё {more}"),
                Lang::En => format!("and {more} more"),
            });
        }
        (title, lines.join("\n"))
    }
}

/// Which of the three Russian forms goes with a number: 1, 2 to 4, 5 and more.
fn form(n: usize) -> usize {
    match (n % 10, n % 100) {
        (1, rest) if rest != 11 => 0,
        (2..=4, rest) if !(12..=14).contains(&rest) => 1,
        _ => 2,
    }
}

fn out(n: usize) -> &'static str {
    ["Вышла", "Вышли", "Вышло"][form(n)]
}

fn chapters(lang: Lang, n: usize) -> String {
    match (lang, n) {
        (Lang::Ru, n) => {
            let words = ["новая глава", "новые главы", "новых глав"];
            format!("{n} {}", words[form(n)])
        }
        (Lang::En, 1) => "1 new chapter".into(),
        (Lang::En, n) => format!("{n} new chapters"),
    }
}

/// Over the icon while there is something unread.
pub fn hint(lang: Lang) -> &'static str {
    say(
        lang,
        "BookWeave: есть новые главы",
        "BookWeave: there are new chapters",
    )
}

/// Before macOS asks for the permission. Its question is small, stands in a
/// corner, and shows its answers only under the mouse.
pub fn why(lang: Lang) -> &'static str {
    say(
        lang,
        "Когда выйдут новые главы, BookWeave может прислать уведомление, даже если его окно закрыто. Для этого нужно ваше разрешение.\n\nКогда вы закроете это сообщение, вопрос появится справа вверху экрана. Наведите на него мышь, нажмите «Параметры» и выберите «Разрешить». Передумать можно в любой момент в настройках BookWeave.",
        "When new chapters are out, BookWeave can send you a notification, even while its window is closed. It needs your permission for this.\n\nWhen you close this message, the question appears at the top right of the screen. Point at it with the mouse, click Options and choose Allow. You can change your mind at any time in the settings of BookWeave.",
    )
}

/// The part of the page's address that leads to these works (`web/news.js`).
pub fn place(works: &[(String, String)]) -> String {
    let code = |text: &str| -> String {
        let plain = |b: &u8| b.is_ascii_alphanumeric() || b"-_.".contains(b);
        let one = |b: u8| match plain(&b) {
            true => char::from(b).to_string(),
            false => format!("%{b:02X}"),
        };
        text.bytes().map(one).collect()
    };
    let keys = works
        .iter()
        .map(|(s, i)| format!("{}/{}", code(s), code(i)));
    format!("#new={}", keys.collect::<Vec<_>>().join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(id: &str, new: usize) -> Fresh {
        Fresh {
            site: "ao3".into(),
            id: id.into(),
            title: format!("Lamp {id}"),
            new,
        }
    }

    fn unread(works: &[(&str, usize)]) -> Unread {
        let mut all = Unread::default();
        works.iter().for_each(|(id, new)| all.add(fresh(id, *new)));
        all
    }

    #[test]
    fn one_work_is_named_with_its_number() {
        for (new, ru, en) in [
            (1, "Вышла новая глава", "A new chapter is out"),
            (2, "Вышли 2 новые главы", "2 new chapters are out"),
            (5, "Вышло 5 новых глав", "5 new chapters are out"),
            (11, "Вышло 11 новых глав", "11 new chapters are out"),
            (21, "Вышла 21 новая глава", "21 new chapters are out"),
        ] {
            let one = unread(&[("1", new)]);
            assert_eq!(one.text(Lang::Ru), ("«Lamp 1»".into(), ru.into()));
            assert_eq!(one.text(Lang::En), ("“Lamp 1”".into(), en.into()));
        }
    }

    #[test]
    fn several_works_make_one_notification() {
        let all = unread(&[("1", 1), ("2", 2), ("1", 1)]);
        assert_eq!(
            all.text(Lang::Ru),
            (
                "Новые главы в 2 работах".into(),
                "«Lamp 2» – 2 новые главы\n«Lamp 1» – 2 новые главы".into()
            )
        );
        let many: Vec<(String, usize)> = (1..=21).map(|n| (n.to_string(), 1)).collect();
        let many: Vec<(&str, usize)> = many.iter().map(|(id, n)| (id.as_str(), *n)).collect();
        let (title, text) = unread(&many).text(Lang::Ru);
        assert_eq!(title, "Новые главы в 21 работе");
        assert_eq!(text.lines().count(), 4);
        assert!(text.ends_with("и ещё 18"), "{text}");
    }

    #[test]
    fn a_work_without_a_title_is_only_counted() {
        let untitled = |id: &str| Fresh {
            title: String::new(),
            ..fresh(id, 1)
        };
        let mut all = Unread::default();
        all.add(untitled("1"));
        assert_eq!(all.text(Lang::Ru), ("Вышла новая глава".into(), "".into()));
        all.add(untitled("2"));
        assert_eq!(
            all.text(Lang::Ru),
            ("Новые главы в 2 работах".into(), "".into())
        );
        all.add(fresh("3", 1));
        let text = "«Lamp 3» – 1 новая глава\nи ещё 2";
        assert_eq!(all.text(Lang::Ru).1, text);
    }

    #[test]
    fn the_list_is_kept_until_the_reader_has_seen_it() {
        let folder = std::env::temp_dir().join(format!("bookweave-unread-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).unwrap();
        assert!(Unread::read(&folder).is_empty());
        unread(&[("1", 1), ("2", 2)]).write(&folder);
        let mut again = Unread::read(&folder);
        assert_eq!(again.works, [fresh("1", 1), fresh("2", 2)]);
        let seen = again.take();
        assert_eq!(place(&seen), "#new=ao3/1,ao3/2");
        again.write(&folder);
        assert!(!folder.join(FILE).exists());
        fs::write(folder.join(FILE), r#"{"works":[{"id":1},"x"]}"#).unwrap();
        assert!(Unread::read(&folder).is_empty());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_banner_comes_at_most_once_an_hour() {
        let mut all = unread(&[("1", 1)]);
        let start = Instant::now();
        let minutes = |n: u64| start + Duration::from_secs(60 * n);
        assert!(all.loud(minutes(0)));
        assert!(!all.loud(minutes(20)));
        assert!(!all.loud(minutes(59)));
        assert!(all.loud(minutes(60)));
        // Seen: what comes now is news again.
        all.take();
        assert!(all.loud(minutes(61)));
    }

    #[test]
    fn nothing_but_plain_letters_gets_into_an_address() {
        let odd = [("a'3".to_string(), "1\n</script>,é".to_string())];
        assert_eq!(place(&odd), "#new=a%273/1%0A%3C%2Fscript%3E%2C%C3%A9");
    }
}
