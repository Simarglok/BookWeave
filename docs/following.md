# Following works

How `src/follow/` checks and loads works. There is one interface, `Follower`, in the server as `Shared::follower`. The [API](api.md#works-on-their-sites) and with it the page call it (`src/server/following.rs`). Without an order or a followed work, no request is sent to a site.

## The interface

No call waits for a site: it takes the order and returns. Ask for the state afterwards. The library is locked for a moment, so use a thread that may wait, as `with_library` does, and do not hold the library's lock while calling.

| Call | Does |
| --- | --- |
| `follow_link(text, lang)` | Follows the work of a link and gives its site and ID. A work that is not saved is loaded, a saved one only checked |
| `follow(site, id)`, `stop_following(site, id)` | For a saved work. Stopping drops an order that waits and deletes nothing |
| `remove(site, id)` | Deletes the work with all that is saved and known of it, after the user has confirmed it. A request that has not been sent is taken back; the answer to one that was sent is dropped |
| `check_now(site, id)` | Looks for changes, loads no text |
| `load(site, id, lang)` | Loads the whole work, saves it, builds the book |
| `works()`, `work(site, id)` | `Followed`: what is ordered, the next attempt, `found`, `problem`, `question`. Also works that are not saved yet, which `Library::works` does not have |
| `site()` with `site_message` | Whether AO3 can be asked now, and if not, when again. One line for all works, never an error of a work |
| `question(site, id)`, `answer(site, id, decisions, lang)` | [Which chapter is which](chapters.md), with the same `Decisions` as for a file |
| `loads_adult()`, `load_adult(yes)` | The one setting for works for adults, at first no |
| `on_news(tell)` | Who hears of new chapters that a check has found: [notifications](notifications.md) |
| `notifies()`, `notify(yes)`, `language()`, `speak(lang)` | Whether the user wants them, at first yes, and in which language |

- `found` is what the site has and the saved work lacks: `new`, `gone`, `returned` and `possible_correction`. The last is never called a correction before loading. `news` of the [API](api.md) says what was saved since the last download, by file or from the site.
- `compared` is empty when the saved texts came by file: only loading shows whether they are those of the site.
- `problem` has a `code`, a `message`, and `of_the_site()` for reasons that say nothing about the work, such as no connection.

## When requests are made

| What | When |
| --- | --- |
| Check of a followed work | A day after the last one, 30 days when it is finished, has vanished or is only for registered users. One request; two or more only when the ID of the last chapter is unknown or that chapter was deleted, at most five |
| Between two such checks | At least 20 minutes, over a restart too, the longest overdue first; the time of a removed work no longer counts, only the pace of the queue. So after days of absence they do not come at once, and at most 72 a day are begun |
| Loading | Only by order: one request, two for a work planned with one chapter, four if it grows in between |
| No check at all | Not followed, not saved yet, a question waits, or a work for adults without the setting. None is begun while the site is busy |
| After a lost connection, an error of the server or half a page | Again after 15 minutes, 1, 4, 12 and 24 hours; then an order is dropped and a check waits for its next day |

An order of the user goes before checks. The [pace](sites/ao3.md#pace) of the queue holds for all.

What a button of the page asks for, when AO3 lets it:

| Button | Requests |
| --- | --- |
| "Add" with a link | Loads the work, as above. A saved work that was not followed is checked instead when a check is due; one already in the list: none, unless it could not be loaded before |
| "Update", "Try again" | Loads the work |
| "Check now" | One check |
| "Follow" | A check, when one is due |
| "Allow…" for works for adults | Loads that work. All other followed works that were refused for this reason are loaded, if not saved yet, or checked |
| "Stop following", "Cancel", "Remove from the list", "Answer", "Download EPUB", "Build the book", adding a file, the settings without a new yes for adults | None. Stopping takes back a request that has not been sent. After an answer that came later than the next check, a followed work is due for one |

What a check finds is [announced](notifications.md) when the user has not asked for it.

The list the page asks for from time to time comes from the database, never from the site.

## In the background

The window may be closed, the program has to run. All waits look at the clock at least once a minute, so after sleep they go on within a minute. macOS may slow the timers of programs without an open window (App Nap): the program with the icon asks it not to, which does not keep the Mac awake (`src/tray/macos.rs`). A Mac or PC that sleeps checks nothing.

## Trying it without the site

`src/server/tests/by_hand.rs` runs the real server and page with an invented AO3: new chapters, a possible correction, a removed chapter, a question, works for adults and for registered users, a vanished work, a damaged page. Three of its works begin with invented pictures, for the choice of a cover, and two have some in the text, one of which cannot be loaded. It exists only in the tests, so the program itself cannot be started with it, and it can reach no site.

```sh
cargo test --locked --lib invented_site -- --ignored --nocapture
```

`BOOKWEAVE_SITE=busy`, `full` or `offline` before it chooses another state of the site.

## What is kept

- The table `follows` has one row for each work; `src/store/follow.rs` describes it. An order is deleted only together with its result or when its work is removed, so it goes on after a restart. A page that was on its way is asked for again.
- A loaded work with unclear chapters is kept whole in `waiting_works`. Any other saving of the work, such as a file, drops it: its question was about the chapters saved until then.
- The time stamp of the site is saved only together with the texts. A file removes it.
- If a result cannot be saved, the work is not asked for again before a new order or the next start.
- The state of the queue is in `sites/ao3.queue` in the data folder.
