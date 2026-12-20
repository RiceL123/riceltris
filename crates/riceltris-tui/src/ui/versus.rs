//! The versus announcement: while the countdown before a game against Cold Clear or other people
//! runs, two plates slide in across the middle of the screen, you on the left and who you play on
//! the right, with a big VS on the slanted seam between them; they slide out again before GO.

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use riceltris_bot::{BotConfig, MAX_NODES_PER_MOVE};
use riceltris_core::GameState;

use crate::App;

const PLAYER: Color = Color::Rgb(150, 160, 255);
const OPPONENT: Color = Color::Rgb(255, 105, 105);
const PLAYER_BG: Rgb = (22, 24, 46);
const OPPONENT_BG: Rgb = (46, 16, 20);
const SEAM: Color = Color::Rgb(255, 230, 140);
const NAME: Color = Color::Rgb(240, 240, 250);
const DETAIL: Color = Color::Rgb(220, 190, 195);
const DIGIT: Color = Color::Rgb(255, 205, 70);

type Rgb = (u8, u8, u8);

/// When the plates are in; and when the VS drops, lands and flashes, and the lines type out.
const SLIDE_IN_MS: f64 = 260.0;
const VS_FROM_MS: f64 = 180.0;
const VS_LAND_MS: f64 = 330.0;
const VS_FLASH_MS: f64 = 90.0;
const TEXT_FROM_MS: f64 = 260.0;
const TEXT_STAGGER_MS: f64 = 50.0;
const TYPE_MS: f64 = 90.0;
/// The plates start out this long before the countdown ends, and are gone this long before.
const OUT_FROM_END_MS: f64 = 600.0;
const GONE_FROM_END_MS: f64 = 250.0;

const VS_ROWS: [[&str; 2]; 5] = [
    ["██   ██", "▄█████"],
    ["██   ██", "██    "],
    ["▀██ ██▀", "▀████▄"],
    [" ▀███▀ ", "    ██"],
    ["  ▀█▀  ", "█████▀"],
];

/// Who is playing whom, as the plates spell it out.
#[derive(Clone, Debug, PartialEq)]
pub struct Matchup {
    pub you: String,
    pub label: String,
    pub name: String,
    pub lines: Vec<String>,
}

/// The matchup of the countdown on screen, and how far into it we are, in ms of game time (so
/// the announcement holds still while the menu pauses the game). None outside a versus countdown.
pub fn current(app: &App) -> Option<(Matchup, f64, f64, u32)> {
    if !app.settings.versus_intro || app.replay.is_some() || app.practice.is_some() {
        return None;
    }
    let game = app.game();
    if game.state() != GameState::Countdown {
        return None;
    }
    let digit = game.countdown()?;
    let c = game.config();
    let total = c.countdown_steps as f64 * c.countdown_step_ms;
    let t = game.steps() as f64 * c.step_ms;
    let matchup = match &app.online {
        Some(o) => {
            let others = o.others();
            let you = o.focus().map(|p| o.room.player_name(p)).unwrap_or_default();
            let names: Vec<String> = others.iter().map(|&p| o.room.player_name(p)).collect();
            room_matchup(&you, &o.room.mode().name(), &names)?
        }
        None => {
            app.bot.as_ref()?;
            let s = &app.settings;
            bot_matchup(&s.name, s.bot_turn_based, s.bot_pps, s.cold_clear.think_ms, &s.cold_clear.config)
        }
    };
    Some((matchup, t, total, digit))
}

fn you(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() { "YOU".into() } else { name.to_uppercase() }
}

/// You against Cold Clear, with how it is tuned: its pace, its think time, how far it searches
/// and whether its weights are its own.
pub fn bot_matchup(name: &str, turn_based: bool, pps: f64, think_ms: f64, config: &BotConfig) -> Matchup {
    let pace = if turn_based { "TURN-BASED".into() } else { format!("REAL-TIME · {pps:.1} PPS") };
    let changed = changed_weights(config, &BotConfig::default());
    let weights = if changed == 0 { "WEIGHTS DEFAULT".into() } else { format!("WEIGHTS CUSTOM · {changed} CHANGED") };
    Matchup {
        you: you(name),
        label: "BOT".into(),
        name: "COLD CLEAR".into(),
        lines: vec![pace, format!("THINK {think_ms:.0} MS"), format!("SEARCH {}", nodes(config.node_limit)), weights],
    }
}

