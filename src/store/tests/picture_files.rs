//! The files of the pictures and the rows that name them, also after a stop, a
//! full disk and a copy that was put back.

use super::*;
use crate::pictures::{loader, still, Trouble, Web};
use image::{Rgb, RgbImage};
use std::sync::Mutex;

fn image(name: &str) -> String {
    format!("<img src=\"https://p.example/{name}\" alt=\"{name}\">")
}
/// The first picture is a cover on offer too, the others stand in the text.
fn with(first: &str, others: &[&str]) -> Work {
    let images: String = others.iter().map(|n| image(n)).collect();
    let first = match first {
        "" => "One".to_string(),
        name => image(name) + "One",
    };
    work(&[("1", &first), ("2", &format!("Two {images}"))])
}
fn jpeg(name: &str) -> Vec<u8> {
    let red = name.as_bytes()[0];
    still::jpeg(&RgbImage::from_pixel(60, 40, Rgb([red, 90, 40]))).unwrap()
}
/// Loads all that is due. Returns what its site was asked for.
fn load_all(library: &mut Library, now: SystemTime) -> Vec<String> {
    let mut asked = vec![];
    while let Some(wanted) = library.next_picture(now).unwrap().filter(|w| w.due <= now) {
        let name = wanted.address.rsplit('/').next().unwrap().to_string();
        let file = wanted.kept.clone().unwrap_or_else(|| jpeg(&name));
        assert_eq!(file, jpeg(&name));
        library.keep_picture(&wanted, &file, true).unwrap();
        if wanted.kept.is_none() {
            asked.push(name);
        }
    }
    asked
}
fn illustrate(library: &mut Library, now: SystemTime) -> bool {
    let Some(draft) = library.next_illustrated(now).unwrap() else {
        return false;
    };
    let epub = draft.build().unwrap();
    library.put_illustrated(&draft, &epub, now).unwrap()
}
fn in_book(library: &Library, name: &str) -> bool {
    let work = library.listed_work("ao3", "7").unwrap().unwrap();
    let book = library.read_book(&work).unwrap().unwrap().1;
    let file = jpeg(name);
    book.windows(file.len()).any(|w| w == file)
}
fn pictures(folder: &Folder, id: &str) -> Vec<PathBuf> {
    let files = fs::read_dir(folder.0.join(format!("pictures/ao3.{id}")));
    files.map_or(vec![], |f| f.map(|e| e.unwrap().path()).collect())
}
fn file_of(folder: &Folder, name: &str) -> PathBuf {
    let mut files = pictures(folder, "7").into_iter();
    files
        .find(|f| fs::read(f).unwrap() == jpeg(name))
        .expect(name)
}
fn put_back(folder: &Folder, copy: &Path) {
    fs::copy(copy, folder.0.join("bookweave.db")).unwrap();
}

#[test]
fn a_copy_of_the_database_has_no_pictures_and_fits_them_when_put_back() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with("a", &["b"]), day(0)).unwrap();
    assert_eq!(load_all(&mut library, day(0)), ["a", "b"]);
    drop(library);
    let steps = [schema::STEPS, &["CREATE TABLE more (key INTEGER);"]].concat();
    drop(open_with(&folder, &steps).unwrap());
    let copies = backups(&folder);
    let bytes = fs::read(&copies[0]).unwrap();
    for name in ["a", "b"] {
        let file = jpeg(name);
        assert!(!bytes.windows(file.len()).any(|w| w == file));
    }
    // After the copy the author has put one in place of another.
    let mut library = open_with(&folder, &steps).unwrap();
    library.save(&with("a", &["c"]), day(1)).unwrap();
    assert_eq!(load_all(&mut library, day(1)), ["c"]);
    assert_eq!(pictures(&folder, "7").len(), 2);
    drop(library);

    put_back(&folder, &copies[0]);
    let mut library = folder.open();
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(in_book(&library, "a") && !in_book(&library, "b"));
    assert_eq!(load_all(&mut library, day(2)), ["b"]);
    assert!(illustrate(&mut library, day(2)));
    assert!(in_book(&library, "b"));
    // What came after the copy is still there, and its site is not asked.
    library.save(&with("a", &["b", "c"]), day(3)).unwrap();
    assert_eq!(load_all(&mut library, day(3)), [""; 0]);
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(in_book(&library, "c"));
}

/// As after a loss of power: the file is there, the row does not know it.
#[test]
fn a_file_without_its_row_is_found_by_its_address() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with("", &["a", "b"]), day(0)).unwrap();
    let before = folder.0.join("before.db");
    fs::copy(folder.0.join("bookweave.db"), &before).unwrap();
    load_all(&mut library, day(0));
    drop(library);
    put_back(&folder, &before);
    fs::write(file_of(&folder, "b"), [1]).unwrap();
    let mut library = folder.open();
    // Only the whole one counts.
    assert_eq!(load_all(&mut library, day(0)), ["b"]);
    assert_eq!(pictures(&folder, "7").len(), 2);
}

