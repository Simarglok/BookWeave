# Pictures from other sites

Authors keep their pictures on sites of their own choice; AO3 has only the address. BookWeave loads the pictures of a saved work for its book: to stand in the text, and to be offered as the cover. This is the one case in which the program asks an address that stands in the text of a work, so somebody else decides where it points.

## Which pictures

**In the text.** All pictures in the chapters, summaries and notes of the book (`src/book/media.rs`), also in chapters that are gone from the site. They are looked for whenever the work is saved, in the text that is saved; for works of earlier versions once, at the first start, without asking their site again.

- The book never waits: it is ready at once, with the description and a link in place of each picture. When no other picture of the work is about to come, it is built anew, once (`src/pictures/loader.rs`), while the library is free for the page.
- A picture stands at its place, whole, never wider than the page and never higher than the screen. The width and the small height the author gives are kept. The description is that of the author. The same picture at several addresses is one file in the book.
- Pictures alone are no new chapter, no correction and no notification. Files and anchors of the chapters stay. But the work counts as saved anew, so that a file the reader has saved before is an older book: `changed` in the [API](api.md).
- A saved picture stays as long as its address stands in a text of the book, whatever becomes of its site. When the author corrects the chapter and the address goes, the picture goes too.
- A work has at most 300 pictures, and together they have at most 50 MB as they are kept (`src/store/illustrations.rs`). Those that stand first in the book go first. When one is too many, it is left out with all that have not come yet, and nothing more is asked for; the page tells the reader how many. A book of such a work has below 60 MB with an ordinary text; Send to Kindle takes 200 MB. Building it holds four copies of the pictures in the memory, 200 MB.

**As the cover.** Only those at the beginning of the first chapter, before any text, at most five (`src/book/cover/offered.rs`). They stand in the text as well, also the chosen one: that is the author's place for them, and the cover is no page of the book. Each address is asked for once for both.

The reader [chooses](decisions.md): the book is ready at once with the drawn cover, the page offers the picture afterwards, and without a choice the drawn cover stays. An upright picture becomes the cover as it is. A wider one goes across the whole width of an upright cover, on the ground of the drawn one. Small pictures, strips and dividers are not offered (`src/book/cover/picture.rs`).

The reader can switch the loading of all pictures off in the settings. What is there stays in the books.

## How one is loaded

`src/pictures/` is the only code that does it; `web.rs` opens the connection, `address.rs` decides where to.

| Subject | Rule |
| --- | --- |
| Address | `https` only (`http` in the text becomes `https`), the usual port, no name or password in it. Never a site that BookWeave follows: those are asked only through their queue |
| Where it leads | Only public addresses. The name is looked up by BookWeave, every answer is checked, and the connection goes to exactly the addresses that were checked. So a name cannot change its address in between. Refused are this computer, the home network, and the neighbours of the computer's own public address. The public IPv4 address of a router is not known to BookWeave, so it is not among them |
| Redirects | At most five, each one checked like the first address |
| Proxy | If one is set in the environment, no picture is loaded: the proxy would look up the names, and nobody could check them |
| Limits | 20 MB and 90 seconds for everything together |
| One after the other | One request at a time for all sites together, with 3 seconds between two. First the covers on offer, then the first pictures of all works, then the second ones, so that a work with many does not hold up the others |
| What the other site sees | The name and version of BookWeave and the address of the internet connection. No cookies, no address of the work, nothing about the user |
| How often | Once. Again only when the address in the work changes, or after a failure: an hour, a day and a week later. A site that answers 429 or 503 is left alone for such a time with all its pictures, longer if it says so, and longer after each refusal in a row. Any other answer, or a month, ends the row. A picture of the text is then tried once more with each update of its work, but not within an hour of the last attempt, and not when the file itself was at fault: too large, or a picture that cannot be read. Several works with the same address share one request |

A name server that gives made-up addresses, as some VPN programs do (`198.18.0.0/15`), leads to no picture. The drawn cover and the links stay.

## What is kept

The loaded file is never put into a book or shown. `still.rs` decodes it within limits (25 million points, 100 MB once it is decoded, 16 000 points a side; JPEG, PNG, WebP or GIF by the content, not by the name) and writes a new JPEG of at most 1600 by 2400 points, without the position and the other details a camera adds. Of a moving picture it is the first image, and what shows through is white. The database keeps what is known of it: `src/store/loading.rs` says what is asked for next, `covers.rs` has the offers and the choice, `illustrations.rs` the pictures of the text. Removing a work removes them; one that comes later finds no row any more. There is no limit for all works together.

The JPEG itself is a file in `pictures/SITE.ID/` in the data folder (`src/store/picture_files.rs`), and the database has its name. So the copy of the database that a new version makes in `backups/` before it changes the tables holds no pictures.

- The file is whole on the disk before the database names it, and is deleted only after the database has forgotten it. A stop in between leaves at most a file too many; it goes when the work is saved the next time, or with the work.
- The name is made from the address and the content. So a damaged file is noticed when it is read, and a file that the database does not know, as after a stop or with an older copy of the database, is found by its address without asking its site, also when the reader has switched the loading off.
- A missing or damaged file stops neither the start nor a book. The book has the description and the link, the picture is loaded again as if for the first time, and then the book is built anew. A chosen cover stays chosen; until it is back, the book has the drawn one. If the site does not have the picture any more, it is lost. A file that only cannot be read just now, as when another program has it open, stays known: a book that had to be built without it is built anew an hour later. If it still cannot be read the hour after, the picture is loaded again.
- A picture that came but could not be kept, as on a full disk, is tried again after an hour, and the attempt does not count. From then on no site is asked until the disk takes a file again.

The WebP decoder believes the sizes a file states. So `webp.rs` first puts together a new file from the parts that are really there, and refuses images without loss of more than 4 MB, whose tables could fill the memory. While a picture is decoded it takes more than the 100 MB: a WebP file made for the purpose took almost 800 MB for a moment before it was refused. An attempt is counted before the picture is decoded, so one that ended the program would not do so at each start.
