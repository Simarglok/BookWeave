# Archive of Our Own (AO3)

What BookWeave may and can read on `archiveofourown.org`. Studied on 27 December 2026 for [issue 3](https://github.com/Simarglok/BookWeave/issues/3).

**In short:** the rules allow the planned features for private use, except AO3's own download files. In practice AO3 sends programs to separate servers that are often overloaded: four of our six requests were refused. An update can take hours. Before a reader is built, the owner has to answer the [questions](#questions-for-the-owner).

How sure each statement is:

- **Seen:** an answer of the site itself on that day.
- **Code:** read in [otwarchive](https://github.com/otwcode/otwarchive/tree/25c4171765734d6e776096e65b449c69c39fdcd3), the published source of AO3, at commit `25c4171` of 21 December 2026. The site may run another version or other settings. File names below belong to this commit.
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

- "An app that hosts AO3 content" is forbidden. A private library for one household is not meant by that, we assume; a BookWeave that anybody can open would be. See [question 2](#questions-for-the-owner).
- AO3 may ban a program at its discretion, and it often has no room for programs (see [Pace](#pace)).

There is no public API for reading: `/api/v2` needs a key and is made for importing archives (code: `app/controllers/api/v2/base_controller.rb`).

## Addresses and IDs

All from the code (`config/routes.rb` and the views); no work page was loaded.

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

## Login and age

From the code (`application_controller.rb`, `works_controller.rb`):

| Case | Answer for a visitor | What BookWeave does |
| --- | --- | --- |
| Adult (which ratings count is set in AO3's data) | 200 with a warning instead of the work: `p.caution`, a link with `view_adult=true`, and the work's entry | Never take it for an empty work. With the user's confirmation add `view_adult=true`; AO3 then sets a cookie of the same name. Send it back, or add the parameter to every address: a redirect drops it |
| Only for registered users | Redirect to `/users/login?restricted=true&return_to=...` | "Needs an AO3 login". Keep the saved book, do not log in. In the lists for visitors such works are missing |
| Hidden by AO3 | Redirect to the login page without `restricted` | "Not available at the moment". Keep the book |
| Not yet revealed (part of a collection) | 200 with a notice, no text | "Not revealed yet" |
| Deleted, or the ID never existed | 404 (assumed: the code raises "record not found") | "Not found". Keep the book |
| Refused by the protection | 429 with plain text, or another page without the expected parts | "AO3 is busy". Says nothing about the work |

Entries in series and tag pages show adult works without the confirmation.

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

### Proposal

The numbers are our choice, on the careful side; only a trial over some days can confirm them.

| Rule | Value | Reason |
| --- | --- | --- |
| Requests at the same time | 1 for the whole site | [AGENTS.md](../../AGENTS.md#sites) |
| Pause between requests | 60 seconds, plus up to 30 at random | Far below AO3's counter. A book costs one request, so the user waits little |
| Check of a subscription | Once a day, spread over the day; finished works once a month | Works seldom change more often |
| Requests a day | At most 100 | A mistake in the program cannot become a load |
| Time limit for an answer | 3 minutes | The one page from the bot servers took 57 seconds |
| Order | What the user asked for first, then checks | |

After 429, 503 or a page of the protection:

1. Stop everything for AO3, not only this work.
2. With `Retry-After`: wait that long, at least 15 minutes. Without: 15 minutes, then 1, 4, 12 and 24 hours, then once a day. A success returns to the normal pace.
3. Keep the waiting time over a restart. The user's button does not skip it, but puts the work first in the queue.
4. Show "AO3 is busy, next attempt at ...". Nothing changes in the book.
5. After a week without success stop trying, and tell the user.

The first wait is 15 minutes because a page came after 21 minutes, and shorter waits only add load. Never answer a refusal with another User-Agent, a browser's cookies, a proxy or a mirror address.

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

## Questions for the owner

1. **AO3 often has no room for programs. How do we go on?**
   - A. Build the reader with the pace above and accept that an update may take hours or fail for a day.
   - B. Ask [AO3 Support](https://archiveofourown.org/support) first: describe BookWeave, its name and pace, and ask whether and how it may read. Only the owner can send this.
   - C. Let the user hand over a file: AO3's HTML download or a page saved in the browser. BookWeave builds and updates the book from it. No request by the program, but no automatic checks.
   - D. Leave AO3 out and begin with Ficbook.

   Recommended: A and C, with B before the first beta. The terms allow A and AO3 keeps servers for programs, but its answer is uncertain; C works whatever AO3 does. A letter costs little and may bring a better way.
2. **Who may open a BookWeave?** The terms forbid "an app that hosts" AO3 content.
   - A. Only people with an account on the owner's server, no public pages, stated in the README.
   - B. Leave it to whoever installs it.

   Recommended: A, and mention it in the letter to AO3.
3. **Adult works.** The site asks each visitor to confirm.
   - A. Each BookWeave user confirms once in the settings; without it such works are not loaded.
   - B. Ask for every work.
   - C. Never load them.

   Recommended: A. The program must not confirm on its own.
4. **Works only for registered users.**
   - A. Do not load them, say why, and accept a file from the user (1 C).
   - B. Let the user give BookWeave an AO3 login.

   Recommended: A. The authors chose to keep these works from visitors and programs, and a ban would hit the user's account.

## Not verified

- The Terms page on the site. Compare the quotes of I.C.7, I.F.5 and I.F.7 in a browser.
- Every work, chapter, series, tag and feed page: addresses, HTML, redirects and status codes are from the code only. Before the reader is planned in detail, one page of each kind has to be loaded or saved by hand.
- That a correction moves the time stamp on the live site. The code does it: saving a chapter raises the work's `minor_version`.
- How often the bot servers have room at other hours, whether they follow our guess at all, and whether the proposed pace works. The study covers one hour of one evening.
- AO3's own news about scraping (2023). The copy on the site of its parent organisation was refused as well (403).
- The owner's remark that AO3's EPUB download is broken. `/downloads/` is closed to programs; the replaced e-mail addresses are one known damage.