/// You against the others in the room: one by name, several by the room's mode and their names.
pub fn room_matchup(you_name: &str, mode: &str, others: &[String]) -> Option<Matchup> {
    let you = you(you_name);
    match others {
        [] => None,
        [one] => Some(Matchup { you, label: "OPPONENT".into(), name: one.to_uppercase(), lines: vec![] }),
        many => {
            let mut lines: Vec<String> = many.iter().take(4).map(|n| n.to_uppercase()).collect();
            if many.len() > 4
                && let Some(last) = lines.last_mut()
            {
                last.push_str(&format!("  +{}", many.len() - 4));
            }
            Some(Matchup { you, label: mode.to_uppercase(), name: format!("{} OPPONENTS", many.len()), lines })
        }
    }
}

fn nodes(limit: u64) -> String {
    let n = if limit == 0 { MAX_NODES_PER_MOVE } else { limit.min(MAX_NODES_PER_MOVE) };
    match n {
        n if n >= 1_000_000 && n % 1_000_000 == 0 => format!("{}M", n / 1_000_000),
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n % 1000 == 0 => format!("{}k", n / 1000),
        n => format!("{:.1}k", n as f64 / 1000.0),
    }
}

/// How many of the bot's numbers, other than its search limit, differ from the defaults.
fn changed_weights(config: &BotConfig, default: &BotConfig) -> usize {
    fn diff(a: &serde_json::Value, b: &serde_json::Value) -> usize {
        use serde_json::Value::{Array, Object};
        match (a, b) {
            (Object(a), Object(b)) => {
                a.iter().filter(|(k, _)| *k != "node_limit").map(|(k, v)| b.get(k).map_or(1, |w| diff(v, w))).sum()
            }
            (Array(a), Array(b)) if a.len() == b.len() => a.iter().zip(b).map(|(v, w)| diff(v, w)).sum(),
            (Array(a), Array(_)) => a.len(),
            (a, b) => usize::from(a != b),
        }
    }
    match (serde_json::to_value(config), serde_json::to_value(default)) {
        (Ok(a), Ok(b)) => diff(&a, &b),
        _ => 0,
    }
}

fn ease_out(p: f64) -> f64 {
    1.0 - (1.0 - p.clamp(0.0, 1.0)).powi(3)
}

fn ease_in(p: f64) -> f64 {
    p.clamp(0.0, 1.0).powi(3)
}

fn rgb(c: Rgb) -> Color {
    Color::Rgb(c.0, c.1, c.2)
}

fn blend(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 * t + y as f64 * (1.0 - t)).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// How much of the screen the announcement fits: everything, everything but the bot's tuning
/// and the opponents' names, or one line.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fit {
    Full,
    NoDetails,
    OneLine,
}

fn fit(area: Rect) -> Option<Fit> {
    match (area.width, area.height) {
        (w, h) if w >= 64 && h >= 11 => Some(Fit::Full),
        (w, h) if w >= 44 && h >= 11 => Some(Fit::NoDetails),
        (w, h) if w >= 12 && h >= 3 => Some(Fit::OneLine),
        _ => None,
    }
}

