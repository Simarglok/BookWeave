# Ficbook

What BookWeave may and can read on [ficbook.net](https://ficbook.net). As of 27 December 2026, from issue #4.

**Result: BookWeave must not read Ficbook automatically at the moment.** The user agreement forbids automated programs without special permission (3.2.6), and the site answers a program that names itself honestly with a security check. A module for Ficbook pages can be planned only after Ficbook has given permission. What remains without it are files the user has downloaded.

How sure each statement is:

- **Seen**: in an answer the site gave to this study. There were two requests, see [Pace](#pace).
- **Owner's copy**: the owner opened the page in a browser on 27 December 2026 and passed on its text.
- **Index**: the text of the site's page as a web search showed it on 27 December 2026. The page itself was not opened. The wording can be shortened or older than the live page.
- **Source**: somebody else says so, with a link.
- **Assumed**: a conclusion of this study.

## Rules

### User agreement

Address: `https://ficbook.net/agreement`. Owner's copy, 27 December 2026, read in full. The text names no date of its edition; the footer says 2009-2026. Under 2.4 it can change without notice, so read it again before any work on a module.

What a user must not do (3.2):

| Clause | Russian | English |
| --- | --- | --- |
| 3.2.6 | «использовать без специального на то разрешения Компании автоматизированные программы для сбора информации на Веб-Сайте или взаимодействия с Веб-Сайтом и его сервисами» | to use, without special permission of the Company, automated programs to collect information on the Website or to interact with the Website and its services |
| 3.2.10 | «использовать какие-либо устройства, программное обеспечение или методики для вмешательства или попытки вмешательства в работу Веб-сайта» | to use any devices, software or methods to interfere or try to interfere with the work of the Website |
| 3.2.12 | «копировать, воспроизводить, передавать и публиковать иным образом любое содержание настоящего Веб-сайта, за исключением собственных литературных произведений, в том числе любой текст, графику, кнопки, программное обеспечение, без прямого письменного разрешения Компании, кроме случаев, разрешенных нормативными актами» | to copy, reproduce, transmit or otherwise publish any content of this Website, except one's own literary works, including any text, graphics, buttons, software, without direct written permission of the Company, except in cases allowed by law |
| 3.2.13 | «встраивать, «отзеркаливать» и внедрять любые части настоящего Веб-Сайта в другой веб-сайт иным образом без предварительного письменного разрешения Компании» | to embed, "mirror" or otherwise build any parts of this Website into another website without prior written permission of the Company |

Other clauses that matter:

- 2.4: «Настоящие Правила могут быть изменены и/или дополнены Компанией в одностороннем порядке без какого-либо специального уведомления.» (The Company may change or extend these Rules on its own, without special notice.)
- 4.4, on the works of the authors: «без их письменного разрешения данные объекты не могут быть использованы каким-либо образом, в том числе в коммерческих целях, кроме непосредственного прочтения самим Пользователем на Веб-Сайте в информационных целях и сохранения для личного пользования» (without their written permission these objects may not be used in any way, including for commercial purposes, except for reading by the User directly on the Website for information, and saving for personal use).
- 4.7: «Любые несанкционированные загрузки, распространение и прочее копирование и\или изменение вышеуказанных объектов авторского права могут стать нарушением действующих нормативных актов» (any unauthorized downloads, distribution and other copying and/or changing of the above objects of copyright may violate the law). Whether "the above" includes the works of the authors is unclear: 4.5 and 4.6, just before, are about the Company's own material.
- 6.3.b: the user must not give the login and password to third parties.

The agreement names no limits on requests or downloads.

### Download pages

Address: `https://ficbook.net/readfic/<work>/download`. Index, sense only: the files are for personal use; passing them on without the author's consent is forbidden and can lead to a blocked account.

### Site rules

Address: `https://ficbook.net/rules`. Read in full by the coordinator of this study from the owner's copy, 27 December 2026. They cover what may be published (works, articles, requests, reviews, messages, images, badges) and raising activity figures artificially. Nothing was found on reading by programs, downloads or limits on requests, so there is no sentence to quote. To the program the page answered with a security check (seen).

### robots.txt

Address: `https://ficbook.net/robots.txt`. Seen, 27 December 2026, 17:38 UTC; last changed on 22 December 2026. There is one group, `User-agent: *`, and no `Crawl-delay`. The lines that matter here:

```text
Allow: /fanfiction/*?p=*
Allow: /tags?p=*
Disallow: *sort=*
Disallow: *filter*
Disallow: *find*
Disallow: *search*
Disallow: *download*
Disallow: *login*
Disallow: *p=*
Disallow: /*?*
Disallow: *printfic*
Sitemap: https://ficbook.net/sitemap.xml
```

Further pages of a fandom's list are allowed (`/fanfiction/*?p=*`), further pages of a tag are not. The file does not name `/readfic/`, `/series/` or `/tags/`. It is no permission: the agreement is stricter, and the stricter one applies.

## What is allowed

| Planned feature | `robots.txt` | User agreement | For BookWeave |
| --- | --- | --- | --- |
| A work and its list of chapters | Allowed | Forbidden without permission (3.2.6) | No |
| The text of a chapter | Allowed, one page per chapter | Forbidden without permission (3.2.6) | No |
| A series | Allowed without a query | Forbidden without permission (3.2.6) | No |
| New works of a tag | First page allowed; further pages, sorting, filters and search are not | Forbidden without permission (3.2.6) | No |
| Ready EPUB or FB2 files of the site, loaded by BookWeave | Forbidden (`*download*`) | Forbidden without permission (3.2.6) | No |
| A file the user has downloaded in the browser, given to BookWeave | Does not apply: no request by a program | Saving for oneself is allowed (4.4) | Yes (assumed) |

4.4 allows saving for personal use but does not lift 3.2.6: how something is saved still matters. The book stays with the user; BookWeave must not publish or share it (3.2.12, 4.4).

A script or an extension that collects the pages in the user's browser is an automated program too (assumed). It is not a way out.

## Addresses and IDs

None of these pages was opened. Unless marked otherwise the source is the Ficbook reader of [FanFicFare](https://github.com/JimmXinu/FanFicFare/blob/639a1fefbd9fbd9c04b109715f9e360620fe9369/fanficfare/adapters/adapter_ficbooknet.py) (Apache License 2.0), at the commit of 10 November 2026. They would be used only with permission.

| What | Address | ID |
| --- | --- | --- |
| Work | `/readfic/<work>` | `<work>`: a number for older works, a UUID for newer ones. Keep it as text |
| Chapter | `/readfic/<work>/<chapter>` | `<chapter>`: a number, also in works with a UUID |
| Series | Linked from the work after «Серия:». Assumed: `/series/<number>` | The last part of the address (assumed) |
| Tag | Linked from the work as `/tags/<tag>` | The last part of the address |
| Fandom | `/fanfiction/<group>/<fandom>` (the last part is assumed) | The path |

- The work's page lists the chapters in `ul.list-of-fanfic-parts`, each with its address and a date. The text of a chapter is in `#content`.
- **A work of one part has no such list**, so the page gives no chapter ID there, as far as FanFicFare reads it. The reader would have to call this chapter "the only one of this work" and connect it with the first ID when a second chapter appears. Otherwise the first chapter would be added twice.
- The work's page does not give the number of the work in its series. That needs the page of the series.
- New works of a tag: only the first page without a query is open to programs under `robots.txt`. How many works it shows and in which order is not known. A tag that gets more new works between two checks than fit on one page would lose some.

## Changes

[The decision](../decisions.md): new text under the same ID is a correction, a new ID is a new chapter.

- **New chapter**: yes. The IDs in the list are enough, one request per work, except for works of one part (above).
- **Corrected chapter**: the ID allows the decision to be applied, but whether the list shows that a text was changed is not known. FanFicFare reads one date per chapter; it can be the date of publication, which a correction would not move. Safe is only comparing the saved text with a newly loaded one, which costs one request per chapter.
- **Deleted chapter**: its ID is missing from the list. The saved text stays.
- **Only one chapter is left**: the list presumably disappears, as for every work of one part. A missing list counts as "one part" only if the text (`#content`) is there. If several chapters were saved before, all of them stay, the remaining one is found by comparing the text, and the user is told.
- A security check, an error or a page with neither a list nor a text is never "no chapters".

With files the user has downloaded, it is not known whether they contain chapter IDs. See [question 2](#questions-for-the-owner).

## Login and age

- **Reading** works without an account, **downloading** files needs one, says a third-party page shown by the search (sense only, not checked). How often a file can be downloaded is limited: 10 times in 24 hours, 100 with a paid account, says the description of a [user script](https://greasyfork.org/en/scripts/436224-ficbook-notifications-improvement). Ficbook's own statement was not found.
- **Age**: FanFicFare expects a block `#adultCoverWarning` on the work's page. It removes the block only if its user has confirmed being an adult, and stops otherwise. So the page behind it seems to be complete (assumed). A user's guide on the site says a window asks for the age, usually once (index).
- BookWeave would not confirm an age by itself. The user would confirm it once in the settings, and without that such a work is reported as "needs an age confirmation".
- Whether some works are shown only to signed-in users is not known. Such a work would be reported as "needs a login". BookWeave does not sign in and does not ask for the password (6.3.b).

## Pace

### What the site did

Both requests were sent on 27 December 2026, 59 seconds apart, without cookies, with the User-Agent `BookWeave/0.0 (self-hosted EPUB builder; site study)`.

| Time (UTC) | Address | Answer |
| --- | --- | --- |
| 17:38:53 | `/robots.txt` | 200 |
| 17:39:52 | `/rules` | **403**, header `cf-mitigated: challenge`, page «Проверка безопасности» |

The page says «Пожалуйста, завершите проверку безопасности для доступа к сайту» (please complete the security check to get access to the site) and requires JavaScript and cookies. This is a Cloudflare check for browsers. The study stopped there; the planned pages of a work, a chapter, a series and a tag were not requested.

The pace is hardly the cause (assumed): this was the first ordinary page, a minute after `robots.txt`. FanFicFare's author [wrote in September 2025](https://github.com/JimmXinu/FanFicFare/issues/1248) that Ficbook works for that program only through pages opened in a real browser. BookWeave does not do this.

### If Ficbook gives permission

What Ficbook asks for comes first. Without other numbers:

- One request at a time, 20 seconds between requests; each subscription checked once a day, spread over the day. Reason: `robots.txt` names no pace, and the only limit found is a report of [429 when chapters are loaded in a row](https://github.com/kaihotabito/figbook-downloader), where the advice is to wait 1 to 2 minutes (cited only for this report). 20 seconds is a cautious guess, not a measured limit. A work with 60 chapters takes 20 minutes, which is fine in the background.
- After 429 or 503: stop everything for this site and wait for the longer of `Retry-After` and the program's own pause. This pause is 10 minutes at first and doubles each time up to 24 hours. Continue with a single request. Reason: 10 minutes is well above the reported 1 to 2, and doubling keeps a busy site free of repeats.
- After 403 or a security check, recognised by `cf-mitigated: challenge` whatever the status: stop for this site, do not retry by itself, and tell the user. Reason: waiting does not solve it, and repeating looks like an attack.
- In all these cases the saved book stays as it is, and the user sees that the site is busy or closed.

## From BookSplice

Looked at in BookSplice at commit `adf8573`.

- `src/html.rs`, `xhtml()`: turns messy HTML into XHTML and drops scripts and form controls; text inside a form stays. Fits as it is.
- `src/webpage.rs`, `archive()`: built for AO3 downloads (`#x-preface`, `#x-chapters`). Nothing in it fits Ficbook.
- `src/webpage.rs`, `sheet()`: keeps `white-space` from styles inside the file. Ficbook separates paragraphs with line breaks and `white-space: pre-wrap` from the site's own stylesheet ([source](https://github.com/JimmXinu/FanFicFare/blob/639a1fefbd9fbd9c04b109715f9e360620fe9369/fanficfare/defaults.ini)). Taken over unchanged, all paragraphs of a chapter would run together. They have to become `<p>` first.
- `src/epub.rs` reads EPUB files, which importing a downloaded file needs.

## Questions for the owner

**1. How does BookWeave go on with Ficbook?** Clause 3.2.6 and the security check rule out the planned reader.

- A. Ask Ficbook for permission (`support@ficbook.net`, the address on its pages): what the program is, one request at a time, for personal use, and whether there is an official way for programs. No automatic reading until it is given.
- B. The user saves the work in their own browser and gives the file to BookWeave, which updates the book from it and keeps deleted chapters. BookWeave sends nothing to Ficbook, so 3.2.6 does not apply to it, and 4.4 allows saving for personal use. 3.2.12 forbids copying any content without permission; this study takes 4.4 as the more specific clause for works (assumed; no lawyer was asked). The file is the site's own EPUB or FB2 download; a saved web page would hold only one chapter and is not meant. The price: the user has to notice new chapters and save each time. Unknown: which formats and how many files a day an account gets, and whether a file holds the IDs of the work and its chapters (question 2).
- C. BookWeave loads works through a third-party download service. This is automated collection through someone else, without the permission 3.2.6 asks for. It would also get around the security check (assumed), and tell the service what the user reads.
- D. Leave Ficbook out and do only AO3 for now.

Recommendation: **A, and B until there is an answer**; B stays if the answer is no. Not C. The letter costs little and only the owner can send it. B is best built after AO3.

**2. How are chapters recognised in downloaded files, if these contain no chapter IDs?** The decision on corrections and new chapters needs IDs. Without the ID of the work in the file, the user also has to say once which book it belongs to.

- A. By order and title; when that is not clear, BookWeave asks the user.
- B. Each file replaces the whole book. Simple, but it breaks the decision that deleted text is kept.

Recommendation: **A**, after looking at one file the owner has downloaded. If it holds IDs, the question falls away. The file must not get into the repository.

**3. New works by tag and series on Ficbook?** Not possible without permission.

- A. Leave it out for Ficbook; the user follows authors and works with the notifications of Ficbook itself.
- B. Ask for it in the same letter.

Recommendation: **B**, and A until there is an answer.

## Not verified

- The date of the agreement's edition. The study did not see the live page itself, only the owner's copy.
- The FAQ and the text of the download pages: only known from the index.
- Everything on pages of works, chapters, series and tags, including the dates of chapters, works for signed-in users and the age window.
- Whether the security check comes on every page and from every network. One page was requested, from one network.
- What Ficbook's downloaded files contain, and the limit on downloads.
- The pace: nothing was measured.
