//! Block skins: where each block's tile sits in a skin image. Frontends load
//! the image themselves; this only maps tiles to riceltris cells, so image
//! skins made for other games can be dropped in.
//!
//! Supported image layouts (one horizontal strip of square tiles):
//! - **Jstris**: 9 tiles, no padding (any 9:1 image).
//! - **TETR.IO (legacy, before v6.1)**: 12 tiles of 30 px, each followed by a
//!   1 px gap (372x30, 12.4:1).
//!
//! The tile *order* of those formats isn't formally documented; the defaults
//! below are the commonly used ones, and a skin can override them with an
//! `order` list (see [`parse_order`]).

/// What a tile in a skin image shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    /// A piece kind's block: board byte 1..=7 (I J L O S T Z).
    Piece(u8),
    Garbage,
    Ghost,
    /// Present in the image but unused here (hold-locked, dark garbage, ...).
    Unused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinFormat {
    Jstris,
    TetrioLegacy,
}

// Board bytes: I=1 J=2 L=3 O=4 S=5 T=6 Z=7.
const I: Tile = Tile::Piece(1);
const J: Tile = Tile::Piece(2);
const L: Tile = Tile::Piece(3);
const O: Tile = Tile::Piece(4);
const S: Tile = Tile::Piece(5);
const T: Tile = Tile::Piece(6);
const Z: Tile = Tile::Piece(7);

impl SkinFormat {
    pub fn name(self) -> &'static str {
        match self {
            SkinFormat::Jstris => "jstris",
            SkinFormat::TetrioLegacy => "tetrio",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "jstris" => Some(SkinFormat::Jstris),
            "tetrio" | "tetrio-legacy" | "tetrio_legacy" => Some(SkinFormat::TetrioLegacy),
            _ => None,
        }
    }

    /// Guesses the layout from the image size.
    pub fn detect(width: u32, height: u32) -> Option<Self> {
        if height == 0 {
            return None;
        }
        let ratio = width as f64 / height as f64;
        if (ratio - 9.0).abs() < 0.05 {
            Some(SkinFormat::Jstris)
        } else if (ratio - 12.4).abs() < 0.05 {
            Some(SkinFormat::TetrioLegacy)
        } else {
            None
        }
    }

    /// Default tile order, left to right.
    pub fn default_order(self) -> Vec<Tile> {
        match self {
            SkinFormat::Jstris => vec![Tile::Ghost, Z, L, O, S, I, J, T, Tile::Garbage],
            SkinFormat::TetrioLegacy => {
                vec![Z, L, O, S, I, J, T, Tile::Ghost, Tile::Unused, Tile::Garbage, Tile::Unused, Tile::Unused]
            }
        }
    }

    fn tiles(self) -> u32 {
        match self {
            SkinFormat::Jstris => 9,
            SkinFormat::TetrioLegacy => 12,
        }
    }
}

/// "ghost z l o s i j t garbage" (or comma separated); `-` / `unused` skips a tile.
pub fn parse_order(s: &str) -> Option<Vec<Tile>> {
    let v: Option<Vec<Tile>> = s
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(|w| {
            Some(match w.to_ascii_lowercase().as_str() {
                "i" => I,
                "j" => J,
                "l" => L,
                "o" => O,
                "s" => S,
                "t" => T,
                "z" => Z,
                "garbage" | "g" | "gb" => Tile::Garbage,
                "ghost" | "shadow" => Tile::Ghost,
                "-" | "unused" | "x" => Tile::Unused,
                _ => return None,
            })
        })
        .collect();
    v.filter(|v| !v.is_empty())
}

/// Source rectangle (x, y, size) of each tile in an image of `width` x
/// `height`, indexed by board byte: 0 = ghost, 1..=7 = pieces, 8 = garbage.
/// `None` where the skin has no such tile.
pub fn tile_rects(format: SkinFormat, order: &[Tile], width: u32, height: u32) -> [Option<(u32, u32, u32)>; 9] {
    let n = format.tiles();
    let (size, stride) = match format {
        // Scale-independent: the strip is n equal squares.
        SkinFormat::Jstris => (height.min(width / n), width / n),
        // 30 px tiles + 1 px gap at 372x30; scaled versions keep the ratio.
        SkinFormat::TetrioLegacy => {
            let stride = width as f64 / n as f64;
            ((stride * 30.0 / 31.0).floor() as u32, stride.round() as u32)
        }
    };
    let mut out = [None; 9];
    for (i, tile) in order.iter().enumerate().take(n as usize) {
        let slot = match tile {
            Tile::Ghost => 0,
            Tile::Piece(k) => *k as usize,
            Tile::Garbage => 8,
            Tile::Unused => continue,
        };
        let x = match format {
            SkinFormat::TetrioLegacy => (i as f64 * width as f64 / n as f64).round() as u32,
            SkinFormat::Jstris => i as u32 * stride,
        };
        if out[slot].is_none() {
            out[slot] = Some((x, 0, size));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_formats() {
        assert_eq!(SkinFormat::detect(279, 31), Some(SkinFormat::Jstris));
        assert_eq!(SkinFormat::detect(270, 30), Some(SkinFormat::Jstris));
        assert_eq!(SkinFormat::detect(372, 30), Some(SkinFormat::TetrioLegacy));
        assert_eq!(SkinFormat::detect(744, 60), Some(SkinFormat::TetrioLegacy));
        assert_eq!(SkinFormat::detect(256, 256), None);
    }

    #[test]
    fn legacy_tetrio_rects() {
        let f = SkinFormat::TetrioLegacy;
        let r = tile_rects(f, &f.default_order(), 372, 30);
        assert_eq!(r[7], Some((0, 0, 30)), "Z is first");
        assert_eq!(r[1], Some((124, 0, 30)), "I is fifth");
        assert_eq!(r[0], Some((217, 0, 30)), "ghost is eighth");
        assert_eq!(r[8], Some((279, 0, 30)), "garbage is tenth");
    }

    #[test]
    fn jstris_rects_and_custom_order() {
        let f = SkinFormat::Jstris;
        let r = tile_rects(f, &f.default_order(), 270, 30);
        assert_eq!(r[0], Some((0, 0, 30)));
        assert_eq!(r[8], Some((240, 0, 30)));
        let order = parse_order("i, o, t, s, z, j, l, garbage, ghost").unwrap();
        let r = tile_rects(f, &order, 270, 30);
        assert_eq!(r[1], Some((0, 0, 30)));
        assert_eq!(r[0], Some((240, 0, 30)));
        assert!(parse_order("i o banana").is_none());
    }
}