/// Draws the announcement `t` ms into a countdown of `total` ms, on top of what is in `buf`.
pub fn draw(buf: &mut Buffer, area: Rect, m: &Matchup, t: f64, total: f64, digit: u32) {
    let area = area.intersection(buf.area);
    let Some(fit) = fit(area) else { return };
    let gone = total - GONE_FROM_END_MS;
    if t < 0.0 || t >= gone {
        return;
    }
    let h: u16 = if fit == Fit::OneLine { 3 } else { 9 };
    let band = Rect { x: area.x, y: area.y + (area.height - h) / 2, width: area.width, height: h };
    let cx = (band.x + band.width / 2) as i32;
    let mid = (h / 2) as i32;
    let seam = |row: u16| cx + mid - row as i32;

    let mut left = Buffer::empty(band);
    let mut right = Buffer::empty(band);
    for row in 0..h {
        let y = band.y + row;
        for x in band.x..band.right() {
            let (buf, bg) = if (x as i32) <= seam(row) { (&mut left, PLAYER_BG) } else { (&mut right, OPPONENT_BG) };
            let cell = &mut buf[(x, y)];
            cell.set_bg(rgb(bg));
            if x as i32 == seam(row) {
                cell.set_symbol("╱").set_fg(SEAM);
            }
        }
    }

    let label = |c: Color| Style::new().fg(c).add_modifier(Modifier::BOLD);
    let name = Style::new().fg(NAME).add_modifier(Modifier::BOLD);
    let typed = |i: usize, s: &str| {
        let p = ((t - TEXT_FROM_MS - TEXT_STAGGER_MS * i as f64) / TYPE_MS).clamp(0.0, 1.0);
        let n = (s.chars().count() as f64 * p).ceil() as usize;
        s.chars().enumerate().map(|(i, c)| if i < n { c } else { ' ' }).collect::<String>()
    };
    match fit {
        Fit::OneLine => {
            let y = band.y + 1;
            put_left(&mut left, cx - 3, y, &typed(0, &m.you), name, band);
            put_right(&mut right, cx + 3, y, &typed(0, &m.name), name, band);
        }
        _ => {
            let (l_end, r_start) = (cx - 9, cx + 10);
            put_left(&mut left, l_end, band.y + 1, &typed(0, "PLAYER"), label(PLAYER), band);
            put_left(&mut left, l_end, band.y + 2, &typed(1, &m.you), name, band);
            put_right(&mut right, r_start, band.y + 1, &typed(0, &m.label), label(OPPONENT), band);
            put_right(&mut right, r_start, band.y + 2, &typed(1, &m.name), name, band);
            if fit == Fit::Full {
                for (i, line) in m.lines.iter().take(4).enumerate() {
                    let y = band.y + 4 + i as u16;
                    put_right(&mut right, r_start, y, &typed(2 + i, line), Style::new().fg(DETAIL), band);
                }
            }
        }
    }

    // How far each plate is pushed out to its own side: all the way before it slides in, and
    // again once it has slid out.
    let travel = (band.width / 2) as f64 + mid as f64 + 2.0;
    let slide_in = 1.0 - ease_out(t / SLIDE_IN_MS);
    let out = ease_in((t - (total - OUT_FROM_END_MS)) / (OUT_FROM_END_MS - GONE_FROM_END_MS));
    let off = ((slide_in + out).min(1.0) * travel).round() as i32;
    for row in 0..h {
        let y = band.y + row;
        for x in band.x..band.right() {
            let (lx, rx) = (x as i32 + off, x as i32 - off);
            let from = if lx <= seam(row) && lx < band.right() as i32 {
                Some(&left[(lx as u16, y)])
            } else if rx > seam(row) && rx >= band.x as i32 {
                Some(&right[(rx as u16, y)])
            } else {
                None
            };
            if let (Some(c), Some(to)) = (from, buf.cell_mut((x, y))) {
                *to = c.clone();
            }
        }
    }

    // The VS drops onto the seam once the plates are nearly in, flashes as it lands, and goes
    // as the plates start out.
    if t < VS_FROM_MS || out > 0.4 {
        return;
    }
    let drop = 1.0 - ease_in((t - VS_FROM_MS) / (VS_LAND_MS - VS_FROM_MS));
    let flash = if t >= VS_LAND_MS { (1.0 - (t - VS_LAND_MS) / VS_FLASH_MS).max(0.0) } else { 0.0 };
    let paint = |buf: &mut Buffer, x: i32, y: i32, s: &str, fg: Color| {
        if x < band.x as i32 || x >= band.right() as i32 || y < band.y as i32 || y >= band.bottom() as i32 {
            return;
        }
        if let Some(cell) = buf.cell_mut((x as u16, y as u16)) {
            lit(cell, flash);
            if s != " " {
                cell.set_symbol(s).set_fg(if flash > 0.0 { Color::White } else { fg }).modifier |= Modifier::BOLD;
            }
        }
    };
    match fit {
        Fit::OneLine => {
            let y = band.y as i32 + 1 - (drop * 2.0).round() as i32;
            paint(buf, cx - 1, y, "V", PLAYER);
            paint(buf, cx, y, " ", PLAYER);
            paint(buf, cx + 1, y, "S", OPPONENT);
        }
        _ => {
            let dy = (drop * 7.0).round() as i32;
            for (k, [v, s]) in VS_ROWS.iter().enumerate() {
                let y = band.y as i32 + 1 + k as i32 - dy;
                for (i, ch) in v.chars().chain("  ".chars()).chain(s.chars()).enumerate() {
                    let fg = if i < 7 { PLAYER } else { OPPONENT };
                    paint(buf, cx - 7 + i as i32, y, &ch.to_string(), fg);
                }
            }
            if dy == 0 {
                for (k, row) in big_digit(digit).iter().enumerate() {
                    for (i, ch) in row.chars().enumerate() {
                        let (x, y) = (cx - 2 + i as i32, band.y as i32 + 6 + k as i32);
                        if x < band.x as i32 || x >= band.right() as i32 {
                            continue;
                        }
                        if let (Some(cell), true) = (buf.cell_mut((x as u16, y as u16)), ch != ' ') {
                            cell.set_symbol(&ch.to_string()).set_fg(DIGIT).modifier |= Modifier::BOLD;
                        }
                    }
                }
            }
        }
    }
}

