//! E-mail addresses that Cloudflare has replaced.
//!
//! Cloudflare, which stands before AO3, writes "[email protected]" where the
//! text has an address or something that looks like one, and keeps the
//! address in `data-cfemail` or behind `/cdn-cgi/l/email-protection#`: the
//! first byte is a key, the others are the address XOR the key.

use super::tree;
use crate::book::soup::Node;

const DATA: &str = "data-cfemail";
const LINK: &str = "/cdn-cgi/l/email-protection";

/// Puts the addresses back where the page still holds them.
pub fn restore(nodes: &mut [Node]) {
    for node in nodes {
        let Node::El(e) = node else { continue };
        if let Some(address) = e.attr(DATA).and_then(decode) {
            *node = Node::Text(address);
            continue;
        }
        for (name, value) in &mut e.attrs {
            let hidden = value
                .split_once(LINK)
                .and_then(|(_, r)| r.strip_prefix('#'));
            if let (true, Some(address)) = (name == "href", hidden.and_then(decode)) {
                *value = format!("mailto:{address}");
            }
        }
        restore(&mut e.kids);
    }
}

/// Is an address still missing after [`restore`]?
pub fn damaged(nodes: &[Node]) -> bool {
    let left = |href: &str| href.contains(LINK);
    let marked = tree::find(nodes, &|e| {
        e.attr(DATA).is_some() || e.attr("href").is_some_and(left)
    });
    marked.is_some() || tree::text(nodes).contains("[email protected]")
}

fn decode(hex: &str) -> Option<String> {
    let hex = hex.trim();
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) || !hex.len().is_multiple_of(2) {
        return None;
    }
    let byte = |i| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).filter_map(byte).collect();
    let (key, rest) = bytes.split_first()?;
    let address = String::from_utf8(rest.iter().map(|b| b ^ key).collect()).ok()?;
    (address.contains('@') && !address.contains(char::is_control)).then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::soup;

    fn after(html: &str) -> (String, bool) {
        let mut nodes = soup::parse(html);
        restore(&mut nodes);
        (tree::html(&nodes), damaged(&nodes))
    }

    #[test]
    fn addresses() {
        // The key is 0x2a.
        assert_eq!(
            decode("2a4743584b6a424b5848455f58044f524b475a464f").as_deref(),
            Some("mira@harbour.example")
        );
        let text = "<p>Write to <a href=\"/cdn-cgi/l/email-protection\" class=\"__cf_email__\" data-cfemail=\"2a4b6a48\">[email&#160;protected]</a>!</p>";
        assert_eq!(after(text), ("<p>Write to a@b!</p>".into(), false));
        let link = "<a href=\"https://archiveofourown.org/cdn-cgi/l/email-protection#2a4b6a48\"><span class=\"__cf_email__\" data-cfemail=\"2a4b6a48\">[email&#160;protected]</span></a>";
        assert_eq!(
            after(link),
            ("<a href=\"mailto:a@b\">a@b</a>".into(), false)
        );
    }

    #[test]
    fn lost_addresses() {
        for html in [
            "<p>To [email&#160;protected]</p>",
            "<p>To <b>[email</b> protected]</p>",
            "<span data-cfemail=\"\">x</span>",
            "<span data-cfemail=\"2a4\">x</span>",
            "<span data-cfemail=\"zz\">x</span>",
            "<span data-cfemail=\"2aéé\">x</span>",
            // No "@" inside.
            "<span data-cfemail=\"2a4b\">x</span>",
            "<a href=\"/cdn-cgi/l/email-protection\">x</a>",
        ] {
            assert!(after(html).1, "{html}");
        }
        assert!(!after("<p>[email] protected</p>").1);
    }
}
