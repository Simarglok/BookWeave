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
    assert_eq!(library.illustrations(1).unwrap().0.len(), 0);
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
    // Its site is asked for nothing only once.
    for n in 0..8 {
        loader::step(&weak, &site, day(n));
        assert_eq!(*site.0.lock().unwrap(), 1);
    }
    fs::remove_file(folder.0.join("pictures")).unwrap();
    loader::step(&weak, &site, day(9));
    loader::step(&weak, &site, day(9));
    assert!(in_book(&library.lock().unwrap(), "a"));

    // The same when the database cannot be written.
    let mut open = library.lock().unwrap();
    open.save(&with("", &["a", "b"]), day(10)).unwrap();
    open.build_book("ao3", "7", Lang::En).unwrap();
    open.db.execute_batch("PRAGMA query_only = ON").unwrap();
    drop(open);
    for n in 11..15 {
        loader::step(&weak, &site, day(n));
        assert_eq!(*site.0.lock().unwrap(), 3);
    }
    let open = library.lock().unwrap();
    open.db.execute_batch("PRAGMA query_only = OFF").unwrap();
    drop(open);
    loader::step(&weak, &site, day(16));
    assert_eq!(*site.0.lock().unwrap(), 4);
}

/// A folder in place of the file cannot be read, like one that is locked.
#[test]
fn a_file_that_cannot_be_read_now_stays_known_without_loading() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with("", &["a", "b"]), day(0)).unwrap();
    load_all(&mut library, day(0));
    library.build_book("ao3", "7", Lang::En).unwrap();
    library.load_pictures(false).unwrap();
    let file = file_of(&folder, "a");
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(!in_book(&library, "a") && in_book(&library, "b"));
    let later = SystemTime::now() + Duration::from_secs(2 * 3600);
    // Still not: the book stays as it is.
    assert!(library.next_illustrated(later).unwrap().is_none());
    fs::remove_dir(&file).unwrap();
    fs::write(&file, jpeg("a")).unwrap();
    assert!(illustrate(
        &mut library,
        later + Duration::from_secs(2 * 3600)
    ));
    assert!(in_book(&library, "a"));
    drop(library);

    // An older database, and a last attempt that a stop has ended.
    let library = folder.open();
    let sql = "UPDATE illustrations SET picture = NULL, due = NULL, useless = 1";
    library.db.execute(sql, []).unwrap();
    drop(library);
    let library = folder.open();
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(in_book(&library, "a") && in_book(&library, "b"));
}

/// As on a damaged disk. It must not hold up the other pictures.
#[test]
fn a_file_that_stays_unreadable_is_loaded_again() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with("", &["a"]), day(0)).unwrap();
    load_all(&mut library, day(0));
    library.build_book("ao3", "7", Lang::En).unwrap();
    library.save(&with("", &["a", "b"]), day(1)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    let file = file_of(&folder, "a");
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert_eq!(load_all(&mut library, day(1)), ["b"]);
    assert!(library.next_illustrated(day(1)).unwrap().is_none());
    assert_eq!(library.next_picture(day(2)).unwrap(), None);
    assert!(library.next_illustrated(day(2)).unwrap().is_none());
    let a = library.next_picture(day(2)).unwrap().unwrap();
    assert!(a.address.ends_with("/a"));
    // Its site does not have it any more: the book gets the other one.
    library.no_picture(&a, None, false).unwrap();
    assert!(illustrate(&mut library, day(3)));
    assert!(in_book(&library, "b") && !in_book(&library, "a"));
    let state = library.listed_work("ao3", "7").unwrap().unwrap().pictures;
    assert_eq!((state.loading, state.missing), (false, 1));
}

#[test]
fn a_lost_cover_comes_from_its_other_address() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with("a1", &[]), day(0)).unwrap();
    let mut both = with("a1", &[]);
    both.chapters[0].body.insert_str(0, &image("a2"));
    library.save(&both, day(0)).unwrap();
    let cover = still::jpeg(&RgbImage::from_pixel(600, 900, Rgb([1, 90, 40]))).unwrap();
    while let Some(wanted) = library.next_picture(day(0)).unwrap() {
        library.keep_picture(&wanted, &cover, true).unwrap();
    }
    let covers = |library: &Library| library.covers("ao3", "7").unwrap().unwrap();
    let [shown] = &covers(&library).pictures[..] else {
        panic!("one picture, shown once");
    };
    library
        .choose_cover("ao3", "7", Some(shown.key), day(1))
        .unwrap();
    let sql = "SELECT picture FROM pictures WHERE picture IS NOT NULL";
    let name: String = library.db.query_row(sql, [], |row| row.get(0)).unwrap();
    drop(library);
    fs::remove_file(folder.0.join("pictures/ao3.7").join(name)).unwrap();
    // The other address has its file, for the text. No site is asked.
    let library = folder.open();
    let now = covers(&library);
    assert_eq!(now.pictures.len(), 1);
    assert_eq!(now.chosen, Some(now.pictures[0].key));
    let file = library.picture("ao3", "7", now.pictures[0].key).unwrap();
    assert_eq!(file, Some(cover));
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
