use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use riceltris_core::board::cell;
use riceltris_core::{ClearInfo, EXPORT_HEIGHT, GameMode, GameState, PieceKind, SHOWN_ABOVE, Spin, WIDTH};

use crate::settings::{SDF_INSTANT, key_label};
use crate::{App, Item, menu_items};

const CALLOUT_TIME: Duration = Duration::from_millis(1600);
/// Line-clear flash: instant white, fading out over this long. Visual only.
pub const FLASH_TIME: Duration = Duration::from_millis(150);
const DIM: Color = Color::Rgb(70, 70, 82);
const GOLD: Color = Color::Rgb(255, 205, 70);
const ORANGE: Color = Color::Rgb(255, 145, 60);
const PINK: Color = Color::Rgb(255, 120, 220);
const RED: Color = Color::Rgb(240, 80, 80);

pub fn piece_color(kind: PieceKind) -> Color {
    match kind {
        PieceKind::I => Color::Rgb(80, 220, 230),
        PieceKind::J => Color::Rgb(90, 110, 240),
        PieceKind::L => Color::Rgb(245, 160, 60),
        PieceKind::O => Color::Rgb(240, 215, 70),
        PieceKind::S => Color::Rgb(110, 215, 90),
        PieceKind::T => Color::Rgb(185, 90, 220),
        PieceKind::Z => Color::Rgb(235, 80, 95),
    }
}

fn cell_color(v: u8) -> Color {
    PieceKind::from_u8(v & 0x0f).map(piece_color).unwrap_or(Color::Rgb(120, 120, 130))
}

pub fn format_time(ms: f64) -> String {
    let total = ms.max(0.0) as u64;
    format!("{}:{:02}.{:03}", total / 60_000, (total / 1000) % 60, total % 1000)
}

/// Background colour of the playfield.
const FIELD_BG: Rgb = (18, 18, 26);
/// Colour of the small crosses on empty grid corners.
const MARK: Rgb = (70, 70, 92);

type Rgb = (u8, u8, u8);

/// One cell of a rendered grid.
#[derive(Clone, Copy, PartialEq)]
enum Px {
    /// Transparent (terminal background).
    None,
    /// Empty playfield.
    Bg,
    Fill(Rgb),
}

impl Px {
    fn rgb(self) -> Option<Rgb> {
        match self {
            Px::None => None,
            Px::Bg => Some(FIELD_BG),
            Px::Fill(c) => Some(c),
        }
    }
}

fn rgb(c: Color) -> Rgb {
    match c {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (128, 128, 128),
    }
}

fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 * t + y as f32 * (1.0 - t)) as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn fg(c: Rgb) -> Color {
    Color::Rgb(c.0, c.1, c.2)
}

/// Renders a grid of flat-coloured cells as half-block pixels, each cell `size`
/// columns wide and `size` half-rows tall (roughly square). With `marks`, a dim
/// `+` (or `·` on small boards) sits on every interior grid corner whose four
/// cells are empty, so marks never touch pieces or each other.
fn render_cells(cells: &[Vec<Px>], size: usize, marks: bool) -> Vec<Line<'static>> {
    let rows = cells.len();
    let cols = cells.first().map_or(0, |r| r.len());
    let h = rows * size;
    let w = cols * size;
    let glyph = if size >= 4 { "+" } else { "·" };
    let at = |cx: usize, cy: usize| cells.get(cy).and_then(|r| r.get(cx)).copied().unwrap_or(Px::None);
    let pixel = |px: usize, py: usize| if py < h { at(px / size, py / size).rgb() } else { None };
    // A text cell (column px, text row `row`) holds a corner mark if a grid
    // corner lands on its column and inside its two half-rows.
    let mark_at = |px: usize, row: usize| {
        if !marks || px == 0 || px % size != 0 {
            return false;
        }
        let x = px / size;
        let y = (2 * row).div_ceil(size);
        if y * size > 2 * row + 1 || x >= cols || y == 0 || y >= rows {
            return false;
        }
        [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].iter().all(|&(cx, cy)| at(cx, cy) == Px::Bg)
    };
    (0..h.div_ceil(2))
        .map(|row| {
            let spans: Vec<Span> = (0..w)
                .map(|px| {
                    if mark_at(px, row) {
                        return Span::styled(glyph, Style::new().fg(fg(MARK)).bg(fg(FIELD_BG)));
                    }
                    match (pixel(px, row * 2), pixel(px, row * 2 + 1)) {
                        (None, None) => Span::raw(" "),
                        (Some(t), None) => Span::styled("▀", Style::new().fg(fg(t))),
                        (None, Some(b)) => Span::styled("▄", Style::new().fg(fg(b))),
                        (Some(t), Some(b)) if t == b => Span::styled(" ", Style::new().bg(fg(t))),
                        (Some(t), Some(b)) => Span::styled("▀", Style::new().fg(fg(t)).bg(fg(b))),
                    }
                })
                .collect();
            Line::from(spans)
        })
        .collect()
}

