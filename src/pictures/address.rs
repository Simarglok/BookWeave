//! Which addresses may be asked for a picture.
//!
//! An address in a work must not make BookWeave knock at the reader's own
//! computer, router or printer. A name can lead there as well, so [`Outside`]
//! looks at what the name gives, and the connection goes to exactly that: a
//! name that answers differently the next time changes nothing.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;
use url::Url;

/// The address as it is asked: https on its usual port. Like a browser, an old
/// `http` in a page is tried with https. None: it is not asked.
pub fn of_page(address: &str) -> Option<Url> {
    let mut url = Url::parse(address).ok()?;
    if url.scheme() == "http" {
        url.set_scheme("https").ok()?;
    }
    url.set_fragment(None);
    allowed(&url).then_some(url)
}

/// Also for the target of a redirect.
pub fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|h| !crate::sites::is_site(h))
}

#[derive(Debug)]
pub struct NotOutside;
impl fmt::Display for NotOutside {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an address of this computer or its network")
    }
}
impl std::error::Error for NotOutside {}

/// Looks up names, and refuses one that leads to this computer or its network,
/// also when only one of its addresses does.
#[derive(Debug, Default)]
pub struct Outside(DefaultResolver);

impl Resolver for Outside {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        if found
            .iter()
            .all(|a| is_outside(a.ip()) && !is_near(a.ip(), own_address(a.ip())))
        {
            Ok(found)
        } else {
            Err(ureq::Error::Other(Box::new(NotOutside)))
        }
    }
}

/// Whether the address belongs to the public internet.
pub fn is_outside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => outside_v4(ip),
        IpAddr::V6(ip) => outside_v6(ip),
    }
}

/// The blocks for special use that IANA lists, and everything from 224 on.
fn outside_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !matches!(
        (a, b, c),
        (0 | 10 | 127, _, _)
            | (100, 64..=127, _)
            | (169, 254, _)
            | (172, 16..=31, _)
            | (192, 0, 0 | 2)
            | (192, 88, 99)
            | (192, 168, _)
            | (198, 18..=19, _)
            | (198, 51, 100)
            | (203, 0, 113)
            | (224.., _, _)
    )
}

fn outside_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let v4 = |high: u16, low: u16| {
        let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
        outside_v4(Ipv4Addr::new(a, b, c, d))
    };
    match s {
        // An address of the old kind inside: that one counts.
        [0, 0, 0, 0, 0, 0xffff, high, low] => v4(high, low),
        // Networks that have only IPv6 reach the others this way.
        [0x64, 0xff9b, 0, 0, 0, 0, high, low] => v4(high, low),
        [0x2002, high, low, ..] => v4(high, low),
        // For special use, among them Teredo; and for examples.
        [0x2001, 0..=0x1ff, ..] | [0x2001, 0xdb8, ..] | [0x3fff, 0..=0xfff, ..] => false,
        _ => s[0] & 0xe000 == 0x2000,
    }
}

/// The address of this computer that a connection to `to` would come from.
/// Nothing is sent for it.
fn own_address(to: IpAddr) -> Option<IpAddr> {
    let any: IpAddr = match to {
        IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let socket = UdpSocket::bind((any, 0)).ok()?;
    socket.connect((to, 443)).ok()?;
    Some(socket.local_addr().ok()?.ip())
}

/// Whether `ip` is in the network of `own`. With IPv6 the devices at home have
/// public addresses too: one household gets 48 to 64 bits of its own.
pub fn is_near(ip: IpAddr, own: Option<IpAddr>) -> bool {
    match (ip, own) {
        (IpAddr::V4(a), Some(IpAddr::V4(b))) => a.octets()[..3] == b.octets()[..3],
        (IpAddr::V6(a), Some(IpAddr::V6(b))) => a.segments()[..3] == b.segments()[..3],
        _ => false,
    }
}
