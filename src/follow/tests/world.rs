//! An invented AO3, its queue and an invented clock around a real library.

use super::super::*;
use crate::sites::by_hand::{ByHand, Page, World};
use crate::sites::Failure;
use crate::store::SavedWork;
use crate::work::{Chapter, Status, Work};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::UNIX_EPOCH;

pub const MIN: u64 = 60_000;
pub const HOUR: u64 = 60 * MIN;
pub const DAY: u64 = 24 * HOUR;
/// Six in the morning of a day in January 2027.
pub const START: u64 = 20_830 * DAY + 6 * HOUR;

/// Words that no other chapter has.
pub fn text(word: &str) -> String {
    let words: Vec<String> = (0..60).map(|n| format!("{word}{n}")).collect();
    format!("<p>{}</p>", words.join(" "))
}

/// A work on the invented site.
#[derive(Clone)]
pub struct There {
    /// As text: the page escapes it, as AO3 does.
    pub title: String,
    pub author: &'static str,
    /// Asks visitors first, see [`adult_page`].
    pub adult: bool,
    pub stamp: u64,
    pub complete: bool,
    /// Planned with one chapter: no heading, no ID.
    pub single: bool,
    /// ID, title behind the number, HTML.
    pub chapters: Vec<(u32, &'static str, String)>,
}
impl There {
    pub fn new(chapters: &[(u32, &'static str, &str)]) -> Self {
        let chapters = chapters
            .iter()
            .map(|(id, title, word)| (*id, *title, text(word)));
        Self {
            title: String::new(),
            author: "ink_otter",
            adult: false,
            stamp: 1000,
            complete: false,
            single: false,
            chapters: chapters.collect(),
        }
    }
    fn page(&self, id: &str, shown: &[usize], menu: bool) -> String {
        let count = self.chapters.len();
        let planned = match (self.single, self.complete) {
            (true, _) | (_, true) => count.to_string(),
            _ => "?".into(),
        };
        let options: String = self
            .chapters
            .iter()
            .enumerate()
            .map(|(i, c)| format!("<option value=\"{}\">{}. x</option>", c.0, i + 1))
            .collect();
        let menu = if menu && count > 1 {
            format!("<li class=\"chapter\"><select name=\"selected_id\">{options}</select></li>")
        } else {
            String::new()
        };
        let chapters: String = shown.iter().map(|&i| {
            let (chapter, title, text) = &self.chapters[i];
            if self.single {
                return format!("<div class=\"userstuff\">{text}</div>");
            }
            let title = if title.is_empty() { String::new() } else { format!(": {title}") };
            format!("<div class=\"chapter\"><div class=\"chapter preface group\"><h3 class=\"title\"><a href=\"/works/{id}/chapters/{chapter}\">Chapter {}</a>{title}</h3></div><div class=\"userstuff module\">{text}</div></div>", i + 1)
        }).collect();
        let title = match self.title.as_str() {
            "" => format!("Lamp {id}"),
            title => title.replace('&', "&amp;").replace('<', "&lt;"),
        };
        let author = self.author;
        outer(&format!(
            r##"<div class="work"><ul class="work navigation actions">{menu}<li class="download"><a href="/downloads/{id}/Lamp.html?updated_at={}">HTML</a></li></ul>
<div class="wrapper"><dl class="work meta group"><dt class="stats">Stats:</dt><dd class="stats"><dl class="stats"><dt class="published">Published:</dt><dd class="published">2026-01-31</dd><dt class="words">Words:</dt><dd class="words">1,234</dd><dt class="chapters">Chapters:</dt><dd class="chapters">{count}/{planned}</dd></dl></dd></dl></div>
<div id="work-skin"><div id="workskin"><div class="preface group"><h2 class="title heading">{title}</h2><h3 class="byline heading"><a rel="author" href="/users/a/pseuds/a">{author}</a></h3></div><div id="chapters">{chapters}</div></div></div></div>
<div id="feedback"><p>A comment.</p></div>"##,
            self.stamp
        ))
    }
}

fn outer(main: &str) -> String {
    format!("<!DOCTYPE html><html><body class=\"logged-out\"><div id=\"outer\"><div id=\"main\">{main}</div></div></body></html>")
}

pub fn html(status: u16, body: &str) -> Page {
    let kind = ("content-type".to_string(), "text/html".to_string());
    Ok((status, vec![kind], body.into()))
}
pub fn redirect(to: &str) -> Page {
    Ok((302, vec![("location".into(), to.into())], String::new()))
}
pub fn busy() -> Page {
    Ok((429, vec![], "busy".into()))
}
pub fn adult_page() -> Page {
    let main = "<p class=\"caution\">This work could have adult content.</p><a href=\"/works/1?view_adult=true\">Yes</a>";
    html(200, &outer(main))
}

#[derive(Default)]
pub struct Site {
    pub works: BTreeMap<String, There>,
    /// These works answer with something else.
    pub instead: BTreeMap<String, Page>,
    /// These answers come first.
    pub first: VecDeque<Page>,
    /// And as long as there is one, this.
    pub always: Option<Page>,
}
impl Site {
    fn answer(&mut self, path: &str) -> Page {
        if let Some(page) = self.first.pop_front() {
            return page;
        }
        if let Some(page) = &self.always {
            return page.clone();
        }
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let parts: Vec<&str> = path.split('/').skip(2).collect();
        let id = parts[0];
        if let Some(page) = self.instead.get(id) {
            return page.clone();
        }
        let Some(work) = self.works.get(id) else {
            return html(404, "");
        };
        if work.adult && !query.contains("view_adult=true") {
            return adult_page();
        }
        let all: Vec<usize> = (0..work.chapters.len()).collect();
        let first = work.chapters[0].0;
        match parts[1..] {
            ["navigate"] => {
                let line = |c: &(u32, _, _)| {
                    format!("<li><a href=\"/works/{id}/chapters/{}\">x</a></li>", c.0)
                };
                let lines: String = work.chapters.iter().map(line).collect();
                html(
                    200,
                    &outer(&format!("<ol class=\"chapter index group\">{lines}</ol>")),
                )
            }
            ["chapters", chapter] => {
                let mut ids = work.chapters.iter();
                match ids.position(|c| c.0.to_string() == chapter) {
                    Some(i) => html(200, &work.page(id, &[i], true)),
                    None => redirect(&format!("/works/{id}")),
                }
            }
            _ if query.contains("view_full_work") => html(200, &work.page(id, &all, false)),
            _ if work.single => html(200, &work.page(id, &all, false)),
            _ => redirect(&format!("/works/{id}/chapters/{first}")),
        }
    }
}

impl Pages for ByHand {
    fn load(&self, request: Request, order: Order) -> Result<Receiver<Reply>, NotAllowed> {
        ByHand::load(self, request, order)
    }
    fn withdraw(&self, request: &Request) {
        ByHand::withdraw(self, request);
    }
    fn state(&self) -> State {
        ByHand::state(self)
    }
    fn rest(&self, on: bool) {
        ByHand::rest(self, on);
    }
    fn is_quiet(&self) -> bool {
        ByHand::is_quiet(self)
    }
}
struct Time(Arc<World>);
impl Clock for Time {
    fn now(&self) -> SystemTime {
        at(self.0.now.load(SeqCst))
    }
}

pub fn at(ms: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(ms)
}

/// The program while it runs.
struct Running {
    library: Arc<Mutex<Library>>,
    follower: Arc<Follower>,
    worker: Worker,
    queue: ByHand,
}

pub struct Test {
    pub site: Arc<Mutex<Site>>,
    pub world: Arc<World>,
    running: Option<Running>,
    pub folder: PathBuf,
}
impl Drop for Test {
    fn drop(&mut self) {
        self.running = None;
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Test {
    pub fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let n = NUMBER.fetch_add(1, SeqCst);
        let name = format!("bookweave-follow-{}-{n}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        Self::within(folder, START)
    }
    /// The folder is emptied now and removed at the end.
    pub fn within(folder: PathBuf, start: u64) -> Self {
        let _ = std::fs::remove_dir_all(&folder);
        let site = Arc::new(Mutex::new(Site::default()));
        let answers = site.clone();
        let world = World::new(start, move |path| answers.lock().unwrap().answer(path));
        let mut test = Self {
            site,
            world,
            running: None,
            folder,
        };
        test.open();
        test
    }
    /// A site with one work, "1", that is followed by its link and loaded.
    pub fn with(work: There) -> Self {
        let test = Self::new();
        test.put("1", work);
        test.follower()
            .follow_link("https://archiveofourown.org/works/1", Lang::Ru)
            .unwrap();
        let mut test = test;
        test.run(HOUR);
        test.forget();
        test
    }

    pub fn close(&mut self) {
        self.running = None;
    }
    pub fn open(&mut self) {
        let library = Arc::new(Mutex::new(Library::open(&self.folder).unwrap()));
        let queue = ByHand::open(&self.world);
        let clock = Box::new(Time(self.world.clone()));
        let follower = Arc::new(Follower::idle(
            library.clone(),
            Box::new(queue.clone()),
            clock,
        ));
        self.running = Some(Running {
            worker: Worker::new(follower.core.clone()),
            library,
            follower,
            queue,
        });
    }
    pub fn restart(&mut self) {
        self.close();
        self.open();
    }

    /// What the server needs.
    pub fn parts(&self) -> (Arc<Mutex<Library>>, Arc<Follower>) {
        let running = self.running.as_ref().unwrap();
        (running.library.clone(), running.follower.clone())
    }
    /// Does one thing. Until when there is nothing more to do; 0: look again.
    pub fn step(&mut self) -> u64 {
        let running = self.running.as_mut().unwrap();
        let follower = running.worker.step().map_or(u64::MAX, |t| {
            t.duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
        });
        running.queue.step().map_or(0, |queue| queue.min(follower))
    }

    pub fn follower(&self) -> &Follower {
        &self.running.as_ref().unwrap().follower
    }
    pub fn library(&self) -> MutexGuard<'_, Library> {
        self.running.as_ref().unwrap().library.lock().unwrap()
    }
    pub fn saved(&self, id: &str) -> SavedWork {
        self.library().load("ao3", id).unwrap().unwrap()
    }
    pub fn work(&self, id: &str) -> Followed {
        self.follower().work("ao3", id).unwrap().unwrap()
    }
    pub fn load(&self, id: &str) {
        self.follower().load("ao3", id, Lang::Ru).unwrap();
    }

    pub fn put(&self, id: &str, work: There) {
        self.site.lock().unwrap().works.insert(id.into(), work);
    }
    /// Changes a work on the site, with a new time stamp.
    pub fn change(&self, id: &str, change: impl FnOnce(&mut There)) {
        let mut site = self.site.lock().unwrap();
        let work = site.works.get_mut(id).unwrap();
        change(work);
        work.stamp += 1;
    }
    pub fn first(&self, page: Page) {
        self.site.lock().unwrap().first.push_back(page);
    }
    pub fn always(&self, page: Option<Page>) {
        self.site.lock().unwrap().always = page;
    }

    pub fn now(&self) -> u64 {
        self.world.now.load(SeqCst)
    }
    /// Lets the program run for so long.
    pub fn run(&mut self, time: u64) {
        let end = self.now() + time;
        loop {
            let now = self.now();
            // Another look after a request that was just handed over or sent.
            let next = self.step().max(now + 1);
            if next > end {
                self.world.now.store(end, SeqCst);
                return;
            }
            self.world.now.store(next, SeqCst);
        }
    }

    /// Hands over the first request and lets the site answer. The program has
    /// not looked at the answer yet.
    pub fn answer_only(&mut self) {
        let running = self.running.as_mut().unwrap();
        running.worker.step();
        assert_eq!(running.queue.step(), None);
    }

    /// The requests since the last call of [`Test::forget`].
    pub fn paths(&self) -> Vec<String> {
        let seen = self.world.seen.lock().unwrap();
        seen.iter().map(|(_, path)| path.clone()).collect()
    }
    pub fn times(&self) -> Vec<u64> {
        self.world
            .seen
            .lock()
            .unwrap()
            .iter()
            .map(|s| s.0)
            .collect()
    }
    pub fn forget(&self) {
        self.world.seen.lock().unwrap().clear();
    }

    /// Saves a work as a downloaded file gives it: without IDs of the site.
    pub fn save_file(&self, id: &str, chapters: &[(&str, &str)]) {
        let there = self.site.lock().unwrap().works.get(id).cloned();
        let there = there.filter(|w| !w.title.is_empty());
        let mut library = self.library();
        let chapters = chapters
            .iter()
            .enumerate()
            .map(|(i, (title, word))| Chapter {
                title: match *title {
                    "" => format!("Chapter {}", i + 1),
                    title => format!("Chapter {}: {title}", i + 1),
                },
                body: text(word),
                ..Chapter::default()
            });
        let mut work = Work {
            site: "ao3".into(),
            id: id.into(),
            link: format!("https://archiveofourown.org/works/{id}"),
            title: there
                .as_ref()
                .map_or(format!("Lamp {id}"), |w| w.title.clone()),
            authors: vec![there.map_or("ink_otter", |w| w.author).into()],
            status: Status::InProgress,
            published: "2026-01-31".into(),
            chapters: chapters.collect(),
            ..Work::default()
        };
        let old = library.load("ao3", id).unwrap();
        let old = old.as_ref().map_or(&[][..], |s| &s.chapters);
        settle(&library, old, &mut work, &Decisions::new()).unwrap();
        library.save(&work, at(self.now())).unwrap();
        library.build_book("ao3", id, Lang::Ru).unwrap();
    }
    /// A second connection, to make the database refuse something.
    pub fn sql(&self, sql: &str) {
        let db = rusqlite::Connection::open(self.folder.join("bookweave.db")).unwrap();
        db.execute_batch(sql).unwrap();
    }
}

pub fn no_connection() -> Page {
    Err(Failure::Connection("no route".into()))
}