/// Cell sizes chosen to make the board as large as the terminal allows.
struct Sizes {
    /// Board cell: columns wide == half-rows tall.
    cell: usize,
    /// Hold / next preview cell.
    mini: usize,
}

impl Sizes {
    fn side_width(mini: usize) -> u16 {
        (4 * mini).max(16) as u16 + 4
    }

    fn fit(area: Rect, boards: u16, panels: u16) -> Self {
        let mut cell = (2 * area.height.saturating_sub(2) as usize / EXPORT_HEIGHT).max(2);
        // Even sizes put every grid corner at the same spot within a text row,
        // so the corner marks line up evenly.
        cell -= cell % 2;
        loop {
            let mini = (cell * 3 / 5).max(2);
            let need = boards * ((WIDTH * cell) as u16 + 3) + panels * Self::side_width(mini);
            if need <= area.width || cell <= 2 {
                return Sizes { cell, mini };
            }
            cell -= 2;
        }
    }

    /// Board widget height: everything exported plus the frame's bottom edge
    /// (the frame has no top edge; the field's top is where its background starts).
    fn board_rows(&self) -> u16 {
        (EXPORT_HEIGHT * self.cell).div_ceil(2) as u16 + 1
    }
}

pub fn draw(f: &mut Frame, app: &App) {
    let boards = if app.bot.is_some() { 2 } else { 1 };
    let sz = Sizes::fit(f.area(), boards, if boards == 2 { 3 } else { 2 });
    let side = Sizes::side_width(sz.mini);
    let board_w = (WIDTH * sz.cell) as u16 + 2;
    let [area] = Layout::vertical([Constraint::Length(sz.board_rows())]).flex(Flex::Center).areas(f.area());
    let [left, meter, board, right, bot_meter, bot_board, bot_panel] = Layout::horizontal([
        Constraint::Length(side),
        Constraint::Length(1),
        Constraint::Length(board_w),
        Constraint::Length(side),
        Constraint::Length(if boards == 2 { 1 } else { 0 }),
        Constraint::Length(if boards == 2 { board_w } else { 0 }),
        Constraint::Length(if boards == 2 { side } else { 0 }),
    ])
    .flex(Flex::Center)
    .areas(area);
    let mini_rows = sz.mini as u16; // a preview piece is 2 cells = mini rows tall
    let [hold, callout, stats] =
        Layout::vertical([Constraint::Length(mini_rows + 3), Constraint::Length(7), Constraint::Min(0)]).areas(left);
    let [next, graphs, info] = Layout::vertical([
        Constraint::Length(5 * (mini_rows + 1) + 2),
        Constraint::Min(0),
        Constraint::Length(if app.releases { 3 } else { 6 }),
    ])
    .areas(right);

    let you = BoardView {
        game: &app.game,
        flashes: &app.flashes,
        go_at: app.go_at,
        title: format!(" {} ", app.game.config().mode.name()),
        versus: app.bot.is_some(),
    };
    draw_board(f, &you, board, sz.cell);
    draw_meter(f, app.game.pending_garbage(), meter, sz.cell);
    if let Some(bot) = &app.bot {
        let s = bot.game.stats();
        let view = BoardView {
            game: &bot.game,
            flashes: &app.bot_flashes,
            go_at: app.go_at,
            title: " Cold Clear ".into(),
            versus: true,
        };
        draw_board(f, &view, bot_board, sz.cell);
        draw_bot_panel(f, app, bot, s, bot_panel);
        draw_meter(f, bot.game.pending_garbage(), bot_meter, sz.cell);
    }
    draw_hold(f, app, hold, sz.mini);
    draw_callout(f, app, callout);
    draw_stats(f, app, stats);
    draw_next(f, app, next, sz.mini);
    draw_graphs(f, app, graphs);
    draw_info(f, app, info);
    if app.menu.is_some() {
        draw_menu(f, app);
    }
}