/// The countdown's number in block letters two rows tall, each of its 3×4 dots two columns wide
/// so it reads about square; a number past 9 is written plainly.
fn big_digit(n: u32) -> Vec<String> {
    const DOTS: [[&str; 4]; 10] = [
        ["###", "#.#", "#.#", "###"],
        [".#.", "##.", ".#.", "###"],
        ["##.", "..#", ".#.", "###"],
        ["###", ".##", "..#", "###"],
        ["#.#", "#.#", "###", "..#"],
        ["###", "##.", "..#", "##."],
        ["#..", "###", "#.#", "###"],
        ["###", "..#", ".#.", ".#."],
        ["###", "###", "#.#", "###"],
        ["###", "#.#", "###", "..#"],
    ];
    let Some(dots) = DOTS.get(n as usize) else { return vec![n.to_string(), String::new()] };
    let on = |r: usize, c: usize| dots[r].as_bytes()[c] == b'#';
    (0..2)
        .map(|k| {
            (0..3)
                .flat_map(|c| {
                    let ch = match (on(2 * k, c), on(2 * k + 1, c)) {
                        (true, true) => '█',
                        (true, false) => '▀',
                        (false, true) => '▄',
                        (false, false) => ' ',
                    };
                    [ch, ch]
                })
                .collect()
        })
        .collect()
}

/// Lights a cell's background toward white for the flash as the VS lands.
fn lit(cell: &mut Cell, flash: f64) {
    if flash <= 0.0 {
        return;
    }
    let bg = match cell.bg {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (0, 0, 0),
    };
    cell.set_bg(rgb(blend((255, 255, 255), bg, flash * 0.85)));
}

/// Writes `s` so it ends just before column `end`, cut from the left if the plate is too narrow.
fn put_left(buf: &mut Buffer, end: i32, y: u16, s: &str, style: Style, band: Rect) {
    let room = (end - band.x as i32 - 1).max(0) as usize;
    let full = s.chars().count();
    let s: String = s.chars().skip(full.saturating_sub(room)).collect();
    let x = end - s.chars().count() as i32;
    if x >= band.x as i32 && !s.is_empty() {
        buf.set_stringn(x as u16, y, &s, room, style);
    }
}

