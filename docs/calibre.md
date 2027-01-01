# Calibre

How BookWeave can find the user's Calibre, put books into it and check the result. Studied on 30 December 2026 for [issue 57](https://github.com/Simarglok/BookWeave/issues/57), for BookWeave as an application on the user's own Mac or Windows computer. Nothing of this is built yet.

**In short:**

- BookWeave can find Calibre and the libraries Calibre knows without help. The user chooses a library once. A library has an ID of its own, so BookWeave finds it again after it was renamed or moved, and asks once before going on there.
- The way to write is Calibre's own program `calibredb`. While Calibre is closed, nothing has to be set up. While Calibre is open, `calibredb` refuses every library and changes nothing: the book waits, or it goes through Calibre's Content Server if the user has given BookWeave an account there.
- Replacing the EPUB of a record keeps all its fields, the cover, the other formats, reading positions and highlights.
- Calibre stores the file unchanged, but writes the record's details into every copy it hands out. Two downloads of an unchanged record are identical.
- What the owner has to choose is under [Decisions](#decisions-for-the-owner), what would be built under [Plan](#plan).

How sure each statement is:

- **Doc:** Calibre's manual (`manual/`) or a page of Apple or Microsoft.
- **Source:** read in [Calibre 9.21.0](https://github.com/kovidgoyal/calibre/tree/v9.21.0), commit `bd82d0b` of 18 December 2026. File names without a folder at the start are in `src/calibre/`. Other versions are named.
- **Tried:** seen on GitHub's machines with invented books and new libraries, on macOS and Windows with 9.21.0. "All versions" means also 8.16.2 on both and 6.29.0 on Windows. [How](#what-was-tried).
- **Assumed:** our conclusion, not tested.

## One lock for the whole user account

Everything below follows from this rule. Calibre's window, `calibre-server` and `calibredb` on a folder take the same lock, named `db`, and hold it as long as they run (source: `gui2/main.py:468`, `srv/standalone.py:205`, `db/cli/main.py:195`, `utils/lock.py`).

- There is one lock per user account of the computer. It does not matter which library is open, nor which settings folder is used. It is the same since 3.0 of 2017 (source).
- While the window or a server runs, `calibredb` on a folder ends with exit code 1 and "Another calibre program such as calibre-server or the main calibre program is running", also for `list` and for a library that is not open. It touches nothing (tried).
- The other way round, a user who starts Calibre while `calibredb` works gets "Cannot start calibre" (tried). A call takes about half a second with a small library, but adding a book without a cover took 2 to 12 seconds, because Calibre draws one. So BookWeave makes one call at a time and none without a reason.
- The lock does not reach other computers or other accounts. Two computers with one library in a shared folder do not see each other (source).
- `calibredb` never talks to an open window; only `calibre` itself does (source: `gui2/main.py`).

**For agents:** the lock of a test on the owner's Mac is the lock of the owner's Calibre, even with a new library and `CALIBRE_CONFIG_DIRECTORY`. Calls of `calibredb` and `calibre-server` belong on GitHub's machines. There is a variable to bypass the lock; never use it.

## Finding Calibre

| System | Where, in this order | How sure |
| --- | --- | --- |
| Both | The place the user has named | |
| macOS | The application with the ID `net.kovidgoyal.calibre`, asked from the system; then `/Applications/calibre.app` and `~/Applications/calibre.app`. The programs are in `Contents/MacOS` | Source. The system did not know a copy that had never been opened (tried), hence the two paths |
| Windows | `InstallPath` in `HKLM\Software\calibre 64bit\Installer`, usually `C:\Program Files\Calibre2`; then `PATH`; then the command in `HKCR\calibre\shell\open\command` | Tried with 6.29.0, 8.16.2 and 9.21.0. On ARM the key is `calibre ARM64` (source) |
| Windows, portable | Nothing in the system points to it, so the user names the folder `Calibre Portable` | Tried |

- `calibredb --version` gives the version and does not need the lock (source: `db/cli/main.py:290`).
- **Portable:** `calibredb.exe` started directly uses the settings of an installed Calibre, not its own. BookWeave has to set what the starter sets: `CALIBRE_CONFIG_DIRECTORY` to `Calibre Settings` and `CALIBRE_PORTABLE_BUILD` to `Calibre\calibre.exe` (tried; source: `bypy/windows/portable.cpp`).
- **Two installations:** use the one the user names. A newer one [upgrades the library](#versions-of-calibre).
- **No Calibre:** BookWeave works as before and says nothing until the user opens the Calibre settings.

## Libraries

### Which ones there are

Calibre keeps its settings in `~/Library/Preferences/calibre`, on Windows in `%APPDATA%\calibre`, or where `CALIBRE_CONFIG_DIRECTORY` points (source: `constants.py:397`). Two files there name the libraries (tried):

- `global.py.json`, `library_path`: the library that was open last.
- `gui.json`, `library_usage_stats`: all libraries the window knows, as path (with `/` also on Windows) and number of uses.

BookWeave only reads these files. A library that was never opened in the window is missing there, so the user can also name a folder.

A folder is a library when it contains `metadata.db`. **Check this before every call:** `calibredb list` creates a missing folder and a new, empty library in it (tried). A library that has just been moved would otherwise come back empty at the old place.

BookWeave may read `metadata.db` with SQLite, read-only, also while Calibre is open (tried). It needs `library_id` (`uuid`), `books` (`id`, `uuid`, `path`), `data` (`book`, `format`, `name`), `identifiers` and `PRAGMA user_version`. Writing to it stays forbidden. Calibre's manual warns against opening libraries from untrusted sources (doc: `faq.rst`), so BookWeave opens only the one the user has chosen.

### Several libraries

People have several libraries, and switching in Calibre is normal (doc: `faq.rst`). BookWeave names its library in every call and never uses "the current one".

| Means | Good for | Not good for |
| --- | --- | --- |
| `uuid` in the table `library_id` | Recognising the library for good: stays after renaming and moving (tried) | A copy has the same (tried); "Restore database" gives a new one (tried) |
| Path of the folder | Telling a copy from the original | Changes with moving and renaming |
| Name of the folder | Showing it to the user, with the path when two have the same | Two libraries may share it |
| ID on the Content Server (`Library_One`) | Calls to the server, asked anew each time; Cyrillic letters and `#` in it work (tried) | Made from the folder's name; two of one name become `Library_One` and `Library_One1` in changing order (tried; doc: `url_scheme.rst`) |

BookWeave keeps the ID and the last path:

| What it finds | What it does |
| --- | --- |
| Same path, same ID | Goes on |
| Path gone, known libraries have the ID | Books wait, and BookWeave asks once: "Your library seems to be at … now. Go on there?" It never decides this itself: nothing tells a moved library from a backup copy whose original is on a disconnected drive |
| Path gone, no known library has the ID | Books wait. Asks to connect the drive or to name the new place |
| Same path, other ID, and every linked record is there with its number and `uuid` | The database was restored: takes the new ID. Record numbers, their `uuid` and identifiers survive a restoring (tried) |
| Same path, other ID, other records | Another library: asks, writes nothing |

- **Who chooses, and when:** the user, once, when switching Calibre on in BookWeave. The library opened last is the suggestion.
- **Works in different libraries:** the link of a work names its library, so this is possible at any time. Changing the choice affects only new works; the others stay where they are. Whether the choice is offered for each work is [decision 2](#decisions-for-the-owner).
- **A record moved to another library** in Calibre keeps its `uuid`, a copied one gets a new one (source: `gui2/actions/copy_to_library.py:224`). BookWeave can find a moved record in the other known libraries by it and offers to follow.
- **A deleted library:** the link stays, the user is asked. Books in BookWeave are not affected.

### Cloud folders and network drives

Calibre's manual advises against network drives. For synchronised folders it says that Calibre and the synchronising program must not work at the same time, that data loss remains possible, and that Google Drive is incompatible (doc: `faq.rst`, "networked drive"). Writing by BookWeave carries the same risk as working in Calibre itself, and one more: BookWeave writes when nobody is looking, perhaps while Calibre is open **on another computer**. Nothing shows that. So the user is told once, when choosing such a library.

A file can be listed but still be **only in the cloud**:

- macOS: reading such a file loads it first; that can block or fail with a timeout. `stat` tells it by the flag `SF_DATALESS` without loading the file (doc: [TN3150](https://developer.apple.com/documentation/technotes/tn3150-getting-ready-for-data-less-files)).
- Windows: `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` (doc: [file attributes](https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants)).
- Calibre has no code for this (source). It would wait for the file like any program (assumed).

BookWeave looks at the flag before it opens `metadata.db` or a book. In checks from time to time it leaves such a file alone. For writing it lets the system load the file, with a time limit and outside the program's main thread. Until it is there, the book waits: "The library is still in the cloud."

A network drive is recognised by the system's answer for the drive (assumed: `statfs` without `MNT_LOCAL`, `GetDriveTypeW`). When it is not connected, the path is gone: BookWeave waits and does not take it for a deleted library.

On macOS, BookWeave needs the user's permission for iCloud Drive, Documents, Desktop, network and external drives. The system asks once by itself, but BookWeave has no paid signature, so it may ask again after each update (assumed). Calibre's usual place, `~/Calibre Library`, is not affected.

## Ways to write

| Way | Safety | What the user does | Calibre closed | Calibre open |
| --- | --- | --- | --- | --- |
| **`calibredb` on the folder** | Calibre's own code and lock | Nothing | Works | Refuses, changes nothing |
| **`calibredb` through the Content Server** | The same code; the open window shows the change at once | Once: switch the server on, let it start with Calibre, add an account for BookWeave | No server; use the first way | Works, also for a library that is not open |
| Own requests to the Content Server | As above, but the calls (`/cdb/…`) are not documented for others and may change | The same | No | Works. No gain over `calibredb` |
| Own add-on in Calibre | Inside the window, so no lock and no password | Installs it, restarts Calibre, updates it with BookWeave | Does not run | Works. Python in Calibre's process, to be kept working with every version; its licence would have to follow Calibre's GPL (assumed) |
| Folder that Calibre watches, or opening the file with Calibre | Adds to whatever library is open, gives no answer | Chooses the folder | No | Cannot replace the file of a certain record |
| `metadata.db` directly | None | | Forbidden by [AGENTS.md](../AGENTS.md#books-and-data) | |

**Recommended:** the first two together. It is one program with two addresses, `--with-library FOLDER` or `--with-library http://127.0.0.1:8080/#LIBRARY`, and the same commands. The first needs no setup and comes first; the second is an offer for people who keep Calibre open. All checks read the folder, whichever way the book went. macOS and Windows behave the same (tried), except for [books that are open elsewhere](#failures-and-safety).

| State | What happens |
| --- | --- |
| Calibre closed | The book is written at once |
| Open, no server, or no account that may write | The book is ready in BookWeave and waits. BookWeave tries again every few minutes as long as something waits, and at "Try now" |
| Open, server on, account may write | Written at once through the server; the reader sees the new file at the next download |
| Open with another library | The same as the three rows above |
| Calibre is just starting or closing | One call is refused, the next one works |
| Only `calibre-server` runs, without the window | The book waits: this server can be started with any folders, also with a copy of the library |
| Calibre hidden beside the clock | Still open: the lock stays (source) |

### A server with a password that only allows reading

A common setup: Calibre is open most of the time, its server asks for a password, the account may only read, and all libraries are offered. Without any change there (tried with the open window and with `calibre-server`, on both systems):

- **Works:** everything BookWeave reads from the folder, so all checks. The read-only account could also list records and fetch the stored files, but BookWeave does not need it.
- **Does not work:** writing. The folder is refused by the lock, the server answers "Forbidden". Nothing is damaged by trying.
- **So** new chapters wait in BookWeave and go in when Calibre is closed. If it never is, they wait for ever; the page has to say so plainly: "3 books are waiting. Close Calibre for a moment, or allow BookWeave to write while it is open."
- **The alternative** leaves the reading account as it is: the user adds a second account for BookWeave under Preferences > Sharing over the net > User accounts, with the right to make changes and limited to the chosen library ("Only the specified libraries"). A new account worked at once in the running server (tried with an account added by command; for the window: source, `gui2/preferences/server.py:1537`), although the window speaks of a restart.
- Such an account writes to its library and does not see the others (tried). The limit goes by the name of the folder, so after renaming the library it has to be set anew (source: `srv/users.py:372`). An account limited to certain **books** of a library cannot use `calibredb` there: "Forbidden" (tried).
- BookWeave recommends the limited account, but does not create it itself.

The server's other switch, "Allow un-authenticated local connections to make changes", needs no password but opens the libraries to every program on the computer and, in Firefox, to any website (doc: `srv/opts.py`, `local_write`). BookWeave does not suggest it.

## The record

### Adding

1. Look in `identifiers` for `bookweave` = `SITE:ID`. None: go on. One, and BookWeave had noted an adding whose fingerprint this file has: it was interrupted after the adding, only the link is missing. Anything else is [a book the user already has](#tying-a-work-to-its-record): ask.
2. Note the adding and the fingerprint of the file, then `calibredb add --with-library LIBRARY --duplicates FILE`, with the file from BookWeave's data folder, for example `ao3.1.epub`. The answer is `Added book ids: 5`.
3. Read the `uuid` of record 5, compare the stored file and store the link.

- Without `--duplicates` Calibre refuses a book with a similar title and the same author, **with exit code 0** (tried). Looking for what the user already has is BookWeave's own step before.
- The identifier needs no option: Calibre makes it from the EPUB's own `urn:bookweave:ao3:1` (tried). `identifiers:"=bookweave:=ao3:1"` finds exactly this work (tried).
- Calibre fills in from the EPUB: title, authors, series with number, tags (fandoms, rating, tags and the rest), summary, language, date and cover (tried). After that the fields belong to the user.
- A date without a time is moved by Calibre from the last day of a month to the day before (not in December), and from the first to the second, so that the month is right in all time zones (31 January tried; source: `utils/date.py:119`).
- A book without a cover gets a picture of its first page (tried; source: `ebooks/metadata/epub.py:255`). Every book from BookWeave has a cover now, which should also make adding quick (not tried).

### Replacing the EPUB

`calibredb add_format --with-library LIBRARY 5 FILE` puts the file in place of the old EPUB. Compared were all tables and files of a library in which everything had been changed by hand before (tried on all versions):

- **Changed:** the EPUB, its size in `data`, `last_modified`, and later the number of pages that Calibre counts.
- **Unchanged:** title, authors, tags, series, rating, comments, publisher, cover, own columns, identifiers, other formats, reading positions and highlights.

Positions and highlights stay in the database, but whether they still point to the right place depends on the book. Highlights are found by the file name of the chapter, which BookWeave [keeps](decisions.md). Calibre's last position counts the place in the order of chapters, so a chapter inserted before it moves it by one (source: `src/pyj/read_book/`). New chapters at the end do no harm.

Calibre does not check what it gets: a text file named `.epub` is taken (tried). A record that does not exist gives exit code 1 and `NoSuchBook` (tried).

**Calibre keeps no copy of the old file** (source). So BookWeave replaces without a question only a file it knows as its own. Any other EPUB may hold text that exists nowhere else, such as chapters that are gone from the site. Before replacing one, after the user has agreed, BookWeave puts a copy into its data folder. The copy stays until the user deletes it, and can be downloaded at the work.

### Tying a work to its record

BookWeave keeps for each work: ID and path of the library, `uuid` and number of the record, and two fingerprints of the stored file ([below](#comparing-files)).

- The `uuid` of the record decides, together with the ID of the library. The number is only for the call: before each use BookWeave checks that number and `uuid` still belong together. Calibre does not give a number to another record later (tried).
- Title, author, path and file name are no keys: Calibre renames folders and files when the user edits the title.
- The identifier `bookweave` is the second sign, for a lost data folder. It says which work a record is about, not what is in its file. The user can delete it; that does not break the link.

| Case | What BookWeave does |
| --- | --- |
| Record deleted | Reports it, does not add it again by itself ([decision 5](#decisions-for-the-owner)). A record taken back from Calibre's trash has its old number and `uuid` (tried), and the link works again |
| Only the EPUB deleted, record there | The next update puts it back, as long as the link exists |
| Fields edited | Nothing. They are the user's |
| Records merged in Calibre | The other record's `uuid` is gone: like deleted; the identifier may show the record that is left |
| Two records with the identifier | The linked one counts. Without a link: asks |
| Other formats (AZW3 converted from the EPUB) | Stay as they are, so they keep the old chapters. BookWeave says so once |
| The user already has the book from elsewhere | See below |

**Finding a book the user already has.** Before the first adding, in this order:

1. The identifier `bookweave`: certainly this work.
2. The address of the work in the identifiers `url` or `uri`. FanFicFare writes it there with `|` in place of `:` ([source](https://github.com/JimmXinu/FanFicFare/blob/639a1fefbd9fbd9c04b109715f9e360620fe9369/calibre-plugin/fff_plugin.py#L3083)). Practically certain.
3. The same title and author: only a guess.

BookWeave shows the record and asks: "Use this record" (its EPUB is replaced, the fields stay) or "Add as a new book". When the EPUB there comes from BookWeave, it can also tell which chapters the new one lacks, because the names of chapter files hold the site's IDs.

## What Calibre does to the file

**In the library** the file stays exactly as BookWeave sent it (tried). It changes only through:

| Cause | Change |
| --- | --- |
| Reading in Calibre's viewer | By default a copy of bookmarks and highlights in `META-INF/calibre_bookmarks.txt`, nothing else (writing tried, default: source `gui2/viewer/ui.py:878`). The database keeps them too |
| Edit book, edit the contents, polish, unpack, convert EPUB to EPUB | Anything. These are the user's changes |
| Embed metadata (menu, `calibredb embed_metadata`) | `content.opf` and the cover (tried) |
| An add-on that changes files when they are added | Whatever it does. The stored file then differs from the sent one at once (tried) |

**In a copy it hands out** Calibre writes the details of the record at that moment into the book, for EPUB, MOBI, AZW3 and PDF (source: `srv/content.py:311`). This holds for the Content Server's page and OPDS, which use the same address, for "Save to disk" and for `calibredb export` without `--dont-update-metadata`.

- Only `content.opf` and the cover differ from the stored file; the chapters are the same byte for byte (tried).
- **Two downloads of an unchanged record are identical**, also after a restart of the server (tried on all versions).
- **Every change of a detail that Calibre writes into the book gives a different file**, though the text is the same: title, tag, rating, comments, publisher (tried). So does every new chapter. Sending the same EPUB again does not (tried).
- The fingerprint of a download is therefore never that of BookWeave's file. What stays the same in all copies is the book's own `dc:identifier`, `urn:bookweave:SITE:ID` (tried).
- From 9.18 the server can also keep reading positions for KOReader. It remembers the fingerprints of copies it has handed out, so that several versions of a book count as one (doc: `server.rst`, "Syncing reading progress with KOReader"; source: `srv/kosync.py`). What reading programs do themselves is a study of its own.

### Comparing files

BookWeave stores two fingerprints of the file as it lies in the library after writing, and before each call those of the file it is about to send:

- **Whole file** (SHA-256): the usual case, one comparison. When size and time of the file are unchanged, it need not be read.
- **Content:** over the names and contents of all entries of the ZIP, in order of names, without `META-INF/calibre_bookmarks.txt`. If only the first differs, just the viewer or a packing has touched it, and the file may be replaced.

When the file in the library has none of the known fingerprints:

- A call was under way and the file is no readable ZIP: a half-written book. BookWeave writes it again.
- It differs right after a successful call, but is still this work with all its chapters: an add-on has changed it. BookWeave takes over the fingerprints of the stored file.
- Otherwise the user has changed the book: [decision 4](#decisions-for-the-owner).

When it has the fingerprint of the file that was to be sent, an interrupted call had succeeded.

## Checks

| When | Check | Proves | Does not prove |
| --- | --- | --- | --- |
| Before | `metadata.db` exists, is on this computer, `library_id` is the known one | The right library | That no other computer has it open |
| Before | Number and `uuid` of the record belong together | The right record | |
| Before | Stored file has the known fingerprint | The user has not changed the book | Why it differs |
| Before | The new EPUB passes `book::check` | A sound book. Calibre does not check it | |
| Before | Version of `calibredb`, `user_version` of the library | A version that was tried | |
| Not possible before | Is Calibre open? Is the folder writable? | | The attempt itself tells it, without damage |
| After | Exit code, and for adding the line `Added book ids:` | The command has run | What was stored |
| After | The stored file has the fingerprint of the sent one, or an add-on [has changed it](#comparing-files) | This book is in the library | |
| After | Exactly one record has the identifier `bookweave` of this work, and it is the linked one | No duplicate | That the user has no other copy without it |
| Once a day, and before an update | Library there, record there, file unchanged | The link holds | |

That replacing leaves the user's fields alone is proved by the [tests](#tests) for a version of Calibre, not again at each update.

- **BookWeave repairs itself:** the new ID of a restored library; a missing EPUB in a linked record, a half-written one, an interrupted adding.
- **It asks:** a book changed by the user, a record it might take over, a library that is not where it was, with the new place as a suggestion.
- **It only reports:** a deleted record, a refused password, a book that waits.

## Failures and safety

| Failure | What Calibre does | What BookWeave does |
| --- | --- | --- |
| Interrupted while replacing | From 9.17 the old book stays whole; a leftover `.calibre-format-…` remains. Up to 9.16 half a book is left (tried) | Its own book is whole. Next time the fingerprint shows it, and it writes again |
| Library database locked by another program | 9.21 and 8.16.2 crash without a message; 6.29 waits 14 seconds and says "database is locked" (tried). Nothing is written | Takes any exit code other than 0 as a failure, tries later |
| Book open in another program, Windows | 9.21 refuses with "Access is denied", the old book stays; older ones write (tried) | Tries later |
| Library not writable | Every command fails with `PermissionError`, also `list` (tried on macOS) | Tells the user |
| The user starts Calibre in between | Calibre says it cannot start (tried) | One call at a time. The time limit is some minutes, because stopping a call can interrupt it while it writes |
| Wrong library ID, password, or right | "Not Found", a message about the password, "Forbidden"; exit code 1 (tried) | Stops using the server until the user has looked; the wait for closing goes on |

- **After every call BookWeave looks at the library, not at the message.** Texts are translated into the user's language (tried); `CALIBRE_OVERRIDE_LANG=en` gives English. Upgrade notes stand in the same output **after** the JSON (tried).
- **Arguments:** only numbers, BookWeave's own file names `SITE.ID.epub` and the path of the library. No title, no search text from outside. The command comes first, then the options: `calibredb` takes the first word that is a command name as the command (source). No shell in between.
- **Password of the server:** in a file of the data folder that only the user can read, like `server.json`; given as `--password <f:PATH>`, never as an argument, which other programs can see (tried; from 3.0). Not in logs, not in answers of the API. Calibre itself keeps the accounts' passwords readable in `server-users.sqlite` (source). [Decision 6](#decisions-for-the-owner).
- **Address of the server:** only this computer, `127.0.0.1`. Port and `url_prefix` are in Calibre's `server-config.txt`. With a certificate, or when the server does not listen on this address, the book waits.
- **Library on the server:** `/ajax/library-info` gives ID and folder name of each. A copy has the same record IDs, and nothing on the server tells it from the original. So BookWeave uses the server only when `library_usage_stats` lists exactly its own path and no other folder of that name (the window's server takes its libraries from there; source: `srv/library_broker.py:197`), one offered library has the name, and the `uuid` of a record fits. Otherwise, and whenever a `calibre-server` runs without the window, it waits until the folder is free.
- **What the user reads** says what happened to the book, what to do, and that the book is safe in BookWeave. Examples: "Calibre is open. The book is ready and goes into the library when you close Calibre." "Calibre cannot find the library. Is the drive connected?" "This book was changed in Calibre. Replace it with the new version?" Calibre's own output is kept for "Details".

## Versions of Calibre

| Behaviour | Since |
| --- | --- |
| Lock, `calibredb` through the server, `<f:PATH>`, `--for-machine`, `--identifier`, `--dont-replace` | 3.0 (2017) or earlier |
| `--timeout`, `--automerge` | Between 5.0 and 5.44 (2022) |
| Old book stays whole when replacing is interrupted | 9.17 (23 October 2026) |
| Positions for KOReader on the server | 9.18 |
| Database version 26 / 27 / 28 | 6.29 to 8.16 / 9.0 to 9.15 / 9.16 |

All source; the interruption and the database versions 26 and 28 also tried. **BookWeave supports 6.29 and later**, the oldest that was tried, and advises an update below 9.17.

**Opening with a newer Calibre changes the library:** every program of Calibre, also `calibredb list`, upgrades the database at the first opening without asking. Opening again with the same version changes nothing (tried). 8.16.2 could still list, add and replace in a library upgraded by 9.21 (tried), but that is not promised anywhere. BookWeave uses the user's own installation, so it causes no upgrade that Calibre's window would not make as well. It must not bring its own `calibredb`.

## Tests

- **Ordinary tests** (`cargo test`) use a stand-in for `calibredb` that gives the answers recorded in the trial. No Calibre, no network.
- **With a real Calibre on GitHub:** its installers, macOS and Windows, the newest and the oldest supported version. New library, own `CALIBRE_CONFIG_DIRECTORY`, invented books. The window and its server can be opened there too (tried). A job took two to four minutes.
- They cover: adding, replacing with a comparison of all tables, refusal while Calibre is open, the way through the server, two libraries of one name, moving, copying, restoring, a second download, a killed call.
- **By hand, by the owner:** the own library, files that are only in the cloud, macOS asking for permission, a network drive, portable Calibre.

## Docker

Not part of the plan. In a container, `calibredb` would not see the lock of a Calibre outside, so writing to a mounted library would be unsafe. Only the Content Server with an account would be left, and the container would have to bring a `calibredb`.

## Decisions for the owner

| | Question | Recommended | Instead possible |
| --- | --- | --- | --- |
| 1 | Calibre is open, and there are new chapters. What then? | The book waits until Calibre is closed; nothing has to be set up. Soon after, as an offer: those who want it allow BookWeave in Calibre's settings to write at once, with a name and a password of its own | Only waiting. Or an add-on inside Calibre: no password, but one more thing to install and update, and much more work for us |
| 2 | One library or several? | One for all works, chosen once. After a change, new works go to the new one, the others stay | A choice for every work: useful with separate libraries, but one more question each time. Can be added later without converting anything |
| 3 | When does a book go into Calibre? | By itself as soon as BookWeave has built it, for all works, once the user has switched Calibre on. If a similar book is there already, BookWeave asks | The first time by a button at each work, then by itself. Or always by a button |
| 4 | The user has changed the text of the book in Calibre, and an update would overwrite that | Ask: replace or keep. Before replacing, BookWeave puts a copy of the changed book aside. Title, tags and other details are never touched anyway | Always replace, also with a copy put aside. Or never replace, only report |
| 5 | The user has deleted the book in Calibre | It stays deleted; BookWeave says so and offers "Add again" | Add it again with the next chapter |
| 6 | Where is the password for Calibre's server kept? | In BookWeave's data folder, readable only for the user's account. Calibre itself keeps it no better | In the password store of the system: safer, but without a paid signature macOS may ask after every update (assumed) |
| 7 | The library is in a cloud folder or on a network drive | Allow it, warn once, never write while the library is still loading | Refuse such libraries: safer, but shuts out people whose Calibre works there every day |

## Plan

In this order; each block can be copied into the form for issues. Numbers in "Blocked by" are places in this list. Decisions 1 to 5 and 7 are needed before number 2, decision 6 before number 8. After number 7 the feature is ready for a beta; 8 and 9 make it comfortable.

**1. Test with a real Calibre on GitHub** (`area:dev`). The user sees: nothing.
```markdown
### Goal
Every later change of the Calibre part is tried with a real Calibre before a merge, without coming near the owner's one.
### Components
`.github/workflows/calibre.yml`, `tests/calibre.rs`, `docs/`
### Acceptance criteria
AC1. The workflow starts for pull requests that change the Calibre part or itself, by hand, and once a week with the newest version of Calibre.
AC2. It runs on macOS and Windows with 9.21.0 and with the oldest supported version. The installers come from Calibre's site, are checked by a SHA-256 in the workflow, and are cached.
AC3. The tests use a new library, settings folder and cache folder and books from BookWeave's own writer. They stop unless they run on GitHub; the reason is in `docs/pitfalls.md`.
AC4. First tests: adding fills the fields and the identifier; replacing leaves all tables but the known ones; a running server refuses `calibredb` on a folder; two downloads are identical.
AC5. `docs/workflow.md` says when this check has to be green.
### Blocked by
none
### Sources
`docs/calibre.md`; the scripts of the trial at commit 70b212e
```
**2. Find Calibre and its libraries** (`area:library`). The user sees: nothing yet; the API answers.
```markdown
### Goal
BookWeave knows which Calibre and which libraries there are, and remembers the one the user has chosen.
### Components
`src/calibre/` (new), `src/store/`, `src/server/` with `docs/api.md`
### Acceptance criteria
AC1. Finds the programs on macOS and Windows as in `docs/calibre.md`, also portable, or takes the place the user names, and tells the version. Versions below 6.29 are refused with a message.
AC2. Lists the libraries from Calibre's settings with name, path and number of books, the one opened last first. The user can name another folder.
AC3. The choice is stored with the ID and path of the library as a new step of the schema; data of the previous version stay.
AC4. Nothing is created or changed: a folder without `metadata.db` is refused, and a test compares all files of settings and library before and after.
AC5. A `metadata.db` that is only in the cloud is not opened. Cloud and network folders are marked, so that the page can warn.
AC6. Moved, renamed, copied and restored libraries and a disconnected drive lead to the results in the table of `docs/calibre.md`; BookWeave never goes over to a new path without a question.
AC7. Without Calibre everything else works as before.
### Blocked by
1
```
**3. Add a book to Calibre** (`area:library`). The user sees: nothing yet; by the API a book appears in Calibre.
```markdown
### Goal
A work gets exactly one record in the chosen library, and BookWeave knows it from then on.
### Components
`src/calibre/`, `src/store/`, `src/server/` with `docs/api.md`
### Acceptance criteria
AC1. Adds the finished book with `calibredb` and stores library, record, both fingerprints and calls under way as a new step of the schema.
AC2. Checks before and after as in `docs/calibre.md`; success is reported only when the stored file is the one that was sent, or was changed by an add-on and is still this work.
AC3. Interrupted at any point, a second attempt makes no second record. A record with BookWeave's identifier whose file is not the one that was sent is never linked or replaced silently.
AC4. One call at a time, with a time limit. Refused because Calibre is open is an answer of its own, not an error.
AC5. No title or other text from a site is an argument. Messages to the user are in Russian and English; Calibre's output is in the details.
AC6. Works with a real Calibre in the workflow, also with spaces, Cyrillic letters and `#` in the library's path.
### Blocked by
2
```
**4. Replace the book in its record** (`area:library`). The user sees: nothing yet; by the API the record gets the new chapters.
```markdown
### Goal
An update replaces only the EPUB of the linked record.
### Components
`src/calibre/`, `src/store/`, `src/server/` with `docs/api.md`
### Acceptance criteria
AC1. Replaces the EPUB only when library, record number and `uuid` fit; fields, cover, other formats, positions and highlights stay (test with a real Calibre over all tables).
AC2. A file in which only `META-INF/calibre_bookmarks.txt` is new counts as unchanged. For a changed book BookWeave does what decision 4 says, and first stores a copy of it, which the API lists, gives out and deletes at the user's wish.
AC3. A deleted record is reported and treated as decision 5 says; one taken back from Calibre's trash is recognised.
AC4. After an interruption at any point the next attempt ends with the right book, also when Calibre left half a file or had finished. A file changed by an add-on of the user is recognised as such.
AC5. The same book is not sent twice.
### Blocked by
3
```
**5. Let books wait while Calibre is open** (`area:library`). The user sees: nothing yet; closes Calibre, and the book is there a few minutes later.
```markdown
### Goal
New books and chapters reach Calibre without the user thinking of the right moment.
### Components
`src/calibre/`, `src/store/`, `src/server/` with `docs/api.md`
### Acceptance criteria
AC1. When a book is built, it goes to Calibre as decision 3 says. If Calibre is open or the library cannot be reached, it waits, also over a restart of BookWeave.
AC2. BookWeave tries again every few minutes only while something waits; "Try now" is a call of the API. Only the newest state of a work is written.
AC3. Loading works, building books and the page never wait for Calibre.
AC4. The API tells for each work: in Calibre, waiting and why, question, failed; and how many wait.
### Blocked by
4
```
**6. Find the book the user already has** (`area:library`). The user sees: nothing yet; the API asks.
```markdown
### Goal
Someone who already has a work in Calibre gets no second record.
### Components
`src/calibre/`, `src/server/` with `docs/api.md`
### Acceptance criteria
AC1. Before the first adding BookWeave looks by its identifier, by the address of the work in `url` and `uri` (also as FanFicFare writes it), then by title and author.
AC2. The API gives title, author, formats and path of the record, and which chapters the new book lacks if the old one is BookWeave's, and waits for the answer: use it, or add a new one.
AC3. "Use it" stores a copy of the old EPUB as in number 4, replaces it and changes no field.
AC4. The user can undo a link. The record in Calibre stays.
### Blocked by
4
```
**7. The page: Calibre** (`area:ui`). The user sees: chooses the library, and each work shows whether it is in Calibre.
```markdown
### Goal
The whole connection to Calibre can be used on the page.
### Components
`web/`, `README.md`
### Acceptance criteria
AC1. In the settings: Calibre found or not, choice of the library with name and path, naming another folder, switching off. A cloud or network folder gives the warning once.
AC2. At each work: in Calibre, waiting, question or failed, with one button for what can be done. Waiting books are counted in one line with "Try now".
AC3. The questions of numbers 4 and 6 can be answered; before replacing, the page says what the new book lacks. Copies of replaced books can be downloaded and deleted.
AC4. Russian and English, 44 px, names for screen readers, phone and desktop widths, as in `AGENTS.md`.
AC5. The README describes the connection in both languages.

Owner checks: the own library, macOS asking for permission, a library in the cloud
### Blocked by
4, 5, 6
```
**8. Write while Calibre is open** (`area:library`). The user sees: with an account of its own for BookWeave, new chapters are in the open Calibre at once.
```markdown
### Goal
Those who keep Calibre open need not close it.
### Components
`src/calibre/`, `src/server/` with `docs/api.md`, `web/`
### Acceptance criteria
AC1. The page explains in a few steps how to add an account in Calibre that is limited to the chosen library, takes name and password, and tests them: wrong, may only read, library not allowed, limited to certain books, ready.
AC2. The password is kept as decision 6 says, passed as `<f:PATH>`, and appears in no log, answer or list of processes. It can be removed.
AC3. Only a server on this computer. The library is recognised by its path in Calibre's list, its name and the `uuid` of a record; when anything does not fit, the book waits. Tested with a copy beside the original, with only the copy in the list, and with a separate `calibre-server` that offers the copy.
AC4. Closed: the folder. Open: the server. If the server refuses, the book waits. All checks as before.
AC5. Tests with the real window and server on GitHub, also with two libraries of one name.
### Blocked by
7
```
**9. Check the connection from time to time** (`area:library`). The user sees: is told when a book was deleted or changed in Calibre or the library has moved.
```markdown
### Goal
The state shown for each work is true, also after the user has worked in Calibre.
### Components
`src/calibre/`, `src/server/` with `docs/api.md`, `web/`
### Acceptance criteria
AC1. Once a day and on request BookWeave checks library, records and files by reading only, also while Calibre is open. It never starts a program of Calibre for this and loads no file from the cloud.
AC2. It repairs, asks or reports as `docs/calibre.md` lists it. A library that cannot be reached is not a deleted one.
AC3. A record moved to another known library is found by its `uuid` and offered.
AC4. 1,000 linked works are checked in a few seconds; unchanged files are not read again.
### Blocked by
7
```

## What was tried

All on GitHub's machines on 30 December 2026, with books from BookWeave's own writer: [the scripts](https://github.com/Simarglok/BookWeave/tree/70b212e1869974ee302cec42172da8928967fe06/trial) at commit `70b212e`, runs [52733407280](https://github.com/Simarglok/BookWeave/actions/runs/52733407280), [52736994673](https://github.com/Simarglok/BookWeave/actions/runs/52736994673) and, for the limited accounts, [52737725793](https://github.com/Simarglok/BookWeave/actions/runs/52737725793) at `2e3f0d8`. GitHub keeps the logs for 90 days.

**Not tried:** files that are only in the cloud, network drives, macOS asking for permission, two computers with one library, Calibre on Windows for ARM, macOS with versions before 8.16.2, large libraries, the add-on. With 9.21.0 only: the trash, renaming and moving, the viewer's file, accounts in the open window, limited accounts, starting Calibre while `calibredb` works.
