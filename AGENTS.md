# Instructions for agents

BookWeave is an application for macOS and Windows that follows serialized fiction and builds one up-to-date EPUB per work. The first sites are the Archive of Our Own (AO3) and Ficbook. See [README.md](README.md) for the plan.

Its readers read a lot and are not at home with computers. Measure every screen and every text for them by someone who does not know what an EPUB or a server is, not by the owner or yourself ([decision](docs/decisions.md)).

- Talk to the owner in Russian. Everything in the repository is in English, except texts for users, which are also in Russian.
- How a task runs from issue to merge: [docs/workflow.md](docs/workflow.md). Steps: the skills `/task-start` and `/task-finish`; without skills, read their files in `.claude/skills/`.
- What the owner has decided: [docs/decisions.md](docs/decisions.md). Mistakes not to repeat: [docs/pitfalls.md](docs/pitfalls.md).
- Betas and stable releases: [docs/releases.md](docs/releases.md).

The rules come from [BookSplice](https://github.com/Simarglok/BookSplice/blob/main/AGENTS.md) and arcanum-steamwoven, but this repository has its own: packages, paths and branches of the other projects do not apply here.

Parts marked *planned* do not exist yet. Whoever builds one updates the page in the same pull request.

## Who decides

| What | Who |
| --- | --- |
| Merging into `main` | Agent, after an independent review and green checks |
| Publishing a beta | Agent, when it is ready |
| Publishing a stable release | Owner, each time anew. A finished beta or an earlier approval is not permission |
| Installing, updating or restarting the owner's own BookWeave, or connecting it to the real Calibre library | Owner |
| Replacing a [decision](docs/decisions.md), a look with a choice, deleting data | Owner |
| Technical choices inside a task | Agent; the coordinator when a worker is in doubt |

## Working rules

- Work starts when the owner asks for it. An open issue is not permission.
- The session the owner starts is the coordinator, unless the owner gives it a task to do itself. The coordinator starts workers and writes no product code. A worker does one issue and stops.
- Work only in your own worktree, on a branch `feature/N-slug` from a fresh `origin/main` ([releases](docs/releases.md#stable) have one exception). The main checkout `~/Git/BookWeave` stays clean.
- Every change goes through a pull request with `Closes #N`. Before it is opened, an agent that did not write the change reviews it.
- Merge with a merge commit (`gh pr merge --merge`), only when the checks of exactly that commit are green ([one exception for macOS](docs/workflow.md#when-github-has-no-mac)). Never force-push, never push to `main`.
- A real defect found on the way becomes an issue at once. Do not repair it in passing.
- A check that could not run is a failed check. Say so in the report, together with what was not verified.
- After merging, delete your own branch. Leave other agents' branches and worktrees alone.

## Stack

- One Rust program, edition 2021, the same compiler as BookSplice (1.94.0, set in `.github/workflows/checks.yml`).
- The program is a local server with an [API](docs/api.md) (`src/server/`, axum); one per data folder. It also provides the web interface: plain HTML, CSS and JavaScript in `web/`, held in the program, without a framework or a build step.
- While it runs, the server [checks followed works](docs/following.md) (`src/follow/`).
- On macOS and Windows the program shows an icon in the menu bar or beside the clock (`src/tray/`) and the page in a window of its own, in the web view of the system (wry: WKWebView, WebView2). The window exists only while it is open; closing it leaves the icon. Where there can be no window, the page opens in the user's browser. With `--no-icon`, and always on Linux, it runs in the terminal (`src/terminal.rs`). Tests start it only with `--no-icon`. "Start with the computer" (`src/tray/startup.rs`) is a setting of the system, and the program keeps no copy of it. Tests never change it, and never open the window; [the packaging on GitHub](docs/releases.md#packages) does.
- It tells of new chapters with a [notification of the system](docs/notifications.md) and a dot on the icon (`src/tray/notice.rs`). Tests show none; [the packaging on GitHub](docs/releases.md#packages) does.
- The program looks for newer releases on GitHub and [replaces itself](docs/releases.md#updating) at the press of a button (`src/update/`). Besides the sites and the [pictures of the authors](docs/pictures.md) this is the only address that it calls. Only with the icon, so tests never do.
- `tools/package.py` makes the disk image for macOS and the ZIP file for Windows ([packages](docs/releases.md#packages)). *Planned:* a CLI and an MCP server. A Docker image is a later plan.
- Look in BookSplice before writing something new: `src/pack.rs` (new EPUB), `src/epub.rs` (read, edit, verify), `src/check.rs` (EPUB check), `src/html.rs` (messy HTML to XHTML), `src/webpage.rs` (AO3 details), `src/covers.rs`.
- The cover of a book is drawn by `src/book/cover/`, with our own code and two fonts (`tools/cover_fonts.py`). The same work has to give the same picture on every system and in every version. The user can choose a [picture of the author](docs/pictures.md) instead. The pictures of the text stand in the book at their place (`src/book/media.rs`).
- There is no shared library yet. Copy what is needed and name the source file and commit at the top of the copy. When the same code has to be fixed in both projects, propose moving it to BookCore. The owner decides that.
- Reading AO3 and Ficbook pages stays in BookWeave. Each site is its own module; the rest of the program does not know about its pages.
- Notices are in `notices/`: `ported-<name>.txt` for ported code, `font-<name>.txt` for a font, `<crate>.txt` for a crate that brings C code, `rust-<version>.txt` for the compiler. `tools/licences.py` adds them to the licence texts of all dependencies. It stops on a licence outside its list: a worker asks the coordinator before adding one.

## Checks

Before the review, and before every push after it:

1. `python3 -B tools/repo_check.py` (links in the documentation, source files, tests and scripts of at most 1000 lines)
2. `python3 -B tools/licences.py` (licences of the dependencies; writes their texts to `target/licences.txt`)
3. `cargo fmt --check`
4. `cargo clippy --all-targets --locked -- -D warnings`
5. `cargo test --locked`

For every pull request and for `main`, GitHub runs 1 to 3 once on Linux, and 4, 5 and a release build on Linux, Windows and macOS side by side: four checks, all of them needed for a merge, [except when GitHub has no Mac](docs/workflow.md#when-github-has-no-mac). A change of documentation alone needs only the first one on the Mac.

Tests never use the network. A live check of a site is separate, done by hand, with as few requests as possible.

## Sites

- Read a site's terms and `robots.txt` before writing or changing its module, and note the date and what applies in the module. If a planned feature conflicts with them, stop and ask the owner.
- Seen in `robots.txt` on 27 December 2026: AO3 disallows `/downloads/` and `/works?`; Ficbook disallows addresses with a query (`/*?*`, with a few exceptions) and `*download*`. AO3's terms generally allow programs that read, but not for commercial use or for an app that hosts its content (the Terms page itself was read only in AO3's published source). It serves programs from separate servers that are often overloaded and answer 429. Details: [AO3](docs/sites/ao3.md).
- Every request goes through the site's queue, `Queue` in `src/sites/`. Its rules and closed addresses are in the site's own module (`src/sites/ao3.rs`); no other code opens a connection to a site. The one exception to "only the sites" are pictures that authors keep elsewhere: `src/pictures/` alone loads them, never from a site of ours, within the [limits for addresses from outside](docs/pictures.md).
- One request at a time per site, with a pause between requests. Obey `Retry-After`. After 429, 503 or a block, wait longer each time and show the user that the site is busy.
- Never get around a captcha, a block, a paywall or a login. Signing in with the user's own account, at their wish, is not getting around a login, but for AO3 it waits for the owner's trial ([decision](docs/decisions.md)). Do not imitate a browser to hide what the program is. The name in the User-Agent carries no personal data.
- Download only what has changed. Keep the pages you need for development on disk instead of loading them again.
- A page that cannot be read is an error, not an empty chapter or a deleted work.

## Books and data

- One work is one book. Its key is the site and the work's ID there, never the title.
- Build a new EPUB beside the old one, verify it, then replace. If anything fails, the old book stays as it was.
- Never lose text that is already saved. If chapters disappear from the site, keep them and tell the user. The one exception: the user removes the whole work and confirms it (`src/store/remove.rs`).
- Change Calibre only through `calibredb` or its Content Server, never through `metadata.db`. Change only the records BookWeave has created or the user has linked.
- The owner's Calibre library is read-only for agents. Never start `calibredb` or `calibre-server` on the owner's Mac, not even with a test library: they take [the same lock](docs/calibre.md#one-lock-for-the-whole-user-account) as the owner's Calibre. Test on GitHub's machines with a new, empty library. How Calibre behaves and what is planned: [Calibre](docs/calibre.md).
- The database and the finished books are the business of `src/store/`; no other code opens them. A change of the tables is a new step at the end of `STEPS` in `src/store/schema.rs`; a released step never changes.
- Changes of the database keep existing data. Test them on a copy of data from the previous release.
- Checking subscriptions and building books must work without an AI agent.

## This repository is public

- No text of real works in the repository, tests, issues or pull requests. Write short invented pages that repeat the structure of the site.
- No passwords, cookies, addresses of the home network, or names of family members, their subscriptions or reading lists. Secrets come from the environment or from files outside git.

## UI/UX

- BookWeave shares the look of BookSplice. Its color is violet and its symbol an open book of interwoven threads.
- The interface is in Russian and English. It follows the system language, and the user can choose.
- Consult the `modern-web-guidance` plugin before changing HTML, CSS or browser JavaScript. Use `frontend-design` only for new screens or a redesign.
- Check changes with `chrome-devtools-mcp` at phone and desktop widths. If a plugin is not available, continue without it and say so in the report.
- On phones and tablets, buttons, fields, ticks and links are at least 44 px high. Controls have names for screen readers.
- Use plain words and no technical settings where the program can decide itself. Write the Russian as Russian, not as a translation.
- The help for readers is in `web/help-texts.js`. Whoever changes what it describes changes it in the same pull request.
- MCP answers are short: counts and samples first, long lists only on request.

## The owner's Mac

Agents work on the Mac on which the owner may also use BookWeave.

- Leave the owner's BookWeave alone: the application in `/Applications`, its data in `~/Library/Application Support/BookWeave`, its running process. The same goes for the login items and settings of the system.
- Start your own only with `BOOKWEAVE_DATA` set to a folder in `target/scratch`. Without it even `cargo run` opens the owner's books.
- Add `--no-icon`. To try the icon or the window, build an application with another bundle ID in `target/scratch` (`make_app` in `tools/package.py` takes the ID) and start the program inside it directly. With the same ID macOS takes it for the owner's.
- Stop only processes and containers you started yourself. The others belong to the owner or to other agents.

Paths as of 27 December 2026; check that one still exists before relying on it:

| What | Where |
| --- | --- |
| Main checkouts | `~/Git/BookWeave`, `~/Git/BookSplice` |
| Concept of the whole family of apps | `BookEcosystem.md` in the owner's private notes; linked as `Book-Library/` in the coordinator's workspace |
| Scratch files and test libraries | `target/scratch`, not in git |

- `target/`, `dist/` and `data/` are not in git. Removing a worktree deletes its copies for good.
- Before deleting files outside git, look inside, check that no settings or running program points at them, and ask the owner about anything that is not a build result.