/// 3×5 block font for the countdown.
fn glyph(c: char) -> &'static [&'static str; 5] {
    match c {
        '1' => &[".#.", "##.", ".#.", ".#.", "###"],
        '2' => &["###", "..#", "###", "#..", "###"],
        '3' => &["###", "..#", "###", "..#", "###"],
        'G' => &["###", "#..", "#.#", "#.#", "###"],
        'O' => &["###", "#.#", "#.#", "#.#", "###"],
        _ => &["#", "#", "#", ".", "#"], // '!'
    }
}

/// Paints big block text centred on the visible field.
fn stamp_text(cells: &mut [Vec<Px>], text: &str, color: Rgb) {
    let glyphs: Vec<_> = text.chars().map(glyph).collect();
    let total: usize = glyphs.iter().map(|g| g[0].len()).sum::<usize>() + glyphs.len().saturating_sub(1);
    let mut x = WIDTH.saturating_sub(total) / 2;
    let y0 = SHOWN_ABOVE + (EXPORT_HEIGHT - SHOWN_ABOVE - 5) / 2;
    for g in glyphs {
        for (dy, row) in g.iter().enumerate() {
            for (dx, ch) in row.chars().enumerate() {
                if ch == '#' {
                    if let Some(c) = cells.get_mut(y0 + dy).and_then(|r| r.get_mut(x + dx)) {
                        *c = Px::Fill(color);
                    }
                }
            }
        }
        x += g[0].len() + 1;
    }
}

const YOU_LINE: Color = Color::Rgb(130, 150, 255);

/// Live rolling PPS and APM charts (you, plus Cold Clear in versus).
fn draw_graphs(f: &mut Frame, app: &App, area: Rect) {
    if area.height < 8 {
        return; // not enough room for two readable charts
    }
    let [pps, apm] = Layout::vertical([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)]).areas(area);
    let bot = app.bot.as_ref().map(|b| b.game.history());
    draw_chart(f, pps, "PPS", app.game.history(), bot, |s| s.pps, 2, 1.0);
    draw_chart(f, apm, "APM", app.game.history(), bot, |s| s.apm, 0, 10.0);
}

#[allow(clippy::too_many_arguments)]
fn draw_chart(
    f: &mut Frame,
    area: Rect,
    name: &str,
    you: &[riceltris_core::Sample],
    bot: Option<&[riceltris_core::Sample]>,
    pick: fn(&riceltris_core::Sample) -> f64,
    decimals: usize,
    min_top: f64,
) {
    use ratatui::symbols::Marker;
    use ratatui::widgets::{Axis, Chart, Dataset, GraphType};
    let points = |h: &[riceltris_core::Sample]| -> Vec<(f64, f64)> { h.iter().map(|s| (s.t_ms / 1000.0, pick(s))).collect() };
    let you_pts = points(you);
    let bot_pts = bot.map(points).unwrap_or_default();
    let all = you_pts.iter().chain(&bot_pts);
    let max_t = all.clone().map(|p| p.0).fold(10.0, f64::max);
    let max_y = (all.map(|p| p.1).fold(min_top, f64::max) * 1.15).ceil();
    let current = |pts: &[(f64, f64)]| pts.last().map_or(0.0, |p| p.1);

    let mut title = vec![Span::raw(format!(" {name} ")), Span::styled(format!("{:.decimals$}", current(&you_pts)), Style::new().fg(YOU_LINE).bold())];
    let mut datasets = vec![
        Dataset::default().marker(Marker::Braille).graph_type(GraphType::Line).style(Style::new().fg(YOU_LINE)).data(&you_pts),
    ];
    if bot.is_some() {
        title.push(Span::raw(" · "));
        title.push(Span::styled(format!("{:.decimals$}", current(&bot_pts)), Style::new().fg(GOLD).bold()));
        datasets.push(Dataset::default().marker(Marker::Braille).graph_type(GraphType::Line).style(Style::new().fg(GOLD)).data(&bot_pts));
    }
    title.push(Span::raw(" "));
    let chart = Chart::new(datasets)
        .block(Block::bordered().title(Line::from(title)).border_style(Style::new().fg(DIM)))
        .x_axis(Axis::default().bounds([0.0, max_t]))
        .y_axis(
            Axis::default()
                .bounds([0.0, max_y])
                .labels([Span::styled("0", Style::new().fg(DIM)), Span::styled(format!("{max_y:.0}"), Style::new().fg(DIM))]),
        );
    f.render_widget(chart, area);
}

