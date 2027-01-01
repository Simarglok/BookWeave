//! An update from the list to the end of the program, with an invented GitHub
//! and an invented place.

use super::release::tests::release;
use super::*;
use serde_json::json;

const PACKAGE: &[u8] = b"abc";

/// What happens, in its order. The parts of the invented world share it.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);
impl Log {
    fn add(&self, what: impl Into<String>) {
        self.0.lock().unwrap().push(what.into());
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

#[derive(Clone)]
struct Fake {
    log: Log,
    versions: Arc<Mutex<Vec<&'static str>>>,
    sum_of: &'static [u8],
    unreachable: bool,
    /// The user presses "Cancel" while this happens.
    cancel_at: &'static str,
    fails_at: Option<(&'static str, Failure)>,
    updater: Arc<Mutex<Option<Arc<Core>>>>,
}

impl Fake {
    fn new(versions: &[&'static str]) -> Self {
        Self {
            log: Log::default(),
            versions: Arc::new(Mutex::new(versions.to_vec())),
            sum_of: PACKAGE,
            unreachable: false,
            cancel_at: "",
            fails_at: None,
            updater: Arc::default(),
        }
    }
    fn open(&self) -> Updater {
        let part = || Box::new(self.clone());
        let core = Core::new("0.1.0-beta.1", Some("x.zip"), part(), part(), part());
        let core = Arc::new(core);
        *self.updater.lock().unwrap() = Some(core.clone());
        Updater(core)
    }
    fn step(&self, name: &'static str) -> Result<(), Failure> {
        self.log.add(name);
        if self.cancel_at == name {
            let core = self.updater.lock().unwrap().clone().unwrap();
            Updater(core).cancel();
        }
        match &self.fails_at {
            Some((at, failure)) if *at == name => Err(failure.clone()),
            _ => Ok(()),
        }
    }
    /// Asks, presses the button, and does the work on this thread.
    fn update(&self) -> (Updater, Vec<String>) {
        let updater = self.open();
        updater.0.ask();
        let release = updater.0.begin().unwrap();
        self.log.take();
        updater.0.run(&release);
        (updater, self.log.take())
    }
}

impl Web for Fake {
    fn list(&self) -> Result<Vec<u8>, Trouble> {
        self.log.add("list");
        if self.unreachable {
            return Err(Trouble::Unreachable);
        }
        let versions = self.versions.lock().unwrap();
        let all: Vec<_> = versions.iter().map(|v| release(v)).collect();
        Ok(json!(all).to_string().into_bytes())
    }
    fn sums(&self, release: &Release) -> Result<Vec<u8>, Trouble> {
        self.log.add(release.sums());
        let sum = sha256::sha256(self.sum_of);
        Ok(format!("{sum}  {}\n", release.name).into_bytes())
    }
    fn package(&self, release: &Release, seen: web::Seen) -> Result<Vec<u8>, Trouble> {
        self.log.add(release.package());
        let _ = self.step("download");
        match seen(2) && seen(3) {
            true => Ok(PACKAGE.into()),
            false => Err(Trouble::Cancelled),
        }
    }
}
impl Place for Fake {
    fn prepare(&self) -> Result<(), Failure> {
        self.step("prepare")
    }
    fn unpack(&self, package: &[u8], version: &str) -> Result<(), Failure> {
        assert_eq!((package, version), (PACKAGE, "0.1.0-beta.2"));
        self.step("unpack")
    }
    fn exchange(&self) -> Result<(), Failure> {
        self.step("exchange")
    }
    fn clear(&self) {
        self.log.add("clear");
    }
}
impl Host for Fake {
    fn when_quiet(&self, goes_on: &dyn Fn() -> bool, act: &mut dyn FnMut() -> bool) {
        let _ = self.step("wait");
        if goes_on() {
            act();
        }
    }
    fn newer(&self, label: &str) {
        self.log.add(format!("newer {label}"));
    }
    fn end(&self) {
        self.log.add("end");
    }
}

#[test]
fn nothing_is_loaded_before_the_press() {
    let fake = Fake::new(&["0.1.0-beta.2"]);
    let updater = fake.open();
    assert!(!updater.state().asked);
    // Without a newer version there is nothing to press.
    updater.update().unwrap();
    assert_eq!(updater.0.ask(), DAY);
    assert_eq!(fake.log.take(), ["list", "newer 0.1.0 beta 2"]);
    let state = updater.state();
    assert_eq!((state.phase, state.asked), (Phase::Idle, true));
    assert_eq!(state.release.unwrap().version, "0.1.0-beta.2");
}

#[test]
fn without_a_release_or_a_connection_it_is_silent() {
    for versions in [&[][..], &["0.1.0-beta.1"], &["0.0.9"]] {
        let fake = Fake::new(versions);
        let updater = fake.open();
        assert_eq!(updater.0.ask(), DAY);
        assert_eq!(fake.log.take(), ["list"]);
        assert_eq!(updater.state().release, None);
    }
    let mut fake = Fake::new(&["0.1.0-beta.2"]);
    fake.unreachable = true;
    let updater = fake.open();
    assert_eq!(updater.0.ask(), HOUR);
    let state = updater.state();
    assert_eq!((state.phase, state.release), (Phase::Idle, None));
    assert!(state.asked);
}

#[test]
fn an_update_goes_step_by_step() {
    let (updater, log) = Fake::new(&["0.1.0-beta.2"]).update();
    let file = format!(
        "{}/v0.1.0-beta.2/BookWeave-0.1.0-beta.2-x.zip",
        web::DOWNLOADS
    );
    let sums = format!("{file}.sha256");
    let steps = [
        "prepare", &sums, &file, "download", "unpack", "wait", "exchange", "end",
    ];
    assert_eq!(log, steps);
    assert_eq!(updater.state().phase, Phase::Restarting);
    // A second press changes nothing.
    assert_eq!(updater.0.begin(), None);
}

#[test]
fn a_wrong_sum_changes_nothing() {
    let mut fake = Fake::new(&["0.1.0-beta.2"]);
    fake.sum_of = b"abd";
    let (updater, log) = fake.update();
    assert_eq!(log[3..], ["download", "clear"]);
    assert_eq!(updater.state().phase, Phase::Failed(Failure::WrongSum));
    // The button is there again, and the message goes when it was read.
    assert!(updater.0.begin().is_some());
    updater.0.lock().state.phase = Phase::Failed(Failure::WrongSum);
    updater.cancel();
    assert_eq!(updater.state().phase, Phase::Idle);
}

#[test]
fn a_failure_of_the_system_leaves_the_old_program() {
    for (step, failure) in [
        ("prepare", Failure::NoRight),
        ("unpack", Failure::Unusable),
        ("exchange", Failure::Refused("no".into())),
    ] {
        let mut fake = Fake::new(&["0.1.0-beta.2"]);
        fake.fails_at = Some((step, failure.clone()));
        let (updater, log) = fake.update();
        assert_eq!(log[log.len() - 2..], [step, "clear"]);
        assert_eq!(updater.state().phase, Phase::Failed(failure));
    }
}

#[test]
fn what_could_not_be_put_back_is_kept() {
    let mut fake = Fake::new(&["0.1.0-beta.2"]);
    let lost = Failure::Lost("no".into());
    fake.fails_at = Some(("exchange", lost.clone()));
    let (updater, log) = fake.update();
    assert_eq!(log.last().unwrap(), "exchange");
    let failed = Phase::Failed(lost);
    assert_eq!(updater.state().phase, failed);
    // The notice stays, even when the release is withdrawn.
    fake.versions.lock().unwrap().clear();
    updater.0.ask();
    let state = updater.state();
    assert_eq!(state.phase, failed);
    assert!(state.release.is_some());
    // No second try: it says the same again.
    updater.cancel();
    assert_eq!(updater.state().phase, Phase::Idle);
    fake.log.take();
    updater.update().unwrap();
    assert_eq!(updater.state().phase, failed);
    assert!(fake.log.take().is_empty());
}

#[test]
fn it_can_be_cancelled_until_the_exchange() {
    for step in ["prepare", "download", "unpack", "wait"] {
        let mut fake = Fake::new(&["0.1.0-beta.2"]);
        fake.cancel_at = step;
        let (updater, log) = fake.update();
        assert!(!log.contains(&"exchange".into()), "{step}");
        assert_eq!(log.last().unwrap(), "clear");
        assert_eq!(updater.state().phase, Phase::Idle, "{step}");
    }
}

#[test]
fn a_later_list_changes_the_offer_but_not_an_update_on_its_way() {
    let fake = Fake::new(&["0.1.0-beta.2"]);
    let updater = fake.open();
    updater.0.ask();
    fake.versions.lock().unwrap().push("0.1.0");
    updater.0.ask();
    assert_eq!(updater.0.begin().unwrap().version, "0.1.0");
    fake.versions.lock().unwrap().push("0.2.0");
    updater.0.ask();
    assert_eq!(updater.state().release.unwrap().version, "0.1.0");
    updater.0.lock().state.phase = Phase::Idle;
    // Withdrawn.
    fake.versions.lock().unwrap().clear();
    updater.0.ask();
    assert_eq!(updater.state().release, None);
}

#[test]
fn every_failure_has_words_and_a_way_on() {
    let by_hand = [
        Failure::NoPackage,
        Failure::NotMoved,
        Failure::NoRight,
        Failure::Refused("x".into()),
        Failure::Lost("x".into()),
    ];
    let again = [
        Failure::Unreachable,
        Failure::Download("x".into()),
        Failure::WrongSum,
        Failure::Unusable,
    ];
    assert!(by_hand.iter().all(Failure::by_hand));
    assert!(!again.iter().any(Failure::by_hand));
    for failure in by_hand.iter().chain(&again) {
        assert!(failure.message(Lang::Ru).contains("BookWeave") || !failure.by_hand());
        assert_ne!(failure.message(Lang::Ru), failure.message(Lang::En));
    }
}
