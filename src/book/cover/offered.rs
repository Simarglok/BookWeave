//! Which pictures of a work the author may have meant as its cover.
//!
//! AO3 has no field for a cover (docs/sites/ao3.md). Authors put the picture at
//! the beginning of the first chapter, so what stands there before any text
//! counts. A picture further on is an illustration.

use super::super::clean::web_address;
use super::super::soup::{parse, Node};

/// The most that are offered.
const MOST: usize = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Offered {
    /// With `http://` or `https://`, as the author gave it.
    pub address: String,
    /// The author's description; may be empty.
    pub about: String,
}

/// The pictures before the text of a chapter, each address once. `base` is the
/// address of the work.
pub fn offered(body: &str, base: &str) -> Vec<Offered> {
    let mut found = vec![];
    look(&parse(body), base, &mut found);
    found
}

/// False: the text has begun, or there are enough.
fn look(nodes: &[Node], base: &str, found: &mut Vec<Offered>) -> bool {
    nodes.iter().all(|node| match node {
        // A line of stars or dashes is no text yet.
        Node::Text(text) => !text.chars().any(char::is_alphanumeric),
        Node::El(el) if el.name == "img" => {
            let address = el.attr("src").and_then(|src| web_address(src, base));
            let address = address.filter(|a| !a.to_ascii_lowercase().starts_with("mailto:"));
            if let Some(address) = address {
                if found.iter().all(|f| f.address != address) {
                    let about = el.attr("alt").or(el.attr("title")).unwrap_or_default();
                    let about = about.split_whitespace().collect::<Vec<_>>().join(" ");
                    found.push(Offered { address, about });
                }
            }
            found.len() < MOST
        }
        Node::El(el) => look(&el.kids, base, found),
    })
}
