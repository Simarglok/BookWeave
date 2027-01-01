# Archive of Our Own (AO3)

What BookWeave may and can read on `archiveofourown.org`. Studied on 27 December 2026 for [issue 3](https://github.com/Simarglok/BookWeave/issues/3).

**In short:** the rules allow the planned features for private use, except AO3's own download files. In practice AO3 sends programs to separate servers that are often overloaded: four of our six requests were refused. An update can take hours. The owner has decided [how to go on](#what-the-owner-decided).

How sure each statement is:

- **Seen:** an answer of the site itself on that day.
- **Code:** read in [otwarchive](https://github.com/otwcode/otwarchive/tree/25c4171765734d6e776096e65b449c69c39fdcd3), the published source of AO3, at commit `25c4171` of 21 December 2026. The site may run another version or other settings. File names below belong to this commit.
- **Saved:** seen in pages the owner saved in a browser on 29 December 2026, without signing in: [what they confirm](#what-the-saved-pages-confirm).
- **Assumed:** our conclusion, not tested.

## Rules

### robots.txt

Seen: <https://archiveofourown.org/robots.txt>, 27 December 2026. The part for all programs:

```text
User-agent:	*
Disallow: /works? # cruel but efficient
Disallow: /autocomplete/
Disallow: /downloads/
Disallow: /external_works/
# disallow indexing of search results
Disallow: /bookmarks/search?
Disallow: /people/search?
Disallow: /tags/search?
Disallow: /works/search?
```

- A rule covers addresses that begin with it. `/works?` is the filtered list of works; `/works/123?view_full_work=true` does not begin with it and is allowed.
- Googlebot has a stricter group that also excludes `/works/*?`. It does not apply to us, but shows that AO3 prefers fewer addresses with a query.
- `CCBot`, `GPTBot` and `ChatGPT-User` are shut out completely. `Crawl-delay: 30` is set only for `Slurp`; there is none for others.

### Terms of service

The TOS FAQ was read on the site on 27 December 2026, and its two quotes match word for word. The Terms page answered 429 (see [Pace](#pace)); its quotes are from the texts in otwarchive, which the site shows, read the same day at commit `25c4171` and marked there "Effective: November 19, 2024".

| Sentence | Where |
| --- | --- |
| "The use of bots or scraping for spam, commercial promotion, or other purposes that violate our policies is forbidden. This includes scraping AO3 for the purposes of obtaining material for commercial generative AI or creating an app that hosts or paywalls AO3 content." | [TOS FAQ](https://archiveofourown.org/tos_faq#technical_integrity_faq), Spam and Technical Integrity (`app/views/home/tos_faq.html.erb`) |
| "The use of bots or scraping for purposes that do not violate our policies is generally allowed. However, we reserve the right to implement robots.txt or other protocols limiting what bots can do, or to notify you and ask you to discontinue if a bot or scraping program is causing problems for the site. At our discretion, we may also ban specific bots or other programs from accessing AO3." | The same answer |
| You agree not "to conduct any commercial activity, [...] or scraping Content in order to commercialize it" | [Terms](https://archiveofourown.org/tos#I.F.5), I.F.5 (`config/locales/views/en.yml`) |
| You agree not "to interfere with or disrupt AO3, any OTW-hosted Content, or any services, sites, servers, or networks connected to OTW sites" | [Terms](https://archiveofourown.org/tos#I.F.7), I.F.7 (the same file) |

On downloads by readers the terms set no rule of their own. They only exclude liability for "allowing you to post, access, or download Content" (I.C.7). They name no number of requests. The [Content Policy](https://archiveofourown.org/content), read in otwarchive only, says nothing about programs that read; it forbids conduct that threatens the "technical integrity" of AO3, such as hacking and viruses.

## What is allowed

| Feature | Terms | `robots.txt` | Result |
| --- | --- | --- | --- |
| A work and its details | Yes, not commercial, without disturbing the site | Yes, `/works/ID` | Allowed |
| Its chapters | As above | Yes, `/works/ID/chapters/ID`, `/works/ID/navigate` and `/works/ID?view_full_work=true` | Allowed |
| A series | As above | Yes, `/series/ID` | Allowed |
| New works by tag | As above | Yes, `/tags/NAME/works` and `/tags/ID/feed.atom`. No: search and filters, `/works?...` and `/works/search?...` | Allowed without filters. BookWeave filters what it has read itself |
| AO3's EPUB, HTML and other downloads | Not mentioned | No, `/downloads/` | Not by the program. The user can download a file in the browser and hand it over |

Two limits on "allowed":

- "An app that hosts AO3 content" is forbidden. A BookWeave on the user's own computer is not meant by that, we assume; one that anybody can open would be. The project itself [offers no public service](#what-the-owner-decided).
- AO3 may ban a program at its discretion, and it often has no room for programs (see [Pace](#pace)).

There is no public API for reading: `/api/v2` needs a key and is made for importing archives (code: `app/controllers/api/v2/base_controller.rb`).

## Addresses and IDs

From the code (`config/routes.rb` and the views). BookWeave has loaded no work page itself; [saved pages](#what-the-saved-pages-confirm) confirm the first four rows as far as listed there.

| What | Address | Gives |
| --- | --- | --- |
| Whole work | `/works/ID?view_full_work=true` | Details and all chapters in one request |
| One chapter | `/works/ID/chapters/CHAPTER` | Details of the work, one chapter, and the list of all chapter IDs in the `selected_id` menu |
| Work | `/works/ID` | A work planned with one chapter. Any other is redirected to its first chapter, which costs a second request |
| Chapter list | `/works/ID/navigate` | Each chapter with ID, title and date, without text |
| Series | `/series/ID` | Its works in order, in pages (`?page=2`) |
| Works of a tag | `/tags/NAME/works` | Sorted by the "Updated" date, in pages of 25. A corrected or backdated work does not move to the top, so do not stop at the first known work |
| Feed of a tag | `/tags/ID/feed.atom` | The 25 works created last |

- **Work:** the number after `/works/`. Key: `ao3` and this number. The title and author can change.
- **Chapter:** the number after `/chapters/`. It is a database ID and stays when the author changes the text, title or order. The number in "Chapter 5" and in the HTML ID `chapter-5` is only the position: never use it as a key.
- In the whole work, the chapter's ID is in the link of its heading (`h3.title a`). The page of a work planned with one chapter ("1/1") does not show the ID; `/navigate` does. Fetch it once, because the chapter keeps its ID when a second one follows.
- **Series:** the number after `/series/`. **Tag:** the name in the address, with `/`, `&`, `.`, `?` and `#` written as `*s*`, `*a*`, `*d*`, `*q*` and `*h*`. A synonym leads to the main tag. The number for the feed is in the feed link on the tag's page.
- The feed exists only for fandoms, characters, relationships and one category tag; others are redirected to the list. It is sorted by creation, so a new chapter does not bring an old work back, and a work that was a draft for long can be missed. It therefore serves for new works, not for new chapters.

## Changes

AO3 gives what the [decision](../decisions.md) on corrections needs: chapter IDs that stay. It does not say which chapter was corrected.

| Sign | Where | Meaning |
| --- | --- | --- |
| Time stamp of the work | `<!-- updated_at=SECONDS -->` in each entry of a series or tag page; `?updated_at=SECONDS` in the download links on a work or chapter page | Set by a new, changed or deleted chapter, and also by changes of details. Reading the number is fine; following the link is not |
| "Updated" or "Completed" | Work and chapter page | Only a day, and it follows the chapters' publication dates, which the author can set. A correction does not move it |
| Date of a chapter | `/navigate` | A day, set by the author. A correction does not move it |
| Number of words | Everywhere | A hint only: a correction can leave it the same |

Proposed check of a work:

1. Load one page: the last known chapter, `/works/ID/chapters/CHAPTER`, or `/works/ID` only for a work planned with one chapter ("1/1"), since AO3 redirects any other. With one posted chapter there is no menu; for "1/?" the ID is in the chapter's heading. If the work is in a followed series, the series page does this for up to 25 works at once.
2. Compare the time stamp and the list of chapter IDs with what is saved. Equal: finished, one request.
3. A new ID is a new chapter. A missing ID is a deleted chapter: keep it and tell the user. A new time stamp with the same IDs is a possible correction: offer "check for corrections". A new chapter and a correction can come together, so save a new time stamp only after step 4.
4. When the user presses the button, load the whole work once. Compare each chapter by ID, on the cleaned text of title, notes and body. Different text under the same ID is a correction.

- If the last known chapter was deleted, AO3 redirects to the work. That is not an error.
- Changing only the order of chapters may leave the time stamp as it was (assumed from `update_positions`). The order of the ID list shows it.
- Without download links on the page there is no time stamp. Then the IDs and the number of words must do, and the user should know that corrections may be missed.

Steps 1 to 4 are built in [`src/follow/`](../following.md), without the series page; the reader gives stamp, IDs and number of words of one page ([below](#pages-of-a-work)).

## Login and age

From the code (`application_controller.rb`, `works_controller.rb`); only the first row was also seen on a saved page. `src/sites/ao3/answer.rs` tells these cases apart as `NoWork`:

| Case | Answer for a visitor | What BookWeave does |
| --- | --- | --- |
| Adult (which ratings count is set in AO3's data) | 200 with a warning instead of the work: `p.caution`, a link with `view_adult=true`, and the work's entry | Never take it for an empty work. When the user has [chosen to load such works](#what-the-owner-decided), add `view_adult=true`; AO3 then sets a cookie of the same name. Send it back, or add the parameter to every address: a redirect drops it |
| Only for registered users | Redirect to `/users/login?restricted=true&return_to=...` | "Needs an AO3 login". Keep the saved book. The user can hand over a file. [Signing in](#signing-in) is studied, not built. In the lists for visitors such works are missing |
| Hidden by AO3 | Redirect to the login page without `restricted` | "Not available at the moment". Keep the book |
| Not yet revealed (part of a collection) | 200 with a notice, no text. If it is for adults too, the warning comes first, with "Mystery Work" as its entry | "Not revealed yet" |
| Deleted, or the ID never existed | 404 (assumed: the code raises "record not found") | "Not found". Keep the book |
| Refused by the protection | 429 with plain text, or another page without the expected parts | "AO3 is busy". Says nothing about the work |

- Entries in series and tag pages show adult works without the confirmation.
- `/navigate` does not ask about adults. For a work that is restricted, hidden or not revealed it leads a visitor to the start page and does not say which of the three it is.

## Signing in

Studied on 27 December 2026 for [issue 9](https://github.com/Simarglok/BookWeave/issues/9), without an account, without an attempt to sign in and without a request to AO3. All about AO3 is from the code at the commit above. Nothing here is built. The owner has decided: not before the first version, and then [a trial first](#the-trial).

**In short:** AO3's rules do not forbid it, but AO3 advises its users against giving their login information to apps. If BookWeave offers it, then through a window that shows AO3's own login page: BookWeave never reads the password and keeps only the session, in the system's secret store. Whether AO3 lets such a session through to a program can only be found out by a trial.

### What AO3 says

| Sentence | Where |
| --- | --- |
| "If you allow someone else to access your account, you are still responsible for that account's activity. We recommend using a unique, secure password for each and every one of your accounts on all platforms, and never sharing your login information with anyone for any reason. This includes third-party browser extensions, proxy sites, or apps other than legitimate password managers." | [TOS FAQ](https://archiveofourown.org/tos_faq#account_owner_not_violator), Abuse Policy and Procedures (`app/views/home/tos_faq.html.erb`) |
| "you should change your password immediately. This will automatically log you – and anyone else accessing your account – out of all sessions on all devices." | [TOS FAQ](https://archiveofourown.org/tos_faq#unauthorized_access), the next answer |
| "Violations of the TOS may result in warnings or suspensions ("penalties") for all accounts owned by the offending user." | [Terms](https://archiveofourown.org/tos), I.I (`config/locales/views/en.yml`) |

- These quotes were read in otwarchive on 27 December 2026, not on the site.
- We found no sentence in the Terms or the Content Policy about a program that signs in, or about sharing an account. The advice above is a recommendation, not a ban. The [rules for programs](#terms-of-service) apply with an account too.
- `robots.txt` does not name `/users/login`, so it is allowed. `/downloads/` stays closed, also with an account.
- **Risk for the account:** without signing in, AO3 can only refuse an address on the network. With it, every request carries the user's name, and a program that causes trouble can cost the user a warning or a suspension (assumed; we know of no case). A suspension stops posting and editing. Whoever gets hold of the session can act as the user: read private pages, post, delete.

### How it works on AO3

From `app/controllers/users/sessions_controller.rb`, `application_controller.rb`, `config/initializers/` (`devise.rb`, `session_store.rb`, `rack_attack.rb`) and `config/config.yml`; the general behaviour from Devise 5.0.4, Rack 2.2.26 and Rails 8.1.4.1, the versions in `Gemfile.lock`.

| Part | What the code does |
| --- | --- |
| Form | `POST /users/login` with `user[login]` (name or e-mail address), `user[password]`, `user[remember_me]` and the hidden `authenticity_token`. There is no second factor for users, no captcha in the code, and no other way for programs, such as an app password or OAuth |
| Token | Belongs to the session cookie of the visitor who loaded the form. Because pages for visitors are cached, AO3's script fetches a fresh one from `/token_dispenser.json`. A wrong token leads to `/auth_error` |
| `_otwarchive_session` | The session itself, in the cookie: signed, not encrypted. Lasts 2 weeks; the date is also inside the signed value. Answers to a signed-in user bring a new value with a new date. So a session ends 2 weeks after its last use, if the program keeps the newest value (from the code of Rack and Rails, not seen on the site) |
| `remember_user_token` | Only with "Remember me". Lasts 3 months from signing in and opens a new session when the first cookie is gone |
| `user_credentials` | Always `1`, tells AO3's front server not to use cached pages. Without it AO3 signs the user out, with the effect of "Signing out" below, and redirects to `/lost_cookie`. So the two cookies are only ever sent together |
| Signing out | Needs a token (`DELETE /users/logout`). Deletes the cookies in that browser and makes the "Remember me" of **all** the user's devices invalid. AO3 keeps no list of sessions, so a copied `_otwarchive_session` still works until it runs out, and using it extends it (assumed) |
| Changing the password | Ends every session everywhere: the cookie holds a part of the stored password's hash that changes with it |
| Limits | 5 attempts in 20 seconds, for one network address and for one name, then 429 with `Retry-After`. After 50 wrong passwords the account is locked for 5 minutes |
| Traces | AO3 saves the number of sign-ins and the time and network address of the last two |

**How to see that a session has ended:** a page for a signed-in user has `<body class="logged-in">` and `#greeting`, otherwise `logged-out` and `#small_login`. Check this on every page before anything else is read. A redirect to `/users/login` or `/lost_cookie` means the same. A page with neither class is a refusal or an error and says nothing about the session.

**One answer differs for a signed-in user:** where a visitor is sent to the login page without `restricted` (a work [hidden by AO3](#login-and-age)), a signed-in user is sent to `/users/NAME`, the user's own page. The session is fine, but this is not the work: do not follow the redirect, and show "Not available at the moment".

The servers in front of AO3 are not part of the published code. [FanFicFare issue 1387](https://github.com/JimmXinu/FanFicFare/issues/1387) (July 2026) reports 403 for the login request of that program while the same account worked in a browser; its author answers that this has happened "off and on for years".

### Ways compared

| | A. Name and password in BookWeave | B. Session from the user's browser | C. Sign-in window of the application | D. No sign-in: hand over a file |
| --- | --- | --- | --- | --- |
| How | BookWeave sends AO3's form itself | The user copies the cookies, or BookWeave reads the browser's files | A window of the application shows AO3's page. After signing in, BookWeave takes the session | The user saves the page or the download in the browser |
| Safety | Worst. BookWeave holds the password, which AO3 advises against, and the user may use it elsewhere | No password, but the program reads the browser's secrets, or people learn to copy cookies by hand, which is what thieves ask for | The password goes only into AO3's page. BookWeave could read it technically, but does not. It holds the session | Best. BookWeave has nothing |
| Effort | Small | Large by hand, and again whenever it ends | Small: type name and password once. The browser's saved passwords are probably not offered | For every update |
| Computer (macOS, Windows) | Yes, if AO3 accepts the request; others get 403 | By hand yes. Automatically: see below | Yes, if AO3 accepts it; only a trial can show that | Yes |
| Home server | Yes | By hand | No: there is no screen. It would need the desktop application or another study | Yes |
| Within our rules | Only while AO3 accepts it as it is | By hand yes, with limits. Reading the browser's files: **no** | Yes, with the limits below | Yes |

**B, checked closely.** The user's own session is the user's to give, so copying it by hand is not getting around a login. Two things are ruled out:

- Reading the browser's cookie files. Browsers encrypt them so that other programs cannot read them (Chrome on Windows ties them to Chrome itself, Safari's files need a special permission; general knowledge, not tested). Getting past that is getting around a protection, and it opens the sessions of all other sites as well.
- Taking over Cloudflare's cookies (`cf_clearance`, `__cf_bm`) or the browser's User-Agent. They say "this browser has passed the check", and the program has not. This holds for C too, and for helpers such as FlareSolverr.

**Recommended: C, with D always beside it.** C is the only way to sign in where the password is typed on AO3's own page and no other program's data is touched. A stays out even if C fails. If AO3 refuses the program's requests with a session from C, D is what remains. Without the trial below, do not build C.

### The recommended way

For an ordinary application on macOS and Windows with a local server:

1. The user presses "Sign in to AO3" in BookWeave. The program, not the browser tab, opens a window with `https://archiveofourown.org/users/login`. Before it, a short text says what BookWeave keeps, that its requests will run under the user's name, and that AO3 advises against giving login information to apps.
2. The window shows the address, opens only pages of `https://archiveofourown.org`, starts with an empty private profile, and has no script of ours and no channel to the program. The filter is for pages; it does not limit the scripts and pictures AO3's page loads. On Windows an old WebView2 (before 101.0.1210.39) ignores the private mode without a word: check the version first and do not open the window if it is older. Its User-Agent names BookWeave. If the site shows a check for people, the user can answer it there or give up; BookWeave does not touch it.
3. After signing in, BookWeave takes only `_otwarchive_session`, and sets `user_credentials=1` itself. It leaves `remember_user_token`. The window closes, and its profile, on Windows a data folder of its own, is deleted. From then on BookWeave saves the new `_otwarchive_session` of each answer in place of the old one, but only when the page is confirmed as `logged-in`: an answer to a visitor sets a cookie of the same name. An answer to a request that began before the session was removed or replaced is not saved.
4. The program's requests keep their own User-Agent and [pace](#pace). A refusal is a refusal, with or without an account. If the check for people was only for the window and the program is refused, that is the answer.
5. Send the cookies only to `https://archiveofourown.org`, over HTTPS, never after a redirect to another host, never to mirror addresses.
6. The session ends 2 weeks after its last use. Whoever follows only finished restricted works, checked once a month, or waits long after refusals, has to sign in again more often. Make no requests only to keep a session alive.
7. When the session has ended, stop using it, delete it, and show "Sign in again". No automatic attempt.

**Use the session only where it is needed:** for a work or series that AO3 has answered with `restricted=true`, or a list for which the user has asked for such works. Everything else is loaded as a visitor. This keeps the user's name, history and settings out of most requests.

#### The secret

| Question | Answer |
| --- | --- |
| Where | One entry in the Keychain (macOS) or the Credential Manager (Windows): the value of `_otwarchive_session`. In the database only "signed in since" and the state. If the store is not available: in memory until the program ends, never in a file |
| Who can read it | macOS: BookWeave; another program makes the system ask the user (assumed for the ordinary keychain). An application without a stable signature may be asked again after each update. Windows: in effect every program the user runs, because the store belongs to the [user's logon session](https://learn.microsoft.com/en-us/windows/win32/api/wincred/nf-wincred-credreadw), not to a program (assumed). Not other ordinary users of the computer; its administrator possibly (assumed) |
| Not on other devices | Windows: save it with persistence `Local`; the default of the crate below, `Enterprise`, also makes it visible to the user's logon sessions on [other computers](https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw). macOS: not in iCloud Keychain |
| Size | Windows allows [2560 bytes](https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw), a cookie can have 4096. Save it as bytes, not as text. The real size has to be measured; too large is an error with a message, not a cut value |
| Out of logs | A type of its own whose debug output is "[hidden]". Never log request or answer headers, addresses with `authenticity_token`, or the targets of redirects, which can contain the user's name |
| Out of exports, books and backups | It is not in the database or the settings, so it cannot get into a copy of them. A backup of the whole computer can contain the system's store, encrypted (assumed) |
| Out of the web interface and MCP | The local server gives only "signed in", "not signed in" or "sign in again". No call returns the secret or the AO3 name, and MCP can neither sign in nor out. Requests that start the window or remove the session are accepted only from BookWeave's own pages |
| How to remove it | The button "Forget the AO3 sign-in" deletes the entry at once, without a request to AO3. BookWeave does not sign out on AO3: that would end "Remember me" on all the user's devices and would not make a copy of the session worthless. For that the button's text says: change the password on AO3. Removing the application has to offer the same button first, because the entry stays in the system's store |

#### What a Rust program needs

Versions, dates and licences from crates.io, state of the repositories from GitHub, 27 December 2026. No crate has been tried.

| Crate | For | State | Licence |
| --- | --- | --- | --- |
| `keyring-core` 1.1.1 | Common interface to the stores | Released 25 December 2026, active | MIT or Apache-2.0 |
| `apple-native-keyring-store` 1.0.3 | Keychain; the ordinary one needs the feature `keychain` | Released 22 November 2026, active | MIT or Apache-2.0 |
| `windows-native-keyring-store` 1.1.0 | Credential Manager | Released 24 May 2026, active | MIT or Apache-2.0 |
| `wry` 0.58.2 | The window's web view: WebKit on macOS, WebView2 on Windows. Has private mode, a filter for addresses, its own User-Agent and reading of cookies | Released 26 November 2026, active (Tauri project) | Apache-2.0 or MIT |
| `tao` 0.38.0 | The window itself | Released 24 November 2026, active (Tauri project) | Apache-2.0 |

- `keyring` 4.2.0, which bundles the stores, works too, but 5.0 is in preparation (alpha). The three separate crates avoid that change.
- `wry` and `tao` each ask for Rust 1.92 or newer; ours is 1.94.0. Tauri as a whole (2.13.1) is not needed for one window.
- `wry` starts WebView2 with Microsoft's SmartScreen switched off by default. Decide on that when the window is built.
- Windows 11 [includes WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution), most Windows 10 computers have it. If it is missing, say so and offer D.
- On macOS a window has to run on the program's main thread, so the local server runs beside it (general knowledge). This has to be planned when the application is laid out, not added later.

### What changes for loading

| Subject | With a session |
| --- | --- |
| Works for registered users | Load like others. Lists and series also show them, so the same list has more entries than for a visitor. An entry missing for a visitor is not a deleted work |
| Works for adults | The warning still comes, unless the user has allowed such works in the AO3 settings. BookWeave goes by [its own setting](#what-the-owner-decided) and sends `view_adult=true` as for a visitor |
| Refusals | The code has no exception for signed-in users: the limits per address stay, and for some servers there is one per user as well. Whether the servers for programs also take requests with a session is unknown. Such pages are not cached, so each one is work for AO3. The [pace](#pace) stays the same |
| History | On by default. Each loaded page of a work or chapter puts the work at the top of the user's history, adds a view and marks the newest version as seen, which the user did not do. `/works/ID/navigate`, series and lists leave no trace there. The number of hits is counted by a script and does not change |
| AO3 settings of the user | "Show whole work" makes `/works/ID` load all chapters. Hidden warnings or additional tags are missing on the page. Dates can follow the user's time zone, and the page title the user's own pattern. Muted authors are only hidden by a style, their text is there |
| The user's own works | Also show drafts. Do not take a draft chapter for a published one |
| Private data on every page | The name in the greeting and many links, pseudonyms and their IDs in the comment form, subscriptions, bookmarks, a list of muted users, tokens in the forms |

What follows:

- **Check of a restricted work:** use `/navigate` for the list of chapter IDs, and load the work only for a new chapter or at the user's wish. This spares the history but does not notice corrections; a followed series shows the time stamp without a trace. If the user prefers, history can be switched off in the AO3 settings. BookWeave does not change settings on AO3.
- **Tags:** where the page says "Show warnings" or "Show additional tags", keep the saved tags and do not take them for deleted.
- **Pages:** take the parts of the work and throw the rest away in memory. Never write a page loaded with a session to disk, a log or an error report. Pages for tests are invented, as always.
- **Books:** the author has limited these works to AO3's users. The book is for the user alone; BookWeave marks it and says so.

### The trial

[Decided](../decisions.md) by the owner on 27 December 2026: the first version comes without signing in, and restricted works come as files. After it, a small trial program, run by the owner with their own account, answers the list below. C is built if the trial works.

Only a trial can show, with the owner's account and at most about ten page loads (the scripts and pictures of the login page in the window come on top):

- whether AO3's page opens and accepts the sign-in in a window that names BookWeave;
- whether a check for people appears, whether the address filter lets it work when it comes from another host, and whether requests of the program with that session are answered, and by which servers;
- whether the session cookie can be read from the window on both systems, how large it is, and whether its date really moves on;
- whether `user_credentials` and `body.logged-in` are as in the code, and what a restricted work looks like;
- what appears in the history after `/navigate` and after a chapter;
- how the Keychain behaves after an update of the application.

The trial saves no pages with private data and reports only yes, no and numbers.

## Pace

### What was seen

All requests of 27 December 2026, with the User-Agent `BookWeave/0.0 (self-hosted e-book updater; study of the site)`, without cookies:

| Time (UTC) | Address | Answer |
| --- | --- | --- |
| 17:39:44 | `/robots.txt` | 200, from Cloudflare's cache |
| 17:40:45 | `/tos_faq` | 429 |
| 18:02:08 | `/tos_faq` | 200, after 57 seconds of waiting |
| 18:05:09 | `/tos` | 429 |
| 18:20:57 | a tag's list of works | 429 |
| 18:35:58 | the same list | 429 |

After three refusals in a row, two of them for the same page, we stopped. The plan before the first request was to stop at the first refusal. Because the message asks to try again later, we did that, with 15 to 21 minutes between a refusal and the next request.

- The text of the 429: "The bot servers are currently overloaded, please try again later. You are seeing this page because our systems think you may be a robot. If you are not a robot, this could be due to using a VPN or privacy-focused browser." There was no `Retry-After`.
- The page that did load came from servers with `bot` in their name (`potential_upstream: unicorn_cache_bot`, `x-ao3-caching-backend: unicorn_story_bot`).
- So AO3 does not shut programs out: it serves them apart from readers, and refuses when that part is full (assumed from the text and the names). Pauses of 15 minutes did not help, so our own pace is hardly the reason, and a slower one alone is no cure. What helps is trying again later, and few requests per book.
- AO3's own counter allows 300 requests in 300 seconds for one address and does send `Retry-After` (code: `config/config.yml`, `config/initializers/rack_attack.rb`). This is a limit against abuse, not an invitation.
- Others have the same trouble: [FanFicFare issue 1481](https://github.com/JimmXinu/FanFicFare/issues/1481) of 28 November 2026 reports 429 for a single work.

### Rules

Built in `src/sites/`: the queue in `queue.rs`, the numbers in `ao3.rs`. The numbers are our choice, on the careful side; only a trial over some days can confirm them.

| Rule | Value | Reason |
| --- | --- | --- |
| Requests at the same time | 1 for the whole site | [AGENTS.md](../../AGENTS.md#sites) |
| Pause between requests | 60 seconds, plus up to 30 at random | Far below AO3's counter. A book costs one request, so the user waits little |
| Check of a subscription | Once a day, at least 20 minutes between two; finished works once in 30 days. [Details](../following.md#when-requests-are-made) | Works seldom change more often |
| Requests a day (UTC) | At most 100 | A mistake in the program cannot become a load |
| Time limit for an answer | 3 minutes | The one page from the bot servers took 57 seconds |
| Order | What the user asked for first, then checks | |

After 429, 503 or a page of the protection:

1. Stop everything for AO3, not only this work.
2. With `Retry-After`: wait that long, at least 15 minutes. Without: 15 minutes, then 1, 4, 12 and 24 hours, then once a day. A success returns to the normal pace.
3. Keep the waiting time over a restart. The user's button does not skip it, but puts the work first in the queue.
4. Show "AO3 is busy, next attempt at ...". Nothing changes in the book.
5. After a week without success stop trying, and tell the user. A week in which the computer was mostly off does not count: at least six refusals in a row are needed. Afterwards checks fail at once; a request of the user is tried once, not sooner than a day after the last refusal. An attempt that ends without a connection, or with an error of the server without `Retry-After`, is not a refusal.

A 403 counts as a page of the protection, and so does an HTML page with status 200 that has none of the marks of an AO3 page. After these two another waiting page of the same order (user or check) has its turn first, in case only this one is refused. Another error with `Retry-After` counts as a refusal. An error of the server without it, or a lost connection, goes to the caller at the normal pace.

The first wait is 15 minutes because a page came after 21 minutes, and shorter waits only add load. Never answer a refusal with another User-Agent, a browser's cookies, a proxy or a mirror address.

## Pages of a work

Read by `src/sites/ao3/page.rs`. It makes no requests: `address.rs` gives them, the caller sends them through the queue. The terms and `robots.txt` that apply are those read on 27 December 2026 ([above](#rules)).

| Subject | On the page |
| --- | --- |
| Details | `dl.work.meta`, by the classes of the `dd`, not by the labels |
| Texts of the work | `#workskin`: `div.preface` (title, authors, summary, notes), `#chapters`, `div.afterword` (`#work_endnotes`) |
| Chapter | `div.chapter`: `h3.title` with the link that holds the ID, `div.summary`, `div.notes`, then `div.userstuff`, then `div.end.notes`. AO3's hidden heading "Chapter Text" is taken out |
| Work planned with one chapter | `div.userstuff` directly in `#chapters`, no heading, no ID. One request for `/navigate` gives the ID |
| Chapter IDs on the page of one chapter | The menu `selected_id`, or the heading while there is only one chapter. Only the source before the first text of an author is searched for the menu |
| Time stamp | The links in `li.download` |

- Text in a place where AO3's templates have none is an error, as with a file, and so are fewer chapters than "Chapters: 2/5" says, a missing `</html>`, and links to another work.
- The text lies deeper in a page than in a file, so already about 50 `div` inside each other in a text are an error.
- Left out: the same as with a [file](#downloaded-files).
- **AO3 has no cover of a work.** The table `works` in `db/structure.sql` has no field for one (otwarchive `3af0d888bf`, 1 January 2027). Authors put a picture into the text instead, as an `img` with an address on another site. What BookWeave does with it: [pictures](../pictures.md).

**Page and file** of the same work, read on the same day: title, details, all nine chapters, their notes and the HTML of the text were equal to the byte. Differences to expect, from the code:

| Subject | Page | File |
| --- | --- | --- |
| Chapter IDs | Yes | No |
| Number in a series | Place among the works a visitor can see | Place the author has set |
| "Updated" | Always there for a work planned with more than one chapter. The reader leaves it out when it is the day of "Published", as the file does | Only when it is another day |
| Language that is not in our table | Its code from `lang` | Unknown |

### What the saved pages confirm

Six pages: the warning for adults (twice), one chapter, the whole and the list of chapters of one work with 9 of 10 chapters; and a finished work with one chapter. They have relative addresses, parts that a script would have changed are as the server sends them, and they end with `</html>`, so the browser seems to have saved the source without changes. They stay outside git.

| Statement | Result |
| --- | --- |
| Structure of the pages as in the table above | Confirmed, except for what neither work has: series, collections, gifts, related works, a chapter with its own summary, title or authors |
| The menu, the headings of the whole work and `/navigate` give the same chapter IDs in the same order | Confirmed |
| The time stamp is in the download links and is the same on the page of a chapter and of the whole work | Confirmed. The warning for adults has it too, in its entry (`<!-- updated_at=... -->`); not used so far |
| The page of a "1/1" work shows no chapter ID | Confirmed |
| Warning for adults: `p.caution`, a link with `view_adult=true`, the entry | Confirmed |
| The language code is in `dd.language[lang]` | Confirmed for English |
| `body.logged-out` and `#small_login` for a visitor | Confirmed |

Nothing was refuted. Still from the code only: every redirect and status code, works for registered users, hidden, not revealed and deleted works, "1/?" with one chapter, pages without download links, a page with replaced e-mail addresses, and whether the bot servers send the same pages as a browser gets.

## Downloaded files

A file that the user has downloaded in the browser is read by `src/sites/ao3/download.rs`, without a request. Its structure is from the code (`app/views/downloads/`, `app/views/layouts/barebones.html.erb`, `app/helpers/byline_helper.rb`). One real file with nine chapters has been read whole.

**Only the HTML file.** AO3 makes the EPUB, AZW3, MOBI and PDF from this same HTML with Calibre (`app/models/download_writer.rb`). They hold no more, are split and marked by Calibre in its own way, and that changes with its version. BookWeave recognises them and asks for the HTML.

| Subject | In the file |
| --- | --- |
| Parts | `#preface`, `#chapters`, `#afterword`, in this order. No `</html>`: the file is cut off |
| Work ID | The link to the work in `#preface p.message` |
| Chapters | `div.meta.group` with `h2.heading`, then `div.userstuff`, then perhaps `div.meta#endnotesN`. **No chapter IDs**: see [Which chapter is which](../chapters.md) |
| Work planned with one chapter | Only the text, no heading, and no notes of the chapter. The title stays empty |
| Number of chapters | "Chapters: 2/5" in the details. Fewer in the file is an error. Until April 2023 (otwarchive `b41a859dc8`) files of works planned with one chapter did not have it |
| Status | As AO3 decides it: complete when both numbers are equal. "On hold" does not exist |
| "Updated" | Missing when it is the day of "Published". A day that does not exist counts as unknown |
| Language | Only the name. A name that is not in our table counts as unknown |
| E-mail addresses | Restored from `data-cfemail` and `/cdn-cgi/l/email-protection#`. Where nothing is left of them, the result names the chapter as damaged |

- Files from before February 2019 have no `#preface` and are not read: download them again.
- The author's end notes on the work are in `#afterword #endnotes`, also for a work planned with one chapter. They become `Work::end_notes`, a page after the last chapter. Works saved before 28 December 2026 have them at the end of `notes`, below a line, until the next file.
- Left out: category, collections, number of words, the authors of a single chapter, and the lists of works that inspired this one, translate it or are inspired by it.
- Anything AO3's templates do not write is an error, so that no text is lost without a word: a file with a new label or part needs a change of the reader. This also happens with more than about 55 `div` inside each other.

## From BookSplice

Read at commit `adf8573` of [BookSplice](https://github.com/Simarglok/BookSplice).

| Part | Use |
| --- | --- |
| `src/html.rs`: `xhtml` with its hook, `decode`, `escape`, `plain`, `find_ci` | Take the file. It turns messy HTML into XHTML and drops scripts and forms. But it drops comments, menus (`select`) and `data-*` attributes. So before it runs, take `updated_at` and the chapter IDs of the `selected_id` menu from the raw page, and decode the addresses in `data-cfemail` |
| `src/webpage.rs`: `Doc` with `within`, `class`, `id`, `text`, `inner` | Take the search in the page. It needs `epub::parse` from `src/epub.rs` |
| `src/webpage.rs`: `declarations`, `sheet`, `iso_date`, `squash`, `language_code` | Take. On the site the language code is also in `dd.language[lang]`, which is better than the table of names |
| `src/webpage.rs`: `archive` | Only as a pattern, and for files the user downloaded. It reads AO3's **download** (`#preface`, `#chapters`, `.toc-heading`), not the page of the site (`dl.work.meta`, `#workskin`, `div.chapter`). It does not read chapter IDs |
| `src/webpage.rs`: `block`, `walk` | For downloaded files. For pages of the site the chapters are marked, no guessing from headings |
| `drop_pictures` | Not as it is: it replaces pictures from the web by their description. BookWeave has to decide about them separately |

New in BookWeave: Cloudflare replaces e-mail addresses in the text, also invented ones, by `[email protected]` and keeps the address in `data-cfemail` ([FanFicFare issue 1462](https://github.com/JimmXinu/FanFicFare/issues/1462), November 2026). It has to be decoded, or the text is damaged. According to that issue AO3's own downloads show the same damage.

## What the owner decided

On 27 December 2026; the wording that counts is in the [decisions](../decisions.md).

| Question | Decision | What follows here |
| --- | --- | --- |
| How to get the books | BookWeave loads them itself, and the user can hand over a downloaded file | The [pace](#pace) above applies; an update can take hours or fail for a day. A file needs no request by the program, but there are no automatic checks for it |
| Who may open a BookWeave | It is a free application on the user's own computer, and the user is responsible. No public service or hosting by the project at this stage | The ban on "an app that hosts" AO3 content still applies to anyone who opens their BookWeave to the public |
| Works for adults | The user chooses, within what AO3 offers them. BookWeave adds no rules of its own | See the proposal below |
| Works only for registered users | Signing in from the application is to be worked out | [Studied](#signing-in), and put off until after the first version, then [a trial](#the-trial) first. Until it is built BookWeave says why such a work is not loaded, and accepts a file |

Technical proposals, not decided by the owner:

- **Adult works:** AO3 asks each visitor to confirm. One setting per user, confirmed once, instead of a question for every work. The program does not confirm on its own.
- **Files:** AO3's HTML download, or a page saved in the browser.

## Not verified

- Everything about signing in on the live site: see [what only a trial can show](#the-trial). The answers of the TOS FAQ on accounts were read in otwarchive only.
- The Terms page on the site. Compare the quotes of I.C.7, I.F.5 and I.F.7 in a browser.
- Series, tag and feed pages: addresses, HTML, redirects and status codes are from the code only. Before their reader is planned in detail, one page of each kind has to be loaded or saved by hand. For work and chapter pages see [what the saved pages confirm](#what-the-saved-pages-confirm).
- That a correction moves the time stamp on the live site. The code does it: saving a chapter raises the work's `minor_version`.
- How often the bot servers have room at other hours, whether they follow our guess at all, and whether the proposed pace works. The study covers one hour of one evening.
- AO3's own news about scraping (2023). The copy on the site of its parent organisation was refused as well (403).
- The owner's remark that AO3's EPUB download is broken. `/downloads/` is closed to programs; the replaced e-mail addresses are one known damage.
