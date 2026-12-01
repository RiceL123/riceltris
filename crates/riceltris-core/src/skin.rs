use crate::board::cell;
use crate::piece::PieceKind;

pub const GHOST_SLOT: usize = 0;
pub const TILE_SLOTS: usize = cell::GARBAGE as usize + 1;
const TETRIO_LEGACY_TILE_PX: f64 = 30.0;
const TETRIO_LEGACY_GAP_PX: f64 = 1.0;
const ASPECT_TOLERANCE: f64 = 0.05;

pub const BUILTIN_PREFIX: &str = "builtin:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockStyle {
    Glossy,
    Flat,
    Bevel,
    Outline,
    Neon,
    Gem,
    Rounded,
}

impl BlockStyle {
    pub fn name(self) -> &'static str {
        match self {
            BlockStyle::Glossy => "glossy",
            BlockStyle::Flat => "flat",
            BlockStyle::Bevel => "bevel",
            BlockStyle::Outline => "outline",
            BlockStyle::Neon => "neon",
            BlockStyle::Gem => "gem",
            BlockStyle::Rounded => "rounded",
        }
    }
}

pub struct BuiltinSkin {
    pub name: &'static str,
    pub style: BlockStyle,
    pub colors: [u32; TILE_SLOTS],
}

const ORIGINAL: [u32; TILE_SLOTS] =
    [0x787882, 0x50dce6, 0x5a6ef0, 0xf5a03c, 0xf0d746, 0x6ed75a, 0xb95adc, 0xeb505f, 0x787882];
const VIVID: [u32; TILE_SLOTS] =
    [0x6b7385, 0x4fd6e3, 0x4f6df0, 0xf59b3d, 0xf2d04b, 0x62d468, 0xb05de0, 0xef4f62, 0x6b7385];

pub const BUILTIN: &[BuiltinSkin] = &[
    BuiltinSkin { name: "Classic", style: BlockStyle::Flat, colors: ORIGINAL },
    BuiltinSkin { name: "Glossy", style: BlockStyle::Glossy, colors: VIVID },
    BuiltinSkin { name: "Outline", style: BlockStyle::Outline, colors: VIVID },
    BuiltinSkin {
        name: "Pastel",
        style: BlockStyle::Bevel,
        colors: [0x9aa0ad, 0xa0e7f0, 0xa8b4ff, 0xffc89a, 0xffe8a3, 0xb8f0b0, 0xdcb4f5, 0xffadb8, 0x9aa0ad],
    },
    BuiltinSkin {
        name: "Neon",
        style: BlockStyle::Neon,
        colors: [0x5a6070, 0x00f5ff, 0x3d6bff, 0xff8a00, 0xffe600, 0x39ff14, 0xd400ff, 0xff1744, 0x5a6070],
    },
    BuiltinSkin {
        name: "Gem",
        style: BlockStyle::Gem,
        colors: [0x555b6b, 0x1fb5c9, 0x2f4ad6, 0xe0701b, 0xe8b80c, 0x1fa64a, 0x8e2bc2, 0xc9182f, 0x555b6b],
    },
    BuiltinSkin {
        name: "Mono",
        style: BlockStyle::Bevel,
        colors: [0x4a5060, 0xd8dce4, 0xaeb4c0, 0xc3c8d2, 0xeceef2, 0x98a0ae, 0x8790a0, 0xb8bec9, 0x4a5060],
    },
    BuiltinSkin {
        name: "Pebble",
        style: BlockStyle::Rounded,
        colors: [0x6f7480, 0x7fd8e0, 0x7d8ff0, 0xf2ad6b, 0xf0d77a, 0x8fd88a, 0xc08ee0, 0xee7d8a, 0x6f7480],
    },
    BuiltinSkin {
        name: "Sunset",
        style: BlockStyle::Glossy,
        colors: [0x6c6f80, 0xffd166, 0xef476f, 0xf78c6b, 0xffe29a, 0x06d6a0, 0x9b5de5, 0xf15bb5, 0x6c6f80],
    },
];

pub fn builtin(name: &str) -> Option<&'static BuiltinSkin> {
    let name = name.strip_prefix(BUILTIN_PREFIX).unwrap_or(name);
    BUILTIN.iter().find(|s| s.name.eq_ignore_ascii_case(name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Piece(u8),
    Garbage,
    Ghost,
    Unused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinFormat {
    Jstris,
    TetrioLegacy,
}

const I: Tile = Tile::Piece(PieceKind::I as u8);
const J: Tile = Tile::Piece(PieceKind::J as u8);
const L: Tile = Tile::Piece(PieceKind::L as u8);
const O: Tile = Tile::Piece(PieceKind::O as u8);
const S: Tile = Tile::Piece(PieceKind::S as u8);
const T: Tile = Tile::Piece(PieceKind::T as u8);
const Z: Tile = Tile::Piece(PieceKind::Z as u8);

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

    pub fn detect(width: u32, height: u32) -> Option<Self> {
        if height == 0 {
            return None;
        }
        let ratio = width as f64 / height as f64;
        [SkinFormat::Jstris, SkinFormat::TetrioLegacy]
            .into_iter()
            .find(|f| (ratio - f.aspect_ratio()).abs() < ASPECT_TOLERANCE)
    }

    fn aspect_ratio(self) -> f64 {
        let tiles = self.tiles() as f64;
        match self {
            SkinFormat::Jstris => tiles,
            SkinFormat::TetrioLegacy => tiles * (TETRIO_LEGACY_TILE_PX + TETRIO_LEGACY_GAP_PX) / TETRIO_LEGACY_TILE_PX,
        }
    }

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

pub type TileRect = (u32, u32, u32);

pub fn tile_rects(format: SkinFormat, order: &[Tile], width: u32, height: u32) -> [Option<TileRect>; TILE_SLOTS] {
    let n = format.tiles();
    let (size, stride) = match format {
        SkinFormat::Jstris => (height.min(width / n), width / n),
        SkinFormat::TetrioLegacy => {
            let stride = width as f64 / n as f64;
            let tile_fraction = TETRIO_LEGACY_TILE_PX / (TETRIO_LEGACY_TILE_PX + TETRIO_LEGACY_GAP_PX);
            ((stride * tile_fraction).floor() as u32, stride.round() as u32)
        }
    };
    let mut out = [None; TILE_SLOTS];
    for (i, tile) in order.iter().enumerate().take(n as usize) {
        let slot = match tile {
            Tile::Ghost => GHOST_SLOT,
            Tile::Piece(k) => *k as usize,
            Tile::Garbage => cell::GARBAGE as usize,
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
