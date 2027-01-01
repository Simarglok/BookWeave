# API of the local server

BookWeave answers on this computer only, usually at `http://127.0.0.1:27483`; when that port is taken, at another. The code is in `src/server/`. The page itself, `GET /` with its files, is in `web/`, and the program holds it.

## Access

`server.json` in the data folder says where the running program is: `{"address": "http://127.0.0.1:27483", "token": "…"}`. The token is new at each start and opens everything: never show or log it.

- **Programs** send `Authorization: Bearer TOKEN` with each call.
- **Pages** of BookWeave use a cookie. The address that BookWeave opens in its window (or in the browser, when there can be no window), or prints with `--no-icon`, `http://127.0.0.1:27483/?token=TOKEN`, sets it. Never give it to another program as an argument: on macOS and Linux all users see it in the list of processes. A change with the cookie also needs the `Origin` that browsers send on their own.
- Another `Host` (also `localhost`), a foreign `Origin` or a request from a foreign page is refused with 403, a missing or old token with 401.

The page may load only its own files (Content-Security-Policy in `src/server/page.rs`); all other answers may load nothing.

Messages are in Russian or English: `?lang=ru` or `?lang=en`, else by `Accept-Language`, else English. A book is built with its headings in the language of the call that builds it.

## Calls

| Call | Does |
| --- | --- |
| `GET /api/status` | `{"name": "BookWeave", "version": …}` |
| `GET /api/works` | `{"works": [WORK, …], "links": […], "site": …, "loads_adult": …}`, works by title. For the last three see [below](#works-on-their-sites) |
| `POST /api/files` | Adds or updates a work from AO3's HTML download. The body is the file itself, at most 50 MB |
| `GET /api/works/SITE/ID/book` | The EPUB, with a readable file name. 404 `no_book` when there is none. The header `BookWeave-State` says which saved state the book holds; an outdated book has none |
| `POST /api/works/SITE/ID/downloaded?state=STATE` | The user has the book with this `BookWeave-State`: `news` becomes empty, unless the work has been saved again since. `{"work": WORK}` |
| `POST /api/works/SITE/ID/save` | Saves the EPUB into the system's folder for downloads, under a name that nothing has there yet, and empties `news` like `downloaded` unless the book is outdated. 500 `not_saved` with the reason. For the window, whose web view does not save files itself |
| `POST /api/works/SITE/ID/show` | Shows the file that `save` wrote last, in the Finder or the File Explorer. 404 `no_file` when it is gone. It may have been saved before BookWeave was started anew |
| `POST /api/window` | Brings the window to the front, or opens it. A second start of BookWeave calls it |
| `GET /api/update` | Whether there is a newer BookWeave: see [below](#a-newer-bookweave) |
| `POST /api/update` | Downloads it and lets it take the place of this one. 202 with the state. Only at the user's wish: the program ends and starts again |
| `DELETE /api/update` | Stops that, as long as the state is not `restarting`, or takes note of `failed` |
| `POST /api/works/SITE/ID/book` | Builds the book anew from what is saved: `{"work": WORK}` |
| `DELETE /api/works/SITE/ID` | Removes the work for good: all its chapters with their earlier texts, also those gone from the site, its book, its following and its order. Ask the user first; there is no way back. Copies of the database in `backups/` from before an update keep its texts, but not its pictures. `{"removed": true}`. Added again, it is a new work |

The calls about covers are [below](#covers).

The calls `save`, `show`, `window` and `notifications/settings`, and `POST` and `DELETE` of `update`, need the program with the icon. With `--no-icon` and on Linux they answer 404 `no_window`.

In the last moment before a restart all calls that change something answer 503 `updating`.

**WORK:** `site`, `id`, `title`, `authors`, `status` (`unknown`, `in-progress`, `complete`, `on-hold`), `updated` (the site's date, may be empty), `chapters` (all in the book), `removed_chapters` (those of them that are gone from the site), `saved` (UTC; a new choice of the cover and pictures that have come into the book move it too), `news`, `book`, `file`, [`cover`](#covers), [`pictures`](#pictures-of-the-text) and [`follow`](#works-on-their-sites).

`news` is what is new since the user last had the book: `added`, `corrected` (not those that are also in `added`), `removed` and `returned`, lists as in the answer to a file below. Several files add up; a chapter that went and came back is in neither of the last two. When all chapters are in `added`, the book was never downloaded. The server clears `news` only by the call `downloaded`, because an answer that was sent may still get lost: call it when the whole book is there.

`file` says what has become of the file that `save` wrote last: `there`, `gone` (moved, renamed or deleted), or null when there is none. It lacks what is in `news`; as there, other details of the work, such as its status or summary, do not count as a change. A new cover does, `cover.changed`, and so do pictures that came later, `pictures.changed`. When `downloaded` empties `news`, the reader has a newer book by another way: `file` becomes null.

| `book.state` | Meaning |
| --- | --- |
| `ready` | The book holds what is saved |
| `waiting` | The new book is built, but the old one is open in another program. BookWeave tries again at each list, download and start; a download already gives the new one |
| `outdated`, `missing` | The last building failed or was interrupted: build it |
| `unreadable` | The disk refuses |

`book.message`, if there, says more to the user.

**The answer to a file:** `work`, `new_work`, and the lists `added`, `corrected`, `removed` (kept in the book) and `returned`, each of `{"number": place in the book, "title": …}`. If AO3 has lost e-mail addresses in the text, there is also `damaged` with `message`, `details` (true: in the title, summary or notes) and `chapters`. The work is saved also when `book.state` is not `ready`.

## Works on their sites

A call never waits for a site, whose answer can take hours. It takes the order and answers 202 with `{"follow": FOLLOW}`; `GET /api/works` tells later what has become of it. It asks the site for nothing, so it may be repeated, but every few seconds is enough. Which call leads to which request: [Following works](following.md#when-requests-are-made).

| Call | Does |
| --- | --- |
| `POST /api/links` | The body is a link to a work, as text. Follows the work, and loads it if it is not saved yet. `{"site", "id", "saved", "known", "follow"}`; `known`: it was in the list already, nothing has changed. BookWeave does not open the link, it only reads the ID in it |
| `POST /api/works/SITE/ID/load` | "Update": loads the whole work, saves it, builds the book |
| `POST /api/works/SITE/ID/check` | Looks for changes, loads no text. Does nothing for a work that is not saved yet: load it |
| `POST /api/works/SITE/ID/follow`, `DELETE …/follow` | Starts and stops checking from time to time. Stopping also drops an order that waits; everything saved stays |
| `GET /api/works/SITE/ID/question` | When `follow.question` is true: `title` and `chapters` as in `unclear_chapters` below |
| `POST /api/works/SITE/ID/question?chapter=3:17&chapter=4:new` | Answers it, saves the loaded work and builds the book. 200 with `follow`. With an empty `chapters` the answer has no parameters |
| `GET /api/settings` | `{"loads_adult": false, "pictures": true, "notifications": {"on": true, "system": "allowed"}}`. `on` is the choice of the user, `system` says whether the system shows them: `allowed`, `denied`, `unasked` (macOS has not asked yet), `impossible`. `notifications` is null without the icon |
| `POST /api/settings?notifications=yes` (or `no`) | Whether new chapters are [announced](notifications.md). With `yes` macOS asks the user if it has not done so yet. The answer is that of `GET` |
| `POST /api/settings?pictures=yes` (or `no`) | Whether [pictures](pictures.md) are loaded from the sites they are on, for texts and covers. At first yes. Those that are there stay |
| `POST /api/settings?language=ru` (or `en`) | The language of notifications. The page says which one it has |
| `POST /api/notifications/settings` | Opens the settings of the system for notifications |
| `POST /api/settings?adult=yes` (or `no`) | Whether to confirm to AO3 that the user is willing to see works for adults. Ask the user first. `&load=SITE/ID` also loads the work that asked |

**FOLLOW:** `followed`, `wanted` (the order that waits or runs: `load`, `check` or null), `question`, and when something is known of the work on its site:

- `next`: not before this time comes the next attempt or check; null: as soon as the site lets us, or never. `checked`: the last answer. `compared`: since then the saved texts are known to be those of the site; null: they came by file.
- `found`: what the site has and the book lacks, not loaded yet: the numbers `new`, `gone`, `returned`, and `possible_correction`. With `corrections_unseen` the site does not show whether there is a correction.
- `problem`, if the last attempt brought nothing: `code`, `message`, `of_the_site` (true: the reason is the site or the way to it, not the work).
- `damaged`, if AO3 has lost e-mail addresses: `details` (in the title, summary or notes) and the numbers of `chapters`.

**`links`** are works that are not loaded yet: `site`, `id`, `follow`, no title.

**`site`** holds for all works: `state` (`free`, `busy`, `day_full`, `given_up`, `stopped`), `until` (the next attempt) and a `message` when there is something to tell, also when the last request found no connection.

## Covers

A book has the cover that BookWeave draws until the user chooses a picture of the author. The [pictures](pictures.md) are loaded in the background; no call waits for them.

| Call | Does |
| --- | --- |
| `GET /api/works/SITE/ID/covers` | `title`, `chosen` (the key of a picture, null: the drawn cover), `bare` (true: the book was built before books had covers and has none yet; any choice builds it) and `pictures`, each with `key`, `about` (the author's description, may be empty) and `new`. 404 `no_cover` when the work never had one |
| `GET /api/works/SITE/ID/covers/KEY` (or `drawn`) | The cover as it is, or would be, in the book: JPEG or PNG |
| `POST /api/works/SITE/ID/covers?cover=KEY` (or `drawn`) | Keeps the choice and builds the book: `{"work": WORK}`. 404 `no_cover` when the picture is gone by now |
| `POST /api/works/SITE/ID/covers/seen?cover=KEY&cover=KEY` | The user has seen these pictures. `offer` is no longer `ask`, and no longer `new` unless another picture has come meanwhile |
| `POST /api/covers/asked` | The question comes up by itself now: all works with `ask` become `new`, so that none asks a second time |

`cover` of a WORK: `loading` (pictures are on their way), `changed` (another cover since the user last had the book) and `offer`:

| `offer` | Meaning |
| --- | --- |
| null | There is nothing to choose from |
| `ask` | There are pictures, and the user has not been asked yet |
| `new` | The author has put another picture there since |
| `there` | The choice is open at any time |

## Pictures of the text

They are [loaded](pictures.md) in the background like those for covers, and when they have come, BookWeave builds the book anew by itself. `pictures` of a WORK:

- `loading`: some are on their way, or the book is about to get them. Ask for the list again in some seconds.
- `missing`: so many could not be loaded. The book has their description and a link. They are tried again, at the latest with the next update.
- `left_out`: so many are beyond the limits for one work.
- `changed`: the book has pictures that the one the user last had lacks. This is never in `news`.

## A newer BookWeave

`GET /api/update` answers `{"state": …}`:

| `state` | Meaning |
| --- | --- |
| `asking` | GitHub has not answered yet for the first time |
| `none` | There is none, or BookWeave runs without its icon and does not look |
| `available` | There is one. Nothing has been downloaded |
| `loading` | With `percent` |
| `preparing`, `waiting`, `restarting` | It is checked; what has begun comes to its end; the program ends and starts again at another address |
| `failed` | `message` says why. `by_hand`: trying again is of no use, the user has to replace the program. `lost`: the old one could not be put back in its place either |

From `available` on there are also `version`, `label` (the version as people read it) and `page` (the release on GitHub). How it works: [releases](releases.md#updating).

## Errors

`{"error": {"code": …, "message": …}}`. The code is for programs and stays, the message is for the user. Titles, names and texts in answers are plain text from the site: never put them into a page as HTML.

A link that leads to no work gives 422 `unusable_link`, a work that BookWeave does not have 404 `no_work`, an answer without a question 404 `no_question`.

Two errors of `POST /api/files` ask for a decision. Nothing has been saved; send the same file again with the answer in the address.

- **409 `unclear_chapters`:** it is [not clear](chapters.md) which saved chapters these are. `chapters` lists them with `number` (place in the file), `title`, `begins` and `candidates`; each candidate has `key`, `number`, `title`, `begins` and `removed`. Answer for every chapter: `?chapter=3:17` (chapter 3 of the file is the saved one with the key 17) or `?chapter=3:new`, joined by `&`. After a lost answer the same call may be repeated.
- **409 `older_file`:** the saved state of the work (`title`) is newer (`saved`) than the file (`file`). `?older=yes` takes the file all the same. A saved date that does not exist, or that had not come when the work was saved, does not count.