/// Writes `s` from column `start`, cut on the right if the plate is too narrow.
fn put_right(buf: &mut Buffer, start: i32, y: u16, s: &str, style: Style, band: Rect) {
    let room = (band.right() as i32 - 1 - start).max(0) as usize;
    if room > 0 && !s.is_empty() {
        buf.set_stringn(start as u16, y, s, room, style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(buf: &Buffer) -> String {
        let a = buf.area;
        (a.y..a.bottom())
            .map(|y| (a.x..a.right()).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn render(w: u16, h: u16, m: &Matchup, t: f64) -> String {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        draw(&mut buf, area, m, t, 2100.0, 3);
        text(&buf)
    }

    fn bot() -> Matchup {
        bot_matchup("", false, 1.5, 0.0, &BotConfig::default())
    }

    #[test]
    fn the_bot_is_announced_with_its_tuning() {
        let m = bot();
        assert_eq!(m.you, "YOU");
        assert_eq!(m.lines[0], "REAL-TIME · 1.5 PPS");
        assert_eq!(m.lines[1], "THINK 0 MS");
        assert_eq!(m.lines[2], "SEARCH 300k");
        assert_eq!(m.lines[3], "WEIGHTS DEFAULT");
        let mut c = BotConfig::default();
        c.freestyle_weights.holes += 1.0;
        c.freestyle_exploitation += 0.1;
        c.node_limit = 0;
        let m = bot_matchup("rice", true, 1.5, 120.0, &c);
        assert_eq!(m.you, "RICE");
        assert_eq!(m.lines, ["TURN-BASED", "THINK 120 MS", "SEARCH 3M", "WEIGHTS CUSTOM · 2 CHANGED"]);
    }

    #[test]
    fn rooms_name_one_opponent_or_list_several() {
        assert_eq!(room_matchup("a", "Free for all", &[]), None);
        let one = room_matchup("a", "Free for all", &["bob".into()]).unwrap();
        assert_eq!((one.label.as_str(), one.name.as_str()), ("OPPONENT", "BOB"));
        let names: Vec<String> = (1..=6).map(|i| format!("p{i}")).collect();
        let many = room_matchup("a", "Free for all", &names).unwrap();
        assert_eq!(many.label, "FREE FOR ALL");
        assert_eq!(many.name, "6 OPPONENTS");
        assert_eq!(many.lines.len(), 4);
        assert_eq!(many.lines[3], "P4  +2");
    }

    #[test]
    fn plates_and_vs_show_mid_countdown_and_are_gone_before_go() {
        let m = bot();
        let before = render(100, 30, &m, 0.0);
        assert!(!before.contains("COLD CLEAR") && !before.contains('█'));
        let mid = render(100, 30, &m, 1000.0);
        for s in ["PLAYER", "YOU", "BOT", "COLD CLEAR", "REAL-TIME", "THINK 0 MS", "SEARCH 300k", "WEIGHTS DEFAULT", "██", "╱"]
        {
            assert!(mid.contains(s), "{s} missing from\n{mid}");
        }
        // The count, in block letters under the VS.
        for row in big_digit(3) {
            assert!(mid.contains(&row), "the big 3 missing from\n{mid}");
        }
        let typing = render(100, 30, &m, 300.0);
        assert!(typing.contains("PLA") && !typing.contains("WEIGHTS DEFAULT"));
        let gone = render(100, 30, &m, 1900.0);
        assert_eq!(gone.trim(), "");
    }

    #[test]
    fn small_terminals_drop_details_then_go_to_one_line() {
        let m = bot();
        let narrow = render(50, 20, &m, 1000.0);
        assert!(narrow.contains("COLD CLEAR") && !narrow.contains("THINK"));
        let short = render(40, 5, &m, 1000.0);
        assert!(short.contains("YOU") && short.contains("V╱S") && short.contains("COLD CLEAR"), "{short}");
        for (w, h) in [(0, 0), (1, 1), (5, 2), (12, 3), (13, 4), (44, 11), (64, 11), (200, 3)] {
            for t in [0.0, 100.0, 200.0, 350.0, 700.0, 1600.0, 2000.0] {
                render(w, h, &m, t);
            }
        }
    }
}
