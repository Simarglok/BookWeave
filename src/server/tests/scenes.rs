//! Invented pictures of authors, for trying the page by hand.

use crate::pictures::{still, Trouble, Web};
use image::{Rgb, RgbImage};

/// The element an author puts before the text. `name` is "WIDTHxHEIGHT-COLOUR".
pub fn element(name: &str) -> String {
    format!("<p align=\"center\"><img src=\"https://p.example/{name}.pnj\" alt=\"Cover\"></p>")
}

/// Draws what the name of the file says: a moon over the sea.
pub struct Scenes;

impl Web for Scenes {
    fn load(&self, address: &str) -> Result<Vec<u8>, Trouble> {
        let none = || Trouble {
            why: "HTTP 404".into(),
            again: None,
            busy: false,
            useless: false,
        };
        let name = address.rsplit('/').next().and_then(|n| n.split_once('-'));
        let (size, colour) = name.ok_or_else(none)?;
        let (w, h) = size.split_once('x').ok_or_else(none)?;
        let (w, h): (u32, u32) = (w.parse().unwrap(), h.parse().unwrap());
        let (high, low) = match colour {
            "dusk.pnj" => ([40, 30, 84], [244, 150, 108]),
            "sea.pnj" => ([14, 54, 84], [152, 214, 204]),
            _ => ([60, 20, 30], [240, 196, 120]),
        };
        let (wide, tall) = (w as f32, h as f32);
        let size = wide.min(tall);
        let picture = RgbImage::from_fn(w, h, |x, y| {
            let (x, y) = (x as f32, y as f32);
            let mix = |a: [i32; 3], b: [i32; 3], t: f32| {
                [0, 1, 2].map(|i| (a[i] as f32 + (b[i] - a[i]) as f32 * t) as i32)
            };
            let moon = ((x - wide * 0.68).powi(2) + (y - tall * 0.34).powi(2)).sqrt();
            let wave = tall * 0.7 + (x / size * 9.0).sin() * size * 0.02;
            let colour = if y > wave {
                let stripe = ((y - wave) / size * 40.0 + (x / size * 6.0).sin()).sin();
                mix(low, high, 0.75 + stripe * 0.15)
            } else if moon < size * 0.16 {
                [255, 246, 222]
            } else {
                mix(high, low, y / tall)
            };
            Rgb(colour.map(|c| c.clamp(0, 255) as u8))
        });
        still::jpeg(&picture).ok_or_else(none)
    }
}