#[test]
fn a_missing_or_damaged_file_stops_nothing_and_comes_again() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with("a", &["b", "c"]), day(0)).unwrap();
    load_all(&mut library, day(0));
    let a = library.covers("ao3", "7").unwrap().unwrap().pictures[0].key;
    library.choose_cover("ao3", "7", Some(a), day(0)).unwrap();
    // The chosen one has left the chapter.
    library.save(&with("", &["b", "c"]), day(1)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    drop(library);
    fs::remove_file(file_of(&folder, "a")).unwrap();
    fs::remove_file(file_of(&folder, "b")).unwrap();
    fs::write(file_of(&folder, "c"), &jpeg("c")[..50]).unwrap();

    let mut library = folder.open();
    let covers = |library: &Library| library.covers("ao3", "7").unwrap().unwrap();
    assert_eq!(
        (covers(&library).chosen, covers(&library).pictures),
        (None, vec![])
    );
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(!in_book(&library, "b") && !in_book(&library, "c"));
    let state = library.listed_work("ao3", "7").unwrap().unwrap().pictures;
    assert!(state.loading);
    assert_eq!(load_all(&mut library, day(1)), ["a", "b", "c"]);
    assert_eq!(covers(&library).chosen, Some(a));
    assert!(illustrate(&mut library, day(1)));
    assert!(in_book(&library, "b") && in_book(&library, "c"));
    assert_eq!(library.picture("ao3", "7", a).unwrap(), Some(jpeg("a")));
    drop(library);

    // All of them at once, and only the cover while the program runs.
    fs::remove_dir_all(folder.0.join("pictures")).unwrap();
    let mut library = folder.open();
    assert_eq!(load_all(&mut library, day(1)), ["a", "b", "c"]);
    assert!(illustrate(&mut library, day(1)));
    fs::remove_file(file_of(&folder, "a")).unwrap();
    assert_eq!(library.picture("ao3", "7", a).unwrap(), None);
    assert_eq!(load_all(&mut library, day(1)), ["a"]);
    assert!(illustrate(&mut library, day(1)));
}

#[test]
fn files_go_with_their_address_and_their_work() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with("a", &["a", "b"]), day(0)).unwrap();
    let other = Work {
        id: "8".into(),
        ..with("", &["b"])
    };
    library.save(&other, day(0)).unwrap();
    assert_eq!(load_all(&mut library, day(0)), ["a", "b"]);
    // One file for the cover and the text.
    assert_eq!(pictures(&folder, "7").len(), 2);
    fs::write(folder.0.join("pictures/ao3.7/left.jpg.part"), [1]).unwrap();
    library.save(&with("a", &["a"]), day(1)).unwrap();
    assert_eq!(pictures(&folder, "7"), [file_of(&folder, "a")]);

    // The program stopped after the work was forgotten, before its files went.
    let kept = fs::read(file_of(&folder, "a")).unwrap();
    library.remove("ao3", "7").unwrap();
    assert!(!folder.0.join("pictures/ao3.7").exists());
    let sql = "INSERT INTO removed_works VALUES ('ao3', '7')";
    library.db.execute(sql, []).unwrap();
    drop(library);
    fs::create_dir_all(folder.0.join("pictures/ao3.7")).unwrap();
    fs::write(folder.0.join("pictures/ao3.7/x.jpg"), kept).unwrap();
    let library = folder.open();
    assert!(!folder.0.join("pictures/ao3.7").exists());
    assert_eq!(pictures(&folder, "8").len(), 1);
    assert_eq!(library.illustrations(1).unwrap().len(), 0);
}

struct Site(Mutex<u32>);
impl Web for Site {
    fn load(&self, _: &str) -> Result<Vec<u8>, Trouble> {
        *self.0.lock().unwrap() += 1;
        Ok(jpeg("a"))
    }
}

/// A file in place of the folder refuses them, as a full disk does.
#[test]
fn a_picture_that_cannot_be_kept_is_not_given_up() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with("", &["a"]), day(0)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    fs::write(folder.0.join("pictures"), []).unwrap();
    let library = std::sync::Arc::new(Mutex::new(library));
    let weak = std::sync::Arc::downgrade(&library);
    let site = Site(Mutex::new(0));
    for n in 0..8 {
        loader::step(&weak, &site, day(n));
        // Not at once again.
        loader::step(&weak, &site, day(n));
        assert_eq!(*site.0.lock().unwrap(), n as u32 + 1);
    }
    fs::remove_file(folder.0.join("pictures")).unwrap();
    loader::step(&weak, &site, day(9));
    loader::step(&weak, &site, day(9));
    assert!(in_book(&library.lock().unwrap(), "a"));
}

#[test]
fn a_full_disk_is_said_in_plain_words() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&work(&[("1", "One")]), day(0)).unwrap();
    let before = load(&library);
    drop(library);
    let full = "PRAGMA max_page_count = 1; CREATE TABLE more (x);
        INSERT INTO more VALUES (zeroblob(1000000));";
    let error = open_with(&folder, &[schema::STEPS, &[full]].concat());
    let error = error.err().unwrap();
    assert!(
        matches!(error, Error::NoRoom { megabytes: 52.. }),
        "{error:?}"
    );
    assert!(error.message(Lang::Ru).contains("не меньше 52 МБ"));
    assert!(backups(&folder).is_empty());
    assert_eq!(load(&folder.open()), before);

    let full = io::Error::from(io::ErrorKind::StorageFull);
    let error = Error::File("/books/a.epub".into(), full);
    assert!(error
        .message(Lang::Ru)
        .starts_with("На диске не хватает места."));
    assert!(error.message(Lang::En).starts_with("The disk is full."));
}
