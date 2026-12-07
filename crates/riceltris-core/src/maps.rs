use crate::board::{VISIBLE_HEIGHT, WIDTH, cell};
use crate::piece::PieceKind;

pub type Row = [u8; WIDTH];

pub const PRESETS: &[(&str, &str)] = &[
    ("Empty", ""),
    ("Cheese pit", "#########.|.#########|####.#####|######.###|##.#######|#######.##"),
    ("Tower", "....##....|....##....|...####...|...####...|..######..|..######..|.########.|.########."),
    ("Pyramid", "#........#|##......##|###....###|####..####"),
    ("TSD stairs", "LL........|L.........|L..OO.....|#..OO.####|##.#######|##.#######"),
    ("Checker", "#.#.#.#.#.|.#.#.#.#.#|#.#.#.#.#.|.#.#.#.#.#"),
    ("Well", "#########.|#########.|#########.|#########.|#########.|#########.|#########.|#########."),
    ("Rainbow", "IIIIJJJLL.|ZZOOSSTTT.|IIIIJJJLL.|ZZOOSSTTT."),
];

pub fn preset(name: &str) -> Option<&'static str> {
    PRESETS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|p| p.1)
}

pub fn preset_name(text: &str) -> Option<&'static str> {
    let rows = parse(text).ok()?;
    PRESETS.iter().find(|(_, t)| parse(t).ok().as_deref() == Some(&rows[..])).map(|p| p.0)
}

fn tile(c: char) -> Result<u8, String> {
    Ok(match c {
        '.' | ' ' | '_' | '0' => cell::EMPTY,
        '#' | 'X' | 'x' | 'G' | 'g' => cell::GARBAGE,
        'I' | 'i' => PieceKind::I as u8,
        'J' | 'j' => PieceKind::J as u8,
        'L' | 'l' => PieceKind::L as u8,
        'O' | 'o' => PieceKind::O as u8,
        'S' | 's' => PieceKind::S as u8,
        'T' | 't' => PieceKind::T as u8,
        'Z' | 'z' => PieceKind::Z as u8,
        other => return Err(format!("unknown map tile {other:?}: use . for empty, # for garbage or a piece letter")),
    })
}

pub fn parse(text: &str) -> Result<Vec<Row>, String> {
    let lines: Vec<&str> = text
        .split(['|', '\n', '/'])
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .collect();
    if lines.len() > VISIBLE_HEIGHT - 4 {
        return Err(format!("a map can be at most {} rows tall", VISIBLE_HEIGHT - 4));
    }
    let mut rows = Vec::with_capacity(lines.len());
    for line in lines {
        let chars: Vec<char> = line.chars().collect();
        if chars.len() != WIDTH {
            return Err(format!("every map row needs {WIDTH} tiles, {line:?} has {}", chars.len()));
        }
        let mut row = [cell::EMPTY; WIDTH];
        for (x, c) in chars.into_iter().enumerate() {
            row[x] = tile(c)?;
        }
        if row.iter().all(|&c| c != cell::EMPTY) {
            return Err(format!("map row {line:?} is already full"));
        }
        rows.push(row);
    }
    Ok(rows)
}

pub fn text(rows: &[Row]) -> String {
    rows.iter()
        .map(|r| {
            r.iter()
                .map(|&c| match c {
                    cell::EMPTY => '.',
                    cell::GARBAGE => '#',
                    k => PieceKind::from_u8(k).map_or('#', |p| p.letter()),
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("|")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_parse_and_round_trip() {
        for (name, t) in PRESETS {
            let rows = parse(t).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(parse(&text(&rows)).unwrap(), rows, "{name}");
            assert_eq!(preset_name(t), Some(*name));
        }
    }

    #[test]
    fn bad_maps_are_refused() {
        assert!(parse("##########").unwrap_err().contains("full"));
        assert!(parse("###").unwrap_err().contains("10 tiles"));
        assert!(parse("#########?").unwrap_err().contains("unknown"));
        assert!(parse(&vec!["#........."; 17].join("|")).is_err());
        assert_eq!(parse("#........#\n.........#\r\n").unwrap().len(), 2);
    }
}
