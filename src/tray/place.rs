//! What is kept of the window between two starts: size, place, and whether the
//! reader has been told that closing it does not end the program, and what the
//! permission for notifications is for. In `window.json` in the data folder. Without it, or with nonsense in it, the
//! window opens as at the first start.

use serde_json::{json, Value};
use std::fs;
use std::path::Path;

const FILE: &str = "window.json";
/// In points, as all sizes here.
pub const SMALLEST: (f64, f64) = (360.0, 420.0);
const USUAL: (f64, f64) = (1000.0, 760.0);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// Width and height of the page.
    pub size: Option<(f64, f64)>,
    /// The upper left corner, in the unit in which the system arranges its
    /// screens: points on macOS, pixels on Windows.
    pub corner: Option<(f64, f64)>,
    pub maximized: bool,
    pub told: bool,
    /// The permission for notifications has been explained once.
    pub asked: bool,
}

/// A screen, in the unit of [`Kept::corner`], and its size in points.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub corner: (f64, f64),
    pub extent: (f64, f64),
    pub points: (f64, f64),
}

impl Kept {
    pub fn read(folder: &Path) -> Self {
        let text = fs::read(folder.join(FILE)).unwrap_or_default();
        let value: Value = serde_json::from_slice(&text).unwrap_or_default();
        let pair = |a: &str, b: &str| {
            let number = |name: &str| value[name].as_f64().filter(|n| n.abs() < 100_000.0);
            Some((number(a)?, number(b)?))
        };
        Self {
            size: pair("width", "height").filter(|s| s.0 > 0.0 && s.1 > 0.0),
            corner: pair("x", "y"),
            maximized: value["maximized"] == true,
            told: value["told"] == true,
            asked: value["asked"] == true,
        }
    }

    /// Losing this is no reason to disturb the reader.
    pub fn write(&self, folder: &Path) {
        let mut value =
            json!({ "maximized": self.maximized, "told": self.told, "asked": self.asked });
        if let Some((width, height)) = self.size {
            value["width"] = width.into();
            value["height"] = height.into();
        }
        if let Some((x, y)) = self.corner {
            value["x"] = x.into();
            value["y"] = y.into();
        }
        let part = folder.join("window.json.part");
        if fs::write(&part, format!("{value}\n")).is_ok() {
            let _ = fs::rename(&part, folder.join(FILE));
        }
    }

    /// Size and corner for the screens there are now. Without a corner the
    /// system chooses the place.
    pub fn fitting(&self, screens: &[Screen]) -> ((f64, f64), Option<(f64, f64)>) {
        let corner = self.corner.filter(|c| screens.iter().any(|s| s.holds(*c)));
        let screen = corner.and_then(|c| screens.iter().find(|s| s.holds(c)));
        let (width, height) = self.size.unwrap_or(USUAL);
        // Room for the title, the menu bar or the task bar.
        let most = screen.or(screens.first()).map_or(USUAL, |s| s.points);
        let size = (
            width.min(most.0 - 20.0).max(SMALLEST.0),
            height.min(most.1 - 110.0).max(SMALLEST.1),
        );
        (size, corner)
    }
}

impl Screen {
    /// Whether a window with this corner has a title that can be taken with the mouse.
    fn holds(&self, (x, y): (f64, f64)) -> bool {
        let (left, top) = self.corner;
        let (width, height) = self.extent;
        x >= left - 200.0 && x < left + width - 100.0 && y >= top - 10.0 && y < top + height - 60.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: Screen = Screen {
        corner: (0.0, 0.0),
        extent: (2880.0, 1800.0),
        points: (1440.0, 900.0),
    };

    fn kept(size: (f64, f64), corner: (f64, f64)) -> Kept {
        Kept {
            size: Some(size),
            corner: Some(corner),
            ..Kept::default()
        }
    }

    #[test]
    fn it_comes_back_as_it_was() {
        let folder = std::env::temp_dir().join(format!("bookweave-window-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir(&folder).unwrap();
        assert_eq!(Kept::read(&folder), Kept::default());
        let mut all = kept((800.5, 600.0), (-1200.0, 40.0));
        (all.maximized, all.told, all.asked) = (true, true, true);
        all.write(&folder);
        assert_eq!(Kept::read(&folder), all);
        for nonsense in ["", "[]", r#"{"width":-5,"height":"x","x":1e300,"y":1}"#] {
            fs::write(folder.join(FILE), nonsense).unwrap();
            assert_eq!(Kept::read(&folder), Kept::default(), "{nonsense}");
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_window_is_never_out_of_reach() {
        let usual = Kept::default().fitting(&[LAPTOP]);
        assert_eq!(usual, (USUAL, None));
        let same = kept((800.0, 600.0), (100.0, 50.0));
        assert_eq!(
            same.fitting(&[LAPTOP]),
            ((800.0, 600.0), Some((100.0, 50.0)))
        );
        // The second screen is gone.
        let away = kept((800.0, 600.0), (3000.0, 50.0));
        assert_eq!(away.fitting(&[LAPTOP]), ((800.0, 600.0), None));
        let second = Screen {
            corner: (2880.0, 0.0),
            ..LAPTOP
        };
        assert_eq!(away.fitting(&[LAPTOP, second]).1, Some((3000.0, 50.0)));
        // A title above the screen cannot be taken with the mouse.
        assert_eq!(
            kept((800.0, 600.0), (10.0, -90.0)).fitting(&[LAPTOP]).1,
            None
        );
        let large = kept((9000.0, 9000.0), (0.0, 0.0));
        assert_eq!(large.fitting(&[LAPTOP]).0, (1420.0, 790.0));
        let small = kept((10.0, 10.0), (0.0, 0.0));
        assert_eq!(small.fitting(&[LAPTOP]).0, SMALLEST);
        assert_eq!(Kept::default().fitting(&[]).1, None);
    }
}