/// Cold Clear's stats and clear callouts, beside its board.
fn draw_bot_panel(f: &mut Frame, app: &App, bot: &riceltris_bot::BotPlayer, s: &riceltris_core::Stats, area: Rect) {
    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!("{:<8}", "APM"), Style::new().fg(GOLD).bold()),
            Span::styled(format!("{:.1}", s.apm()), Style::new().fg(GOLD).bold()),
        ]),
        stat("PPS", format!("{:.2}", s.pps())),
        stat("Attack", s.attack.to_string()),
        stat("Lines", s.lines.to_string()),
        stat("Pieces", s.pieces.to_string()),
        stat("Incoming", bot.game.pending_garbage().to_string()),
    ];
    if s.b2b >= 1 {
        lines.push(stat("B2B", format!("×{}", s.b2b)).fg(GOLD));
    }
    if s.combo >= 1 {
        lines.push(stat("Combo", s.combo.to_string()).fg(ORANGE));
    }
    lines.push(Line::raw(""));
    let n = bot.last_nodes;
    lines.push(stat("Search", if n >= 1_000_000 { format!("{:.1}M", n as f64 / 1e6) } else { format!("{}k", n / 1000) }));
    lines.push(stat("Speed", if bot.turn_based { "turn-based".into() } else { format!("{:.1} PPS", bot.pps) }));
    lines.push(Line::raw(""));
    if let Some((info, at)) = &app.bot_callout {
        if at.elapsed() < CALLOUT_TIME {
            for l in callout_lines(info) {
                lines.push(l.centered());
            }
        }
    }
    f.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(" COLD CLEAR ").border_style(Style::new().fg(DIM))),
        area,
    );
}

pub struct BoardView<'a> {
    pub game: &'a riceltris_core::Game,
    pub flashes: &'a [(Vec<u8>, std::time::Instant)],
    pub go_at: Option<std::time::Instant>,
    pub title: String,
    pub versus: bool,
}

/// Incoming-garbage bar: one column, red, filling up from the bottom.
fn draw_meter(f: &mut Frame, pending: u32, area: Rect, size: usize) {
    if area.width == 0 || pending == 0 {
        return;
    }
    // The field is the bottom VISIBLE rows of the board area (inside the border).
    let field_half_rows = (EXPORT_HEIGHT - SHOWN_ABOVE) * size;
    let filled = (pending as usize * size).min(field_half_rows);
    let total_rows = (EXPORT_HEIGHT * size).div_ceil(2);
    let lines: Vec<Line> = (0..total_rows)
        .map(|row| {
            let px = |py: usize| py >= EXPORT_HEIGHT * size - filled;
            match (px(row * 2), px(row * 2 + 1)) {
                (true, true) => Line::from(Span::styled("█", Style::new().fg(RED))),
                (false, true) => Line::from(Span::styled("▄", Style::new().fg(RED))),
                _ => Line::raw(" "),
            }
        })
        .collect();
    let r = Rect { height: area.height.saturating_sub(1), ..area };
    f.render_widget(Paragraph::new(lines), r);
}

