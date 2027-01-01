//! Versions, and what GitHub's list of releases says about them.
//!
//! The comparison of versions is from BookSplice `src/update.rs`, commit
//! 58ddd65. Unlike there, whoever has a beta hears of stable releases too.
//!
//! No address is taken from the list: a version has one way to be written, and
//! all names and addresses follow from it.

use super::web::DOWNLOADS;
use serde_json::Value;
use url::Url;

/// "0.4.0" is newer than "0.4.0-beta.27".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    core: (u64, u64, u64),
    stable: bool,
    beta: u64,
}

impl Version {
    /// Only as `docs/releases.md` writes them, without "v".
    pub fn read(text: &str) -> Option<Self> {
        let (core, beta) = match text.split_once("-beta.") {
            Some((core, beta)) => (core, Some(beta)),
            None => (text, None),
        };
        let mut numbers = core.split('.').map(|n| n.parse().ok());
        let version = Self {
            core: (numbers.next()??, numbers.next()??, numbers.next()??),
            stable: beta.is_none(),
            beta: beta.map_or(Some(0), |n| n.parse().ok())?,
        };
        // So "+1", "01" and a fourth number are refused as well: the text
        // becomes part of addresses and file names.
        (version.to_string() == text).then_some(version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (a, b, c) = self.core;
        write!(f, "{a}.{b}.{c}")?;
        match self.stable {
            true => Ok(()),
            false => write!(f, "-beta.{}", self.beta),
        }
    }
}

/// For the user: "0.4.0 beta 27".
pub fn label(version: &str) -> String {
    version.replacen("-beta.", " beta ", 1)
}

/// A release with a package for this system.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// The package. No path: [`Version`] and the fixed ending leave no room for one.
    pub name: String,
    /// In bytes, as GitHub says.
    pub size: u64,
}

impl Release {
    fn file(&self, ending: &str) -> String {
        format!("{DOWNLOADS}/v{}/{}{ending}", self.version, self.name)
    }
    pub fn package(&self) -> String {
        self.file("")
    }
    pub fn sums(&self) -> String {
        self.file(".sha256")
    }
}

/// For the user: what is new, and the files.
pub fn page(version: &str) -> String {
    format!("https://github.com/Simarglok/BookWeave/releases/tag/v{version}")
}

/// The end of the package's name, as `tools/package.py` makes it. None: there
/// is none for this system.
pub fn ending() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("macos-arm64.dmg"),
        ("windows", "x86_64") => Some("windows-x64.zip"),
        _ => None,
    }
}

/// The newest release that `installed` may become: after a beta any newer one,
/// after a stable release only a stable one. One that lacks a file for this
/// system does not count.
pub fn pick(list: &Value, installed: &str, ending: &str) -> Option<Release> {
    let now = Version::read(installed)?;
    let fitting = list.as_array()?.iter().filter_map(|release| {
        let text = release["tag_name"].as_str()?.strip_prefix('v')?;
        let version = Version::read(text)?;
        let wanted = version > now && (version.stable || !now.stable);
        // A stable version that is still marked as a trial is not released yet.
        let released = release["draft"] == false && (release["prerelease"] == !version.stable);
        if !wanted || !released {
            return None;
        }
        let name = format!("BookWeave-{text}-{ending}");
        let files = release["assets"].as_array()?;
        let size = |name: &str| files.iter().find(|f| f["name"] == name)?["size"].as_u64();
        size(&format!("{name}.sha256"))?;
        let size = size(&name)?;
        let version_text = text.to_string();
        Some((
            version,
            Release {
                version: version_text,
                name,
                size,
            },
        ))
    });
    fitting.max_by_key(|(version, _)| *version).map(|(_, r)| r)
}

/// The SHA-256 in the file beside a package: one line, "sum  name".
pub fn sum(text: &str, name: &str) -> Option<String> {
    let mut lines = text.lines();
    let (sum, rest) = lines.next()?.split_once("  ")?;
    let good = sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit());
    (good && rest == name && lines.next().is_none()).then(|| sum.to_ascii_lowercase())
}

