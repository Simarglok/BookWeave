# API of the local server

BookWeave answers on this computer only, usually at `http://127.0.0.1:27483`; when that port is taken, at another. The code is in `src/server/`. The page itself, `GET /` with its files, is in `web/`, and the program holds it.

## Access

`server.json` in the data folder says where the running program is: `{"address": "http://127.0.0.1:27483", "token": "…"}`. The token is new at each start and opens everything: never show or log it.

- **Programs** send `Authorization: Bearer TOKEN` with each call.
- **Pages** of BookWeave use a cookie. The address that BookWeave prints, `http://127.0.0.1:27483/?token=TOKEN`, sets it. A change with the cookie also needs the `Origin` that browsers send on their own.
- Another `Host` (also `localhost`), a foreign `Origin` or a request from a foreign page is refused with 403, a missing or old token with 401.

The page may load only its own files (Content-Security-Policy in `src/server/page.rs`); all other answers may load nothing.

Messages are in Russian or English: `?lang=ru` or `?lang=en`, else by `Accept-Language`, else English. A book is built with its headings in the language of the call that builds it.

## Calls

| Call | Does |
| --- | --- |
| `GET /api/status` | `{"name": "BookWeave", "version": …}` |
| `GET /api/works` | `{"works": [WORK, …]}`, by title |
| `POST /api/files` | Adds or updates a work from AO3's HTML download. The body is the file itself, at most 50 MB |
| `GET /api/works/SITE/ID/book` | The EPUB, with a readable file name. 404 `no_book` when there is none. The header `BookWeave-State` says which saved state the book holds; an outdated book has none |
| `POST /api/works/SITE/ID/downloaded?state=STATE` | The user has the book with this `BookWeave-State`: `news` becomes empty, unless the work has been saved again since. `{"work": WORK}` |
| `POST /api/works/SITE/ID/book` | Builds the book anew from what is saved: `{"work": WORK}` |

**WORK:** `site`, `id`, `title`, `authors`, `status` (`unknown`, `in-progress`, `complete`, `on-hold`), `updated` (the site's date, may be empty), `chapters` (all in the book), `removed_chapters` (those of them that are gone from the site), `saved` (UTC), `news` and `book`.

`news` is what is new since the user last had the book: `added`, `corrected` (not those that are also in `added`), `removed` and `returned`, lists as in the answer to a file below. Several files add up; a chapter that went and came back is in neither of the last two. When all chapters are in `added`, the book was never downloaded. The server clears `news` only by the call `downloaded`, because an answer that was sent may still get lost: call it when the whole book is there.

| `book.state` | Meaning |
| --- | --- |
| `ready` | The book holds what is saved |
| `waiting` | The new book is built, but the old one is open in another program. BookWeave tries again at each list, download and start; a download already gives the new one |
| `outdated`, `missing` | The last building failed or was interrupted: build it |
| `unreadable` | The disk refuses |

`book.message`, if there, says more to the user.

**The answer to a file:** `work`, `new_work`, and the lists `added`, `corrected`, `removed` (kept in the book) and `returned`, each of `{"number": place in the book, "title": …}`. If AO3 has lost e-mail addresses in the text, there is also `damaged` with `message`, `details` (true: in the title, summary or notes) and `chapters`. The work is saved also when `book.state` is not `ready`.

## Errors

`{"error": {"code": …, "message": …}}`. The code is for programs and stays, the message is for the user. Titles, names and texts in answers are plain text from the site: never put them into a page as HTML.

Two errors of `POST /api/files` ask for a decision. Nothing has been saved; send the same file again with the answer in the address.

- **409 `unclear_chapters`:** it is [not clear](chapters.md) which saved chapters these are. `chapters` lists them with `number` (place in the file), `title`, `begins` and `candidates`; each candidate has `key`, `number`, `title`, `begins` and `removed`. Answer for every chapter: `?chapter=3:17` (chapter 3 of the file is the saved one with the key 17) or `?chapter=3:new`, joined by `&`. After a lost answer the same call may be repeated.
- **409 `older_file`:** the saved state of the work (`title`) is newer (`saved`) than the file (`file`). `?older=yes` takes the file all the same. A saved date that does not exist, or that had not come when the work was saved, does not count.

## Later

The calls for following, checking and loading. What they need is there: [Following works](following.md). A call never waits for a site, whose answer can take hours: it takes the order, answers at once, and another call shows the state.