fn draw_board(f: &mut Frame, view: &BoardView, area: Rect, size: usize) {
    let game = view.game;
    let bytes = game.board_bytes();
    let mut cells: Vec<Vec<Px>> = bytes
        .chunks(WIDTH)
        .enumerate()
        .map(|(row, cells)| {
            cells
                .iter()
                .map(|&c| {
                    if c == cell::EMPTY {
                        if row < SHOWN_ABOVE { Px::None } else { Px::Bg }
                    } else if c & cell::GHOST_FLAG != 0 {
                        Px::Fill(blend(rgb(cell_color(c)), FIELD_BG, 0.3))
                    } else {
                        Px::Fill(rgb(cell_color(c)))
                    }
                })
                .collect()
        })
        .collect();
    for (rows, at) in view.flashes {
        let t = at.elapsed().as_secs_f32() / FLASH_TIME.as_secs_f32();
        if t >= 1.0 {
            continue;
        }
        let a = (1.0 - t) * (1.0 - t); // ease out: bright, then quickly gone
        for &r in rows {
            if let Some(row) = cells.get_mut(r as usize) {
                for c in row.iter_mut() {
                    let base = c.rgb().unwrap_or(FIELD_BG);
                    *c = Px::Fill(blend((255, 255, 255), base, a));
                }
            }
        }
    }
    if let Some(n) = game.countdown() {
        stamp_text(&mut cells, &n.to_string(), (235, 235, 245));
    } else if view.go_at.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
        stamp_text(&mut cells, "GO!", rgb(GOLD));
    }
    // Frame only the visible field (left, right, bottom); the leeway and
    // spawn rows above it are drawn unframed, like jstris.
    let above_rows = (SHOWN_ABOVE * size / 2) as u16;
    let frame = Rect { y: area.y + above_rows, height: area.height.saturating_sub(above_rows), ..area };
    f.render_widget(
        Block::new()
            .borders(ratatui::widgets::Borders::LEFT | ratatui::widgets::Borders::RIGHT | ratatui::widgets::Borders::BOTTOM)
            .border_style(Style::new().fg(DIM))
            .title_bottom(Line::from(view.title.clone()).centered()),
        frame,
    );
    let inner = Rect { x: area.x + 1, width: area.width.saturating_sub(2), height: area.height.saturating_sub(1), ..area };
    f.render_widget(Paragraph::new(render_cells(&cells, size, true)), inner);

    let s = game.stats();
    let overlay: Option<Vec<Line>> = match game.state() {
        GameState::Finished if view.versus => {
            Some(vec![Line::from("YOU WIN").bold().fg(GOLD), Line::from("R to rematch").fg(DIM)])
        }
        GameState::TopOut if view.versus => Some(vec![Line::from("K.O.").bold().fg(RED), Line::from("R to rematch").fg(DIM)]),
        GameState::Finished => Some(vec![
            Line::from("FINISHED").bold().fg(GOLD),
            Line::from(format_time(s.elapsed_ms)).bold(),
            Line::from(format!("{:.2} PPS", s.pps())),
            Line::from("R to retry").fg(DIM),
        ]),
        GameState::TopOut => Some(vec![Line::from("TOP OUT").bold().fg(RED), Line::from("R to retry").fg(DIM)]),
        GameState::Playing | GameState::Countdown => None,
    };
    if let Some(lines) = overlay {
        let h = lines.len() as u16 + 2;
        let r = Rect { x: area.x + 2, y: area.y + area.height / 2 - h / 2, width: area.width - 4, height: h };
        f.render_widget(Clear, r);
        f.render_widget(Paragraph::new(lines).centered().block(Block::bordered()), r);
    }
}

fn piece_lines(kind: PieceKind, color: Color, size: usize) -> Vec<Line<'static>> {
    let cells = kind.cells(0);
    let min_y = cells.iter().map(|c| c.1).min().unwrap_or(0);
    let c = rgb(color);
    let width = cells.iter().map(|c| c.0).max().unwrap_or(0) + 1;
    let grid: Vec<Vec<Px>> = (0..2)
        .map(|row| {
            (0..width)
                .map(|x| {
                    if cells.iter().any(|&(cx, cy)| cx == x && cy - min_y == row) { Px::Fill(c) } else { Px::None }
                })
                .collect()
        })
        .collect();
    render_cells(&grid, size, false)
}