/// Whether a download may come from there: the releases of this repository, and
/// the servers of GitHub that hold their files.
pub fn of_github(url: &Url) -> bool {
    let plain = url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    let host = url.host_str().unwrap_or_default();
    let ours = "/Simarglok/BookWeave/releases/download/";
    plain
        && (host.ends_with(".githubusercontent.com")
            || host == "github.com" && url.path().starts_with(ours))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::json;

    pub fn entry(version: &str, files: &[&str]) -> Value {
        let files = files.iter().map(|name| json!({ "name": name, "size": 3 }));
        json!({
            "tag_name": format!("v{version}"),
            "draft": false,
            "prerelease": version.contains('-'),
            "assets": files.collect::<Vec<_>>(),
        })
    }
    pub fn release(version: &str) -> Value {
        let name = format!("BookWeave-{version}-x.zip");
        entry(version, &[&name, &format!("{name}.sha256")])
    }
    fn picked(list: &Value, installed: &str) -> Option<String> {
        pick(list, installed, "x.zip").map(|r| r.version)
    }

    #[test]
    fn versions_have_an_order_and_one_way_to_be_written() {
        let read = |text| Version::read(text).unwrap();
        assert!(read("0.4.0") > read("0.4.0-beta.27"));
        assert!(read("0.4.0-beta.27") > read("0.4.0-beta.9"));
        assert!(read("0.4.1-beta.1") > read("0.4.0"));
        for wrong in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.03",
            "+1.2.3",
            "1.2.3-rc.1",
            "1.2.3-beta",
            "1.2.3-beta.01",
            "1.2.3-beta.1-beta.2",
            "1.2.3-beta./../x",
            "1.2.3/..",
            " 1.2.3",
            "v1.2.3",
        ] {
            assert_eq!(Version::read(wrong), None, "{wrong}");
        }
        assert_eq!(label("0.4.0-beta.27"), "0.4.0 beta 27");
        assert!(Version::read(env!("CARGO_PKG_VERSION")).is_some());
    }

    #[test]
    fn a_beta_hears_of_all_a_stable_version_only_of_stable_ones() {
        let list = json!([
            release("0.2.0-beta.1"),
            release("0.1.0"),
            release("0.1.0-beta.10"),
            release("0.1.0-beta.9"),
        ]);
        assert_eq!(picked(&list, "0.1.0-beta.9").unwrap(), "0.2.0-beta.1");
        assert_eq!(picked(&list, "0.0.9").unwrap(), "0.1.0");
        assert_eq!(picked(&list, "0.1.0"), None);
        assert_eq!(picked(&list, "0.2.0-beta.1"), None);
        assert_eq!(picked(&list, "0.3.0-beta.1"), None);
        let stable = json!([release("0.1.0-beta.10"), release("0.1.0")]);
        assert_eq!(picked(&stable, "0.1.0-beta.10").unwrap(), "0.1.0");
        // Before the first release, and instead of a list.
        assert_eq!(picked(&json!([]), "0.1.0-beta.1"), None);
        assert_eq!(picked(&json!({ "message": "x" }), "0.1.0-beta.1"), None);
    }

    #[test]
    fn only_a_whole_and_finished_release_counts() {
        let name = "BookWeave-0.2.0-x.zip";
        let other = "BookWeave-0.2.0-y.zip";
        for files in [
            &[name][..],
            &["BookWeave-0.2.0-x.zip.sha256"],
            &[other],
            &[],
        ] {
            assert_eq!(picked(&json!([entry("0.2.0", files)]), "0.1.0"), None);
        }
        for (field, value) in [("draft", true), ("prerelease", true)] {
            let mut one = release("0.2.0");
            one[field] = value.into();
            assert_eq!(picked(&json!([one]), "0.1.0"), None, "{field}");
        }
        let list = json!([release("0.2.0/../../x"), release("0.2.0")]);
        let found = pick(&list, "0.1.0", "x.zip").unwrap();
        assert_eq!((found.name.as_str(), found.size), (name, 3));
    }

    #[test]
    fn a_sum_belongs_to_its_file() {
        let sum_text = "Ab".repeat(32);
        let line = format!("{sum_text}  a.zip\n");
        assert_eq!(sum(&line, "a.zip").unwrap(), "ab".repeat(32));
        for wrong in [
            String::new(),
            format!("{sum_text}  b.zip\n"),
            format!("{line}{line}"),
            format!("{}  a.zip", &sum_text[1..]),
            "<html>  a.zip".into(),
        ] {
            assert_eq!(sum(&wrong, "a.zip"), None, "{wrong}");
        }
    }

    #[test]
    fn downloads_come_only_from_github() {
        let good = |text: &str| of_github(&Url::parse(text).unwrap());
        assert!(good(
            "https://github.com/Simarglok/BookWeave/releases/download/v1/a.zip"
        ));
        assert!(good("https://release-assets.githubusercontent.com/github-production-release-asset/1/2?sig=3"));
        for wrong in [
            "http://github.com/Simarglok/BookWeave/releases/download/v1/a.zip",
            "https://github.com/Somebody/BookWeave/releases/download/v1/a.zip",
            "https://github.com/Simarglok/BookWeave/releases/download/../../../x/a.zip",
            "https://github.com:444/Simarglok/BookWeave/releases/download/v1/a.zip",
            "https://github.com.example.org/Simarglok/BookWeave/releases/download/v1/a.zip",
            "https://a@github.com/Simarglok/BookWeave/releases/download/v1/a.zip",
            "https://githubusercontent.com.example.org/a",
            "https://evilgithubusercontent.com/a",
            "https://127.0.0.1/a",
        ] {
            assert!(!good(wrong), "{wrong}");
        }
    }
}
