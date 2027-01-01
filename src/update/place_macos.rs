//! Replacing `BookWeave.app`, mostly in the Applications folder.
//!
//! Nothing here gets the mark of a download (quarantine): BookWeave fetches the
//! file itself, after the user has allowed BookWeave once. So macOS does not
//! ask again. It lets an application that is not protected by a paid signature
//! be renamed by its own process.

use super::{exchange, output, starts, take_back, Broken, Exchange, Failure, Place, STAGE};
use crate::store::FOLDER_VARIABLE;
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// Waits at its input until BookWeave has ended, however that happens, and
/// starts the new one. `-n`: the system may not have noticed the end yet. If
/// the new one cannot be opened, the old one comes back.
const STARTER: &str = r#"
/bin/cat >/dev/null
start() { /usr/bin/open -n ${2:+--env} ${2:+"$2"} "$1"; }
for n in 1 2 3 4 5; do
  if start "$0" "$2"; then /bin/rm -rf "$1"; exit; fi
  /bin/sleep 1
done
/bin/mv "$0" "$1/refused.app" && /bin/mv "$1/old.app" "$0" && start "$0" "$2"
if [ -d "$0" ]; then /bin/rm -rf "$1"; fi
"#;

pub struct Installed {
    /// It has to live as long as this program: its input is what it waits at.
    starter: Mutex<Option<Child>>,
}

/// `BookWeave.app` around this program, and the way from there to its file.
fn bundle() -> Option<(PathBuf, PathBuf)> {
    let program = std::env::current_exe().ok()?.canonicalize().ok()?;
    let app = program.ancestors().nth(3)?;
    let inside = program.strip_prefix(app).ok()?;
    let good = app.extension()? == "app" && inside.starts_with("Contents/MacOS");
    good.then(|| (app.to_path_buf(), inside.to_path_buf()))
}

fn stage(app: &Path) -> PathBuf {
    app.with_file_name(STAGE)
}

/// A line of the application's `Info.plist`.
fn about(app: &Path, name: &str) -> Option<String> {
    let mut command = Command::new("/usr/bin/plutil");
    command.args(["-extract", name, "raw", "-o", "-"]);
    let text = output(command.arg(app.join("Contents/Info.plist")))?;
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

impl Installed {
    pub fn new() -> Self {
        Self {
            starter: Mutex::default(),
        }
    }

    fn start_later(&self, app: &Path, stage: &Path) -> io::Result<()> {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", STARTER]).arg(app).arg(stage);
        // Nothing of the environment reaches an application on its own.
        if let Some(folder) = std::env::var_os(FOLDER_VARIABLE) {
            let mut setting = std::ffi::OsString::from(format!("{FOLDER_VARIABLE}="));
            setting.push(folder);
            command.arg(setting);
        }
        let child = command
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        *self.starter.lock().unwrap_or_else(PoisonError::into_inner) = Some(child);
        Ok(())
    }
}

/// The application out of the disk image, without the Finder showing it.
fn copy_out(image: &Path, volume: &Path, goal: &Path) -> Result<(), Failure> {
    let hdiutil = |arguments: &[&str], path: &[&Path]| {
        let mut command = Command::new("/usr/bin/hdiutil");
        command.args(arguments).args(path);
        // `hdiutil` fails with "Resource busy" when somebody looks at the new volume.
        (1..=4).any(|attempt| {
            let done = output(&mut command).is_some();
            if !done {
                std::thread::sleep(Duration::from_secs(attempt));
            }
            done
        })
    };
    fs::create_dir(volume).map_err(|e| Failure::Refused(e.to_string()))?;
    let options = [
        "attach",
        "-readonly",
        "-nobrowse",
        "-noautoopen",
        "-mountpoint",
    ];
    if !hdiutil(&options, &[volume, image]) {
        // It may be there all the same.
        let mut detach = Command::new("/usr/bin/hdiutil");
        output(detach.args(["detach", "-force"]).arg(volume));
        return Err(Failure::Unusable);
    }
    let mut copy = Command::new("/usr/bin/ditto");
    let copied = output(copy.arg(volume.join("BookWeave.app")).arg(goal)).is_some();
    if !hdiutil(&["detach"], &[volume]) {
        // It is read-only, so nothing is lost.
        hdiutil(&["detach", "-force"], &[volume]);
    }
    match copied {
        true => Ok(()),
        false => Err(Failure::Unusable),
    }
}

impl Place for Installed {
    fn prepare(&self) -> Result<(), Failure> {
        let (app, _) = bundle().ok_or(Failure::NoPackage)?;
        // Downloaded and not moved yet: macOS shows it a copy of itself.
        if app.to_string_lossy().contains("/AppTranslocation/") {
            return Err(Failure::NotMoved);
        }
        let stage = stage(&app);
        // Left by an update that was interrupted.
        if stage.join("volume").exists() {
            let mut detach = Command::new("/usr/bin/hdiutil");
            output(detach.args(["detach", "-force"]).arg(stage.join("volume")));
        }
        let _ = fs::remove_dir_all(&stage);
        // Other users of this Mac may write in Applications too, but not here.
        let made = DirBuilder::new().mode(0o700).create(&stage);
        made.map_err(|e| match e.kind() {
            // The disk image.
            io::ErrorKind::ReadOnlyFilesystem => Failure::NotMoved,
            _ => Failure::NoRight,
        })
    }

    fn unpack(&self, package: &[u8], version: &str) -> Result<(), Failure> {
        let (app, inside) = bundle().ok_or(Failure::NoPackage)?;
        let stage = stage(&app);
        let (image, new) = (stage.join("package.dmg"), stage.join("new.app"));
        fs::write(&image, package).map_err(|e| Failure::Refused(e.to_string()))?;
        copy_out(&image, &stage.join("volume"), &new)?;
        let _ = fs::remove_file(&image);
        let mut signature = Command::new("/usr/bin/codesign");
        signature.args(["--verify", "--deep", "--strict"]).arg(&new);
        let name = "CFBundleIdentifier";
        let same = about(&app, name).is_some_and(|ours| about(&new, name) == Some(ours));
        let promised = about(&new, "CFBundleShortVersionString").as_deref() == Some(version);
        if !same || !promised || output(&mut signature).is_none() {
            return Err(Failure::Unusable);
        }
        starts(&mut Command::new(new.join(inside)), version)
    }

    fn exchange(&self) -> Result<(), Failure> {
        let (app, _) = bundle().ok_or(Failure::NoPackage)?;
        let stage = stage(&app);
        let one = [Exchange {
            new: stage.join("new.app"),
            place: app.clone(),
            old: stage.join("old.app"),
        }];
        exchange(&one)?;
        self.start_later(&app, &stage).map_err(|error| {
            let whole = take_back(&one);
            Broken { error, whole }.into()
        })
    }

    fn clear(&self) {
        if let Some((app, _)) = bundle() {
            let _ = fs::remove_dir_all(stage(&app));
        }
    }
}