fn draw_hold(f: &mut Frame, app: &App, area: Rect, size: usize) {
    let lines: Vec<Line> = match app.game.held_piece() {
        Some(k) => {
            let color = if app.game.hold_used() { DIM } else { piece_color(k) };
            piece_lines(k, color, size)
        }
        None => vec![],
    };
    f.render_widget(
        Paragraph::new(lines).centered().block(Block::bordered().title(" HOLD ").border_style(Style::new().fg(DIM))),
        area,
    );
}

fn draw_next(f: &mut Frame, app: &App, area: Rect, size: usize) {
    let mut lines = Vec::new();
    for &k in app.game.preview(5) {
        lines.extend(piece_lines(k, piece_color(k), size));
        lines.push(Line::raw(""));
    }
    f.render_widget(
        Paragraph::new(lines).centered().block(Block::bordered().title(" NEXT ").border_style(Style::new().fg(DIM))),
        area,
    );
}

pub fn callout_lines(info: &ClearInfo) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if info.b2b_bonus {
        lines.push(Line::from(format!("B2B ×{}", info.b2b)).bold().fg(GOLD));
    }
    let title_color = if info.spin != Spin::None {
        piece_color(info.piece)
    } else if info.lines >= 4 {
        piece_color(PieceKind::I)
    } else {
        Color::White
    };
    let title = info.title();
    if !title.is_empty() {
        lines.push(Line::from(title).bold().fg(title_color));
    }
    if info.combo >= 1 {
        lines.push(Line::from(format!("{} COMBO", info.combo)).bold().fg(ORANGE));
    }
    if info.all_clear {
        lines.push(Line::from("ALL CLEAR").bold().fg(PINK).add_modifier(Modifier::REVERSED));
    }
    if info.attack > 0 {
        lines.push(Line::from(format!("+{} attack", info.attack)).fg(RED));
    }
    lines
}

fn draw_callout(f: &mut Frame, app: &App, area: Rect) {
    let mut lines = Vec::new();
    if let Some((info, at)) = &app.callout {
        if at.elapsed() < CALLOUT_TIME {
            lines = callout_lines(info);
        }
    }
    if app.finesse_flash.is_some_and(|t| t.elapsed() < CALLOUT_TIME) {
        lines.push(Line::from("finesse fault").fg(RED).italic());
    }
    f.render_widget(Paragraph::new(lines).centered().block(Block::default()), area);
}

fn stat(label: &str, value: String) -> Line<'static> {
    Line::from(vec![Span::styled(format!("{label:<8}"), Style::new().fg(DIM)), Span::raw(value)])
}

fn draw_stats(f: &mut Frame, app: &App, area: Rect) {
    let g = &app.game;
    let s = g.stats();
    let mut lines = Vec::new();
    match (g.config().mode, g.progress()) {
        (GameMode::Sprint { .. }, Some((done, total))) => {
            lines.push(stat("Lines", format!("{done}/{total}")));
            lines.push(stat("Left", format!("{}", total - done)).bold());
        }
        (GameMode::Cheese { .. }, Some((done, total))) => {
            lines.push(stat("Garbage", format!("{done}/{total}")));
            lines.push(stat("Left", format!("{}", total - done)).bold());
        }
        _ => lines.push(stat("Lines", s.lines.to_string())),
    }
    lines.push(stat("Time", format_time(s.elapsed_ms)).bold());
    lines.push(stat("PPS", format!("{:.2}", s.pps())));
    lines.push(stat("APM", format!("{:.1}", s.apm())));
    lines.push(stat("KPP", format!("{:.2}", s.kpp())));
    let fin = stat("Finesse", s.finesse_faults.to_string());
    lines.push(if s.finesse_faults > 0 { fin.fg(RED) } else { fin });
    lines.push(stat("Pieces", s.pieces.to_string()));
    lines.push(stat("Attack", s.attack.to_string()));
    if s.b2b >= 1 {
        lines.push(stat("B2B", format!("×{}", s.b2b)).fg(GOLD));
    }
    if s.combo >= 1 {
        lines.push(stat("Combo", s.combo.to_string()).fg(ORANGE));
    }
    f.render_widget(Paragraph::new(lines).block(Block::bordered().border_style(Style::new().fg(DIM))), area);
}

