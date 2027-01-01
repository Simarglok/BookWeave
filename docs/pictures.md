# Pictures from other sites

Authors keep their pictures on sites of their own choice; AO3 has only the address. BookWeave loads such a picture when it may become the cover of the book. This is the one case in which the program asks an address that stands in the text of a work, so somebody else decides where it points.

## Which pictures

Only those at the beginning of the first chapter, before any text, at most five (`src/book/cover/offered.rs`). Pictures further on, in the notes or in later chapters are never loaded.

The reader [chooses](decisions.md): the book is ready at once with the drawn cover, the page offers the picture afterwards, and without a choice the drawn cover stays. An upright picture becomes the cover as it is. A wider one goes across the whole width of an upright cover, on the ground of the drawn one. Small pictures, strips and dividers are not offered (`src/book/cover/picture.rs`).

## How one is loaded

`src/pictures/` is the only code that does it; `web.rs` opens the connection, `address.rs` decides where to.

| Subject | Rule |
| --- | --- |
| Address | `https` only (`http` in the text becomes `https`), the usual port, no name or password in it. Never a site that BookWeave follows: those are asked only through their queue |
| Where it leads | Only public addresses. The name is looked up by BookWeave, every answer is checked, and the connection goes to exactly the addresses that were checked. So a name cannot change its address in between. Refused are this computer, the home network, and the neighbours of the computer's own public address. The public IPv4 address of a router is not known to BookWeave, so it is not among them |
| Redirects | At most five, each one checked like the first address |
| Proxy | If one is set in the environment, no picture is loaded: the proxy would look up the names, and nobody could check them |
| Limits | 20 MB and 90 seconds for everything together |
| What the other site sees | The name and version of BookWeave and the address of the internet connection. No cookies, no address of the work, nothing about the user |
| How often | Once. Again only when the address in the work changes, or after a failure: an hour, a day and a week later. A site that answers 429 or 503 is left alone for such a time with all its pictures, longer if it says so, and longer after each refusal in a row. Any other answer, or a month, ends the row |

A name server that gives made-up addresses, as some VPN programs do (`198.18.0.0/15`), leads to no picture. The drawn cover stays.

## What is kept

The loaded file is never put into a book or shown. `still.rs` decodes it within limits (25 million points, 100 MB once it is decoded, 16 000 points a side; JPEG, PNG, WebP or GIF by the content, not by the name) and writes a new JPEG, without the position and the other details a camera adds. `src/store/covers.rs` keeps that and the choice.

The WebP decoder believes the sizes a file states. So `webp.rs` first puts together a new file from the parts that are really there, and refuses images without loss of more than 4 MB, whose tables could fill the memory. While a picture is decoded it takes more than the 100 MB: a WebP file made for the purpose took almost 800 MB for a moment before it was refused. An attempt is counted before the picture is decoded, so one that ended the program would not do so at each start.