fn draw_info(f: &mut Frame, app: &App, area: Rect) {
    let key = Style::new().fg(Color::Black).bg(Color::Rgb(200, 200, 215)).bold();
    let mut lines = vec![
        Line::from(vec![Span::styled(" Esc ", key), Span::raw(" menu "), Span::styled(" Start ", key)]),
        Line::raw(""),
    ];
    for name in app.pads.names() {
        lines.push(Line::from(format!("pad: {name}")).fg(Color::Rgb(120, 200, 120)));
    }
    if !app.releases {
        lines.push(Line::from("no key-ups from").fg(ORANGE));
        lines.push(Line::from("terminal: holds use").fg(ORANGE));
        lines.push(Line::from(format!("OS repeat ({}ms)", app.emu.delay.as_millis())).fg(ORANGE));
    }
    f.render_widget(Paragraph::new(lines), area);
}

pub fn pad_label(name: &str) -> String {
    let arrows = |s: &str| s.replace("Left", "←").replace("Right", "→").replace("Up", "↑").replace("Down", "↓");
    if let Some(rest) = name.strip_prefix("Dpad") {
        return format!("D{}", arrows(rest));
    }
    if let Some(rest) = name.strip_prefix("LStick") {
        return format!("LS{}", arrows(rest));
    }
    name.to_string()
}

fn draw_menu(f: &mut Frame, app: &App) {
    let Some(menu) = &app.menu else { return };
    let st = &app.settings;
    let accent = Color::Rgb(150, 160, 255);
    let section = |name: &str| Line::from(Span::styled(format!("  {name}"), Style::new().fg(DIM).bold()));
    let fmt_ms = |ms: f64| format!("{ms:.0} ms");
    let mut lines: Vec<Line> = vec![Line::raw("")];
    let mut sel_line = 0;
    let items = menu_items();
    for (i, &item) in items.iter().enumerate() {
        let prev = i.checked_sub(1).map(|p| items[p]);
        // Section headers before the first item of each group.
        match (item, prev) {
            (Item::Mode(_), Some(Item::Resume)) => {
                lines.push(Line::raw(""));
                lines.push(section("MODE"));
            }
            (Item::Das, _) => {
                lines.push(Line::raw(""));
                lines.push(section("HANDLING"));
            }
            (Item::BotPps, _) => {
                lines.push(Line::raw(""));
                lines.push(section("VERSUS"));
            }
            (Item::Cc(crate::settings::CcField::ThinkMs), _) => {
                lines.push(Line::from(Span::styled("  COLD CLEAR", Style::new().fg(DIM).bold())));
            }
            (Item::ResetCc, _) => lines.push(Line::raw("")),
            (Item::Bind(_), Some(Item::ResetCc)) => {
                lines.push(Line::raw(""));
                lines.push(Line::from(vec![
                    Span::styled(format!("  {:<20}", "CONTROLS"), Style::new().fg(DIM).bold()),
                    Span::styled(format!("{:<22}", "keyboard"), Style::new().fg(DIM)),
                    Span::styled("controller", Style::new().fg(DIM)),
                ]));
            }
            (Item::ResetBindings, _) => lines.push(Line::raw("")),
            (Item::Quit, _) => lines.push(Line::raw("")),
            _ => {}
        }
        let selected = i == menu.sel;
        let (a, b, c): (String, String, String) = match item {
            Item::Resume => ("Resume".into(), String::new(), String::new()),
            Item::Mode(m) => {
                let mode = crate::settings::MODES[m];
                let dot = if st.mode == mode.0 { "●" } else { "○" };
                (format!("{dot} {}", mode.1.name()), String::new(), String::new())
            }
            Item::Das => ("DAS".into(), fmt_ms(st.das_ms), format!("{:.1}F", st.das_ms / riceltris_core::FRAME_MS)),
            Item::Arr => (
                "ARR".into(),
                fmt_ms(st.arr_ms),
                if st.arr_ms <= 0.0 { "instant".into() } else { format!("{:.1}F", st.arr_ms / riceltris_core::FRAME_MS) },
            ),
            Item::Sdf => (
                "SDF".into(),
                if st.sdf >= SDF_INSTANT { "∞".into() } else { format!("{:.0}×", st.sdf) },
                if st.sdf >= SDF_INSTANT { "instant".into() } else { String::new() },
            ),
            Item::BotPps => (
                "Cold Clear speed".into(),
                if st.bot_turn_based { "Turn-based".into() } else { format!("{:.1} PPS", st.bot_pps) },
                if st.bot_turn_based { "1 piece per yours  ·  → real-time".into() } else { "real-time  ·  ← … turn-based".into() },
            ),
            Item::Cc(field) => (field.label().into(), field.value(&st.cold_clear), field.hint().into()),
            Item::ResetCc => ("Reset Cold Clear settings".into(), String::new(), String::new()),
            Item::Bind(act) => {
                if menu.capture == Some(act) {
                    (act.label().into(), "press a key or button…".into(), String::new())
                } else {
                    let keys: Vec<String> = st.keys_for(act).iter().map(|k| key_label(k)).collect();
                    let pads: Vec<String> = st.pad_for(act).iter().map(|p| pad_label(p)).collect();
                    (act.label().into(), keys.join("  "), pads.join("  "))
                }
            }
            Item::ResetBindings => ("Reset controls to defaults".into(), String::new(), String::new()),
            Item::Quit => ("Quit".into(), String::new(), String::new()),
        };
        let marker = if selected { Span::styled(" ▶ ", Style::new().fg(accent).bold()) } else { Span::raw("   ") };
        let base = if selected { Style::new().fg(Color::White).bold() } else { Style::new().fg(Color::Rgb(200, 200, 210)) };
        let indent = if matches!(item, Item::Resume | Item::Quit | Item::ResetBindings | Item::ResetCc) { "" } else { "  " };
        let label_w =
            if matches!(item, Item::Mode(_) | Item::Resume | Item::Quit | Item::ResetBindings | Item::ResetCc) { 40 } else { 18 };
        let mut spans = vec![marker, Span::styled(format!("{indent}{a:<label_w$}"), base)];
        if !b.is_empty() || !c.is_empty() {
            let val = if selected { Style::new().fg(accent) } else { Style::new().fg(Color::Rgb(170, 170, 185)) };
            spans.push(Span::styled(format!("{b:<22}"), val));
            spans.push(Span::styled(c, Style::new().fg(DIM)));
        }
        let line = Line::from(spans);
        if selected {
            sel_line = lines.len();
        }
        lines.push(if selected { line.style(Style::new().bg(Color::Rgb(34, 34, 52))) } else { line });
    }
    lines.push(Line::raw(""));
    let hint = match menu.capture {
        Some(_) => "  Press the key or button to add  ·  Esc / Start cancels".to_string(),
        None => "  ↑↓ move  ·  Enter/A choose  ·  ←→ adjust  ·  Backspace/X clear  ·  Esc/B back".to_string(),
    };
    lines.push(Line::from(hint).fg(DIM));
    if let Some(n) = &app.notice {
        lines.push(Line::from(format!("  {n}")).fg(RED));
    }
    if !app.releases {
        lines.push(Line::from(format!(
            "  This terminal sends no key-ups: holds start after the OS repeat delay ({} ms).",
            app.emu.delay.as_millis()
        ))
        .fg(ORANGE));
    }

    // Footer (hint + notices) stays pinned; the item list scrolls to keep the
    // selection visible when the terminal is short.
    let footer_start = lines.iter().rposition(|l| l.spans.is_empty() || l.to_string().is_empty()).unwrap_or(lines.len());
    let footer: Vec<Line> = lines.split_off(footer_start);
    let area = f.area();
    let w = 84.min(area.width);
    let max_body = area.height.saturating_sub(2 + footer.len() as u16) as usize;
    if lines.len() > max_body {
        let top = sel_line.saturating_sub(max_body / 2).min(lines.len() - max_body);
        lines = lines[top..top + max_body].to_vec();
    }
    lines.extend(footer);
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    f.render_widget(Clear, r);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(ratatui::widgets::BorderType::Rounded)
                .border_style(Style::new().fg(Color::Rgb(90, 90, 120)))
                .title(Span::styled(" MENU ", Style::new().fg(accent).bold())),
        ),
        r,
    );
}
