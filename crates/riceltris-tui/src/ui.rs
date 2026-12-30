use std::time::Duration;

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use riceltris_core::board::cell;
use riceltris_core::replay::fmt_time;
use riceltris_core::{ClearInfo, EXPORT_HEIGHT, GameMode, GameState, PieceKind, SHOWN_ABOVE, Spin, WIDTH};

use crate::settings::{SDF_INSTANT, key_label};
use crate::{App, Item, menu_items};

mod room;
mod versus;

const CALLOUT_TIME: Duration = Duration::from_millis(1600);
pub const FLASH_TIME: Duration = Duration::from_millis(150);
const DIM: Color = Color::Rgb(70, 70, 82);
const GOLD: Color = Color::Rgb(255, 205, 70);
const ORANGE: Color = Color::Rgb(255, 145, 60);
const PINK: Color = Color::Rgb(255, 120, 220);
const RED: Color = Color::Rgb(240, 80, 80);

static PALETTE: std::sync::RwLock<crate::skins::Palette> = std::sync::RwLock::new(crate::skins::DEFAULT);

pub fn set_palette(p: crate::skins::Palette) {
    if let Ok(mut w) = PALETTE.write() {
        *w = p;
    }
}

fn palette(i: usize) -> Color {
    PALETTE.read().map(|p| p[i]).unwrap_or(crate::skins::DEFAULT[i])
}

pub fn piece_color(kind: PieceKind) -> Color {
    palette(kind as usize)
}

fn cell_color(v: u8) -> Color {
    match v & !(cell::GHOST_FLAG | cell::ACTIVE_FLAG) {
        cell::BOMB => Color::Rgb(240, 80, 60),
        k @ 1..=cell::GARBAGE => palette(k as usize),
        _ => palette(cell::GARBAGE as usize),
    }
}

const FIELD_BG: Rgb = (18, 18, 26);
const MARK: Rgb = (70, 70, 92);

type Rgb = (u8, u8, u8);

#[derive(Clone, Copy, PartialEq)]
enum Px {
    None,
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

fn render_cells(cells: &[Vec<Px>], size: usize, marks: bool) -> Vec<Line<'static>> {
    let rows = cells.len();
    let cols = cells.first().map_or(0, |r| r.len());
    let h = rows * size;
    let w = cols * size;
    let glyph = if size >= 4 { "+" } else { "·" };
    let at = |cx: usize, cy: usize| cells.get(cy).and_then(|r| r.get(cx)).copied().unwrap_or(Px::None);
    let pixel = |px: usize, py: usize| if py < h { at(px / size, py / size).rgb() } else { None };
    let mark_at = |px: usize, row: usize| {
        if !marks || px == 0 || !px.is_multiple_of(size) {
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

struct Sizes {
    cell: usize,
    mini: usize,
}

impl Sizes {
    fn side_width(mini: usize) -> u16 {
        (4 * mini).max(16) as u16 + 4
    }

    fn fit(area: Rect, boards: u16, panels: u16) -> Self {
        let mut cell = (2 * area.height.saturating_sub(2) as usize / EXPORT_HEIGHT).max(2);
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

    fn board_rows(&self) -> u16 {
        (EXPORT_HEIGHT * self.cell).div_ceil(2) as u16 + 1
    }
}

pub fn draw(f: &mut Frame, app: &App) {
    let grid = app.online.as_ref().filter(|o| o.duel_opponent().is_none()).map(|o| o.others()).unwrap_or_default();
    let full = f.area();
    let main = if grid.is_empty() {
        full
    } else {
        let w = room::grid_width(full, grid.len());
        let [main, side] = Layout::horizontal([Constraint::Min(0), Constraint::Length(w)]).areas(full);
        if let Some(o) = &app.online {
            room::draw_grid(f, o, &grid, side);
        }
        main
    };
    draw_boards(f, app, main);
    if let Some((matchup, t, total, digit)) = versus::current(app) {
        versus::draw(f.buffer_mut(), full, &matchup, t, total, digit);
    }
    if let Some(r) = &app.replay {
        draw_replay_bar(f, r, main);
    }
    if let Some(o) = app.online.as_ref().filter(|o| o.panel()) {
        room::draw_panel(f, o);
    }
    if app.menu.is_some() {
        draw_menu(f, app);
    }
    if app.scoring {
        draw_scoring(f);
    }
    if let Some(scroll) = app.about {
        app.about_max.set(draw_about(f, scroll));
    }
    if let Some(list) = &app.replay_list {
        draw_replay_list(f, list);
    }
    if let Some(lobby) = &app.lobby {
        draw_lobby(f, app, lobby);
    }
}

fn draw_boards(f: &mut Frame, app: &App, whole: Rect) {
    let opp = app.opponent();
    let boards = if opp.is_some() { 2 } else { 1 };
    let sz = Sizes::fit(whole, boards, if boards == 2 { 3 } else { 2 });
    let side = Sizes::side_width(sz.mini);
    let board_w = (WIDTH * sz.cell) as u16 + 2;
    let [area] = Layout::vertical([Constraint::Length(sz.board_rows())]).flex(Flex::Center).areas(whole);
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
    let mini_rows = sz.mini as u16;
    let overlay_h = if opp.is_none() { 4 } else { 0 };
    let [hold, callout, overlay, stats] = Layout::vertical([
        Constraint::Length(mini_rows + 3),
        Constraint::Length(7),
        Constraint::Length(overlay_h),
        Constraint::Min(0),
    ])
    .areas(left);
    let [next, graphs, info] = Layout::vertical([
        Constraint::Length(5 * (mini_rows + 1) + 2),
        Constraint::Min(0),
        Constraint::Length(if app.releases { 3 } else { 6 } + if app.can_paint() { 3 } else { 0 }),
    ])
    .areas(right);

    let you = BoardView {
        game: app.game(),
        flashes: &app.flashes,
        go_at: app.go_at,
        title: match &app.online {
            Some(o) if app.playing_online() => format!(" {} ", o.focus().map(|p| o.room.player_name(p)).unwrap_or_default()),
            _ if opp.is_some() => format!(" {} ", app_name(app)),
            _ => format!(" {} ", app.game().config().mode.name()),
        },
        versus: opp.is_some(),
        retry: if app.can_watch_last() { "R retry  ·  W watch replay" } else { "R to retry" },
        danger: app.game().placing_tops_out(),
    };
    draw_board(f, &you, board, sz.cell);
    app.board_origin.set(Some((board.x + 1, board.y, sz.cell)));
    draw_meter(f, app.game().pending_garbage(), meter, sz.cell);
    if let Some(bot_game) = opp {
        let s = bot_game.stats();
        let view = BoardView {
            game: bot_game,
            flashes: &app.bot_flashes,
            go_at: app.go_at,
            title: format!(" {} ", opponent_name(app)),
            versus: true,
            retry: "R to retry",
            danger: false,
        };
        draw_board(f, &view, bot_board, sz.cell);
        let hold_h = mini_rows + 3;
        let fit = bot_panel.height.saturating_sub(hold_h + 2 + 14) / (mini_rows + 1);
        let n = fit.clamp(1, 5);
        let [bot_hold, bot_next, bot_stats] = Layout::vertical([
            Constraint::Length(hold_h),
            Constraint::Length(n * (mini_rows + 1) + 2),
            Constraint::Min(0),
        ])
        .areas(bot_panel);
        draw_hold(f, bot_game, bot_hold, sz.mini);
        draw_next(f, bot_game, n as usize, bot_next, sz.mini);
        draw_bot_panel(f, app, bot_game, app.bot.as_ref(), s, bot_stats);
        draw_meter(f, bot_game.pending_garbage(), bot_meter, sz.cell);
    }
    draw_hold(f, app.game(), hold, sz.mini);
    draw_callout(f, app, callout);
    draw_stats(f, app, stats);
    draw_next(f, app.game(), 5, next, sz.mini);
    match &app.online {
        Some(o) => room::draw_chat(f, o, graphs),
        None => draw_graphs(f, app, graphs),
    }
    draw_info(f, app, info);
    if overlay_h > 0 && app.settings.input_display && app.online.is_none() {
        draw_input_overlay(f, app, overlay);
    }
}

fn opponent_name(app: &App) -> String {
    match &app.online {
        Some(o) => o.duel_opponent().map(|p| o.room.player_name(p)).unwrap_or_default(),
        _ => "Cold Clear".into(),
    }
}

fn draw_lobby(f: &mut Frame, app: &App, lobby: &crate::online::Lobby) {
    use crate::online::Stage;
    let accent = Color::Rgb(120, 220, 170);
    let area = f.area();
    let w = 112.min(area.width);
    let text_w = w.saturating_sub(6).max(10) as usize;
    let key = Style::new().fg(Color::Black).bg(Color::Rgb(200, 200, 215)).bold();
    let input_lines = |label: &str| -> Vec<Line<'static>> {
        let mut v = vec![Line::from(label.to_string()).fg(Color::White)];
        let shown = format!("{}▏", lobby.input);
        let chars: Vec<char> = shown.chars().collect();
        for c in chars.chunks(text_w) {
            v.push(Line::from(c.iter().collect::<String>()).style(Style::new().bg(Color::Rgb(34, 34, 52))));
        }
        v
    };
    let mut lines: Vec<Line> = vec![Line::raw("")];
    let hint: &str = match &lobby.stage {
        Stage::Choose(sel) => {
            lines.push(Line::from("Play over a LAN, a VPN or a forwarded port. No server is involved: the host gets one").fg(DIM));
            lines.push(Line::from("room code, and everyone who pastes it (terminal, desktop or browser) is in. Up to 8 players.").fg(DIM));
            lines.push(Line::raw(""));
            let st = &app.settings;
            let port = if st.host_port == 0 { "random".to_string() } else { st.host_port.to_string() };
            let public = if st.public_ip.is_empty() { "none (LAN / VPN only)".to_string() } else { st.public_ip.clone() };
            let rows = [
                ("Host a room", "get one room code for everyone".to_string()),
                ("Join a room", "paste the host's room code, or type its address".to_string()),
                ("Host port", format!("{port}   type digits; forward this one UDP port to play over the internet")),
                ("Public IP", format!("{public}   your router's internet address, added to every code")),
            ];
            for (i, (label, about)) in rows.iter().enumerate() {
                let selected = i == *sel;
                let marker = if selected { Span::styled(" ▶ ", Style::new().fg(accent).bold()) } else { Span::raw("   ") };
                let style = if selected { Style::new().fg(Color::White).bold() } else { Style::new().fg(Color::Rgb(200, 200, 210)) };
                if i == crate::online::PORT_ROW {
                    lines.push(Line::raw(""));
                }
                lines.push(Line::from(vec![marker, Span::styled(format!("{label:<16}"), style), Span::styled(about.clone(), Style::new().fg(DIM))]));
            }
            lines.push(Line::raw(""));
            let p = app.settings.passthrough;
            lines.push(Line::from(vec![
                Span::styled("Garbage passthrough (host)  ", Style::new().fg(DIM)),
                Span::styled(format!("◀ {} ▶", p.name()), Style::new().fg(accent).bold()),
                Span::styled(format!("  {}", p.about()), Style::new().fg(DIM)),
            ]));
            lines.push(Line::from(format!("Your name: {}", app_name(app))).fg(DIM));
            "↑↓ choose  ·  ←→ passthrough  ·  type on Port / Public IP  ·  Enter  ·  Esc back"
        }
        Stage::Join => {
            lines.extend(input_lines("Paste the host's room code, or type its address (IP:port), then Enter:"));
            lines.push(Line::from("A code also checks that you reach the right host; a bare address does not.").fg(DIM));
            "Enter  ·  Ctrl+U clear  ·  Esc back"
        }
    };
    if let Some(e) = &lobby.error {
        lines.push(Line::raw(""));
        lines.push(Line::from(e.clone()).fg(RED));
    }
    lines.push(Line::raw(""));
    lines.push(Line::from(vec![Span::styled(" LAN ", key), Span::raw("  "), Span::styled(hint, Style::new().fg(DIM))]));
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    f.render_widget(Clear, r);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_style(Style::new().fg(Color::Rgb(90, 90, 120)))
                .padding(ratatui::widgets::Padding::horizontal(1))
                .title(Span::styled(" MULTIPLAYER ", Style::new().fg(accent).bold())),
        ),
        r,
    );
}

fn app_name(app: &App) -> String {
    if app.settings.name.trim().is_empty() { crate::online::player_name() } else { app.settings.name.clone() }
}

fn draw_replay_bar(f: &mut Frame, r: &crate::ReplayView, area: Rect) {
    let pb = &r.pb;
    let total = pb.replay.duration_ms();
    let pos = pb.position_ms().min(total);
    let state = if pb.paused { "⏸ paused" } else if pb.finished() { "■ end" } else { "▶" };
    let w = area.width.min(100);
    let bar_w = 24usize;
    let filled = if total > 0.0 { (pos / total * bar_w as f64).round() as usize } else { 0 };
    let line = Line::from(vec![
        Span::styled(" REPLAY ", Style::new().fg(Color::Black).bg(GOLD).bold()),
        Span::raw(format!(" {state}  {} / {}  ", fmt_time(pos), fmt_time(total))),
        Span::styled("━".repeat(filled), Style::new().fg(GOLD)),
        Span::styled("─".repeat(bar_w - filled.min(bar_w)), Style::new().fg(DIM)),
        Span::raw(format!("  {}×  ", pb.speed)),
        Span::styled("Space pause · ←→ ±5s · ↑↓ speed · Z practice · Esc exit", Style::new().fg(DIM)),
    ]);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y.saturating_sub(1).max(f.area().y), width: w, height: 1 };
    f.render_widget(Clear, r);
    f.render_widget(Paragraph::new(line).centered(), r);
}

fn draw_about(f: &mut Frame, scroll: u16) -> u16 {
    use riceltris_core::about::{self, Credit};
    let accent = Color::Rgb(255, 181, 71);
    let credit = |c: &Credit| {
        vec![
            Line::from(vec![
                Span::styled(format!("  {}", c.name), Style::new().fg(Color::White).bold()),
                Span::styled(format!("  {}", c.version), Style::new().fg(DIM)),
                Span::styled(format!("  {}", c.license), Style::new().fg(accent)),
            ]),
            Line::from(format!("    by {}", c.author)).fg(DIM),
            Line::from(format!("    {}", c.role)),
            Line::from(format!("    {}", c.url)).fg(DIM),
        ]
    };
    let mut lines = vec![
        Line::raw(""),
        Line::from(vec![
            Span::styled(format!("  {} {}", about::NAME, about::VERSION), Style::new().fg(accent).bold()),
            Span::styled(format!("  by {}  ·  {} licensed  ·  {}", about::AUTHOR, about::LICENSE, about::REPOSITORY), Style::new().fg(DIM)),
        ]),
        Line::raw(""),
        Line::from("  OPPONENT").fg(DIM).bold(),
    ];
    lines.extend(credit(&about::BOT));
    lines.push(Line::raw(""));
    lines.push(Line::from("  BUILT WITH").fg(DIM).bold());
    for c in about::libraries(about::TERMINAL) {
        lines.extend(credit(c));
    }
    // The rest of the project, which the terminal app does not use, with where it is used.
    lines.push(Line::raw(""));
    lines.push(Line::from("  ELSEWHERE IN RICELTRIS").fg(DIM).bold());
    for c in about::others(about::TERMINAL) {
        let mut l = credit(c);
        l[2] = Line::from(format!("    {}  ·  {}", c.role, c.used_in()));
        lines.extend(l);
    }
    lines.push(Line::raw(""));
    lines.push(Line::from(format!("  Languages: {}", about::LANGUAGES.join(", "))).fg(DIM));
    let area = f.area();
    let w = 96.min(area.width);
    let h = (lines.len() as u16 + 3).min(area.height);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    let max_scroll = (lines.len() as u16 + 2).saturating_sub(h);
    f.render_widget(Clear, r);
    f.render_widget(
        Paragraph::new(lines).scroll((scroll.min(max_scroll), 0)).block(
            Block::bordered()
                .border_style(Style::new().fg(Color::Rgb(90, 90, 120)))
                .title(Span::styled(" ABOUT ", Style::new().fg(accent).bold()))
                .title_bottom(Line::from(" ↑↓ PgUp PgDn scroll  ·  Esc back ").centered().fg(DIM)),
        ),
        r,
    );
    max_scroll
}

fn draw_replay_list(f: &mut Frame, list: &crate::ReplayList) {
    let accent = Color::Rgb(150, 160, 255);
    let mut lines = vec![Line::raw("")];
    if list.entries.is_empty() {
        lines.push(Line::from("  No replays yet: finish a round and it is saved here.").fg(DIM));
    }
    let area = f.area();
    let max_rows = area.height.saturating_sub(8) as usize;
    let top = list.sel.saturating_sub(max_rows / 2).min(list.entries.len().saturating_sub(max_rows));
    for (i, e) in list.entries.iter().enumerate().skip(top).take(max_rows) {
        let selected = i == list.sel;
        let marker = if selected { Span::styled(" ▶ ", Style::new().fg(accent).bold()) } else { Span::raw("   ") };
        let base = if selected { Style::new().fg(Color::White).bold() } else { Style::new().fg(Color::Rgb(200, 200, 210)) };
        let line = Line::from(vec![
            marker,
            Span::styled(format!("{:<17}", e.date), Style::new().fg(DIM)),
            Span::styled(format!("{:<20}", e.mode), base),
            Span::styled(e.result.clone(), if selected { Style::new().fg(accent) } else { Style::new().fg(Color::Rgb(170, 170, 185)) }),
        ]);
        lines.push(if selected { line.style(Style::new().bg(Color::Rgb(34, 34, 52))) } else { line });
    }
    lines.push(Line::raw(""));
    lines.push(Line::from("  ↑↓ choose  ·  Enter watch  ·  Backspace delete  ·  Esc back").fg(DIM));
    if let Some(dir) = crate::replays::dir() {
        lines.push(Line::from(format!("  {}", dir.display())).fg(DIM));
    }
    let w = 96.min(area.width);
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    f.render_widget(Clear, r);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_style(Style::new().fg(Color::Rgb(90, 90, 120)))
                .title(Span::styled(" REPLAYS ", Style::new().fg(accent).bold())),
        ),
        r,
    );
}

const GLYPH_ROWS: usize = 5;

fn glyph(c: char) -> &'static [&'static str; GLYPH_ROWS] {
    match c {
        '1' => &[".#.", "##.", ".#.", ".#.", "###"],
        '2' => &["###", "..#", "###", "#..", "###"],
        '3' => &["###", "..#", "###", "..#", "###"],
        'G' => &["###", "#..", "#.#", "#.#", "###"],
        'O' => &["###", "#.#", "#.#", "#.#", "###"],
        '!' => &["#", "#", "#", ".", "#"],
        _ => &[".", ".", ".", ".", "."],
    }
}

fn stamp_text(cells: &mut [Vec<Px>], text: &str, color: Rgb) {
    let glyphs: Vec<_> = text.chars().map(glyph).collect();
    let total: usize = glyphs.iter().map(|g| g[0].len()).sum::<usize>() + glyphs.len().saturating_sub(1);
    let mut x = WIDTH.saturating_sub(total) / 2;
    let y0 = SHOWN_ABOVE + (EXPORT_HEIGHT - SHOWN_ABOVE - GLYPH_ROWS) / 2;
    for g in glyphs {
        for (dy, row) in g.iter().enumerate() {
            for (dx, ch) in row.chars().enumerate() {
                if ch == '#'
                    && let Some(c) = cells.get_mut(y0 + dy).and_then(|r| r.get_mut(x + dx))
                {
                    *c = Px::Fill(color);
                }
            }
        }
        x += g[0].len() + 1;
    }
}

const YOU_LINE: Color = Color::Rgb(130, 150, 255);

fn draw_graphs(f: &mut Frame, app: &App, area: Rect) {
    if area.height < 8 {
        return;
    }
    let [pps, apm] = Layout::vertical([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)]).areas(area);
    let bot = app.opponent().map(|g| g.history());
    draw_chart(f, pps, "PPS", app.game().history(), bot, |s| s.pps, 2, 1.0);
    draw_chart(f, apm, "APM", app.game().history(), bot, |s| s.apm, 0, 10.0);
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

fn draw_bot_panel(
    f: &mut Frame,
    app: &App,
    game: &riceltris_core::Game,
    bot: Option<&riceltris_bot::BotPlayer>,
    s: &riceltris_core::Stats,
    area: Rect,
) {
    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!("{:<8}", "APM"), Style::new().fg(GOLD).bold()),
            Span::styled(format!("{:.1}", s.apm()), Style::new().fg(GOLD).bold()),
        ]),
        stat("PPS", format!("{:.2}", s.pps())),
        stat("Attack", s.attack.to_string()),
        stat("Lines", s.lines.to_string()),
        stat("Pieces", s.pieces.to_string()),
        stat("Incoming", game.pending_garbage().to_string()),
    ];
    if s.b2b >= 1 {
        lines.push(stat("B2B", format!("×{}", s.b2b)).fg(GOLD));
    }
    if s.combo >= 1 {
        lines.push(stat("Combo", s.combo.to_string()).fg(ORANGE));
    }
    if let Some(o) = app.online.as_ref().filter(|_| app.playing_online()) {
        lines.push(Line::raw(""));
        lines.extend(room::status_lines(o));
    } else if let Some(bot) = bot {
        lines.push(Line::raw(""));
        let n = bot.last_nodes;
        lines.push(stat("Search", if n >= 1_000_000 { format!("{:.1}M", n as f64 / 1e6) } else { format!("{}k", n / 1000) }));
        lines.push(stat("Speed", if bot.turn_based { "turn-based".into() } else { format!("{:.1} PPS", bot.pps) }));
    }
    lines.push(Line::raw(""));
    if let Some((info, at)) = &app.bot_callout
        && at.elapsed() < CALLOUT_TIME
    {
        for l in callout_lines(info) {
            lines.push(l.centered());
        }
    }
    f.render_widget(
        Paragraph::new(lines)
            .wrap(ratatui::widgets::Wrap { trim: true })
            .block(Block::bordered().title(format!(" {} ", opponent_name(app).to_uppercase())).border_style(Style::new().fg(DIM))),
        area,
    );
}

pub struct BoardView<'a> {
    pub game: &'a riceltris_core::Game,
    pub flashes: &'a [(Vec<u8>, std::time::Instant)],
    pub go_at: Option<std::time::Instant>,
    pub title: String,
    pub versus: bool,
    pub retry: &'static str,
    pub danger: bool,
}

fn draw_meter(f: &mut Frame, pending: u32, area: Rect, size: usize) {
    if area.width == 0 || pending == 0 {
        return;
    }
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
    if let (GameMode::Sprint { lines }, GameState::Playing) = (game.config().mode, game.state()) {
        let left = lines.saturating_sub(game.stats().lines) as usize;
        if (1..=EXPORT_HEIGHT - SHOWN_ABOVE).contains(&left)
            && let Some(row) = cells.get_mut(EXPORT_HEIGHT - left)
        {
            for c in row.iter_mut().filter(|c| **c == Px::Bg) {
                *c = Px::Fill(blend(rgb(GOLD), FIELD_BG, 0.22));
            }
        }
    }
    for (rows, at) in view.flashes {
        let t = at.elapsed().as_secs_f32() / FLASH_TIME.as_secs_f32();
        if t >= 1.0 {
            continue;
        }
        let a = (1.0 - t) * (1.0 - t);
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
    let above_rows = (SHOWN_ABOVE * size / 2) as u16;
    let frame = Rect { y: area.y + above_rows, height: area.height.saturating_sub(above_rows), ..area };
    f.render_widget(
        Block::new()
            .borders(ratatui::widgets::Borders::LEFT | ratatui::widgets::Borders::RIGHT | ratatui::widgets::Borders::BOTTOM)
            .border_style(Style::new().fg(if view.danger { RED } else { DIM }))
            .title_bottom(if view.danger { Line::from(" DANGER ").bold().fg(RED).centered() } else { Line::from(view.title.clone()).centered() }),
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
        GameState::Finished if matches!(game.config().mode, GameMode::Blitz { .. }) => Some(vec![
            Line::from("TIME UP").bold().fg(GOLD),
            Line::from(format!("{} points", s.score)).bold(),
            Line::from(format!("level {} · {} lines · {:.2} PPS", s.level(), s.lines, s.pps())),
            Line::from(view.retry).fg(DIM),
        ]),
        GameState::Finished => Some(vec![
            Line::from("FINISHED").bold().fg(GOLD),
            Line::from(fmt_time(s.elapsed_ms)).bold(),
            Line::from(format!("{:.2} PPS", s.pps())),
            Line::from(view.retry).fg(DIM),
        ]),
        GameState::TopOut => Some(vec![Line::from("TOP OUT").bold().fg(RED), Line::from(view.retry).fg(DIM)]),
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

fn draw_hold(f: &mut Frame, game: &riceltris_core::Game, area: Rect, size: usize) {
    if !game.config().hold {
        return;
    }
    let lines: Vec<Line> = match game.held_piece() {
        Some(k) => {
            let color = if game.hold_used() { DIM } else { piece_color(k) };
            piece_lines(k, color, size)
        }
        None => vec![],
    };
    f.render_widget(
        Paragraph::new(lines).centered().block(Block::bordered().title(" HOLD ").border_style(Style::new().fg(DIM))),
        area,
    );
}

fn draw_next(f: &mut Frame, game: &riceltris_core::Game, count: usize, area: Rect, size: usize) {
    if game.config().previews == 0 {
        return;
    }
    let mut lines = Vec::new();
    for &k in game.preview(count) {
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
    if let Some((info, at)) = &app.callout
        && at.elapsed() < CALLOUT_TIME
    {
        lines = callout_lines(info);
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
    let g = app.game();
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
        (GameMode::Blitz { secs }, _) => {
            lines.push(stat("Score", s.score.to_string()).fg(GOLD).bold());
            lines.push(stat("Level", s.level().to_string()));
            lines.push(stat("Left", fmt_time(secs as f64 * 1000.0 - s.elapsed_ms)).bold());
            lines.push(stat("Lines", s.lines.to_string()));
        }
        _ => lines.push(stat("Lines", s.lines.to_string())),
    }
    lines.push(stat("Time", fmt_time(s.elapsed_ms)).bold());
    lines.push(stat("PPS", format!("{:.2}", s.pps())));
    lines.push(stat("APM", format!("{:.1}", s.apm())));
    lines.push(stat("KPP", format!("{:.2}", s.kpp())));
    let fin = stat("Finesse", s.finesse_faults.to_string());
    lines.push(if s.finesse_faults > 0 { fin.fg(RED) } else { fin });
    let cheese = matches!(g.config().mode, GameMode::Cheese { .. });
    let pieces = stat(if cheese { "Blocks" } else { "Pieces" }, s.pieces.to_string());
    lines.push(if cheese { pieces.bold() } else { pieces });
    lines.push(stat("Attack", s.attack.to_string()));
    if s.b2b >= 1 {
        lines.push(stat("B2B", format!("×{}", s.b2b)).fg(GOLD));
    }
    if s.combo >= 1 {
        lines.push(stat("Combo", s.combo.to_string()).fg(ORANGE));
    }
    f.render_widget(Paragraph::new(lines).block(Block::bordered().border_style(Style::new().fg(DIM))), area);
}

const OVERLAY: [[(riceltris_core::GameAction, &str); 4]; 2] = {
    use riceltris_core::GameAction::*;
    [[(RotateCcw, "↺"), (RotateCw, "↻"), (Rotate180, "180"), (Hold, "H")], [(MoveLeft, "←"), (SoftDrop, "↓"), (MoveRight, "→"), (HardDrop, "⤓")]]
};
const OVERLAY_FLASH: Duration = Duration::from_millis(120);

fn action_color(a: riceltris_core::GameAction) -> Color {
    use riceltris_core::GameAction::*;
    match a {
        MoveLeft => Color::Rgb(79, 214, 227),
        MoveRight => Color::Rgb(79, 140, 240),
        SoftDrop => Color::Rgb(98, 212, 104),
        HardDrop => Color::Rgb(239, 79, 98),
        RotateCcw => Color::Rgb(245, 155, 61),
        RotateCw => Color::Rgb(242, 208, 75),
        Rotate180 => Color::Rgb(176, 93, 224),
        Hold => Color::Rgb(255, 122, 200),
        Restart => Color::Rgb(170, 179, 197),
    }
}

fn draw_input_overlay(f: &mut Frame, app: &App, area: Rect) {
    let mut lines = vec![Line::raw("")];
    for row in OVERLAY {
        let mut spans = vec![Span::raw(" ")];
        for (action, glyph) in row {
            let lit = match &app.replay {
                Some(_) => app.game().input_lit(action, OVERLAY_FLASH.as_secs_f64() * 1000.0),
                None => app.inputs.get(&action).is_some_and(|(held, at)| *held || at.elapsed() < OVERLAY_FLASH),
            };
            let style = if lit {
                Style::new().fg(Color::Black).bg(action_color(action)).bold()
            } else {
                Style::new().fg(DIM).bg(Color::Rgb(28, 32, 42))
            };
            spans.push(Span::styled(format!("{glyph:^4}"), style));
            spans.push(Span::raw(" "));
        }
        lines.push(Line::from(spans));
        lines.push(Line::raw(""));
    }
    lines.pop();
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_scoring(f: &mut Frame) {
    let gold = Color::Rgb(255, 181, 71);
    let mut lines = vec![Line::raw(""), Line::from("  CLEARS").fg(DIM).bold()];
    for (name, n) in riceltris_core::attack_table() {
        let color = if name.starts_with("T-Spin") { Color::Rgb(176, 93, 224) } else if name == "Quad" { Color::Rgb(79, 214, 227) } else { Color::White };
        lines.push(Line::from(vec![
            Span::styled(format!("  {name:<22}"), Style::new().fg(color)),
            Span::styled(format!("{n:>3}"), Style::new().fg(if n > 0 { gold } else { DIM }).bold()),
        ]));
    }
    lines.push(Line::raw(""));
    lines.push(Line::from("  BONUSES").fg(DIM).bold());
    lines.push(Line::from(vec![Span::raw(format!("  {:<22}", "Back-to-back")), Span::styled(format!("{:>3}", format!("+{}", riceltris_core::B2B_BONUS)), Style::new().fg(gold).bold())]));
    lines.push(Line::from(vec![Span::raw(format!("  {:<22}", "All clear")), Span::styled(format!("{:>3}", format!("+{}", riceltris_core::ALL_CLEAR_BONUS)), Style::new().fg(gold).bold())]));
    lines.push(Line::raw(""));
    lines.push(Line::from("  COMBO BONUS (combo count: bonus)").fg(DIM).bold());
    let table = riceltris_core::COMBO_BONUS;
    let cells: Vec<Span> = table
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let last = i == table.len() - 1;
            Span::styled(format!(" {}{}:+{} ", i, if last { "+" } else { "" }, v), Style::new().fg(if *v > 0 { gold } else { DIM }))
        })
        .collect();
    lines.push(Line::from([vec![Span::raw(" ")], cells[..6].to_vec()].concat()));
    lines.push(Line::from([vec![Span::raw(" ")], cells[6..].to_vec()].concat()));
    lines.push(Line::raw(""));
    lines.push(Line::from("  Attacks cancel your incoming garbage first; the rest is sent.").fg(DIM));
    let area = f.area();
    let w = 70.min(area.width);
    let h = (lines.len() as u16 + 2).min(area.height);
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    f.render_widget(Clear, r);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_style(Style::new().fg(Color::Rgb(90, 90, 120)))
                .title(Span::styled(" SCORING ", Style::new().fg(gold).bold()))
                .title_bottom(Line::from(" Esc back ").centered().fg(DIM)),
        ),
        r,
    );
}

fn draw_info(f: &mut Frame, app: &App, area: Rect) {
    let key = Style::new().fg(Color::Black).bg(Color::Rgb(200, 200, 215)).bold();
    let esc = if app.practice.is_some() { " back to replay " } else { " menu " };
    let mut lines = vec![
        Line::from(vec![Span::styled(" Esc ", key), Span::raw(esc), Span::styled(" Start ", key)]),
        Line::raw(""),
    ];
    for name in app.pads.names() {
        lines.push(Line::from(format!("pad: {name}")).fg(Color::Rgb(120, 200, 120)));
    }
    if app.can_paint() {
        let swatch = if app.brush == cell::EMPTY { Span::raw(" erase ") } else { Span::styled("    ", Style::new().bg(cell_color(app.brush))) };
        lines.push(Line::from(vec![Span::styled("PAINT ", Style::new().fg(GOLD).bold()), swatch]));
        lines.push(Line::from("drag: paint").fg(DIM));
        lines.push(Line::from("right: erase · 0-8").fg(DIM));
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
            (Item::ResetBindings, _) | (Item::Replays, _) | (Item::Multiplayer, _) => lines.push(Line::raw("")),
            _ => {}
        }
        let selected = i == menu.sel;
        let (a, b, c): (String, String, String) = match item {
            Item::Resume => ("Resume".into(), String::new(), String::new()),
            Item::Multiplayer if app.online.is_some() => ("Leave room".into(), String::new(), "back to solo play".into()),
            Item::Multiplayer => ("Multiplayer".into(), String::new(), "host or join a room: LAN, VPN or a forwarded port".into()),
            Item::Mode(m) => {
                let mode = crate::settings::MODES[m];
                let dot = if st.mode == mode.0 { "●" } else { "○" };
                (format!("{dot} {}", mode.1.name()), String::new(), String::new())
            }
            Item::Volume => (
                "Sound".into(),
                if st.volume <= 0.0 { "off".into() } else { format!("{:.0}%", st.volume) },
                if app.audio.available() || st.volume <= 0.0 {
                    String::new()
                } else {
                    crate::audio::UNAVAILABLE_HINT.into()
                },
            ),
            Item::SoundPack => (
                "Sound pack".into(),
                if st.sound_pack.is_empty() { "Classic".into() } else { st.sound_pack.trim_start_matches(crate::audio::VOICE_PREFIX).to_string() },
                crate::audio::packs_dir().map(|d| format!("←→  folders in {}", d.display())).unwrap_or_default(),
            ),
            Item::Skin => (
                "Skin".into(),
                if st.skin.is_empty() { "Classic".into() } else { st.skin.trim_start_matches(riceltris_core::skin::BUILTIN_PREFIX).to_string() },
                crate::skins::dir().map(|d| format!("←→  .png / .toml in {}", d.display())).unwrap_or_default(),
            ),
            Item::InputDisplay => (
                "Input display".into(),
                if st.input_display { "On".into() } else { "Off".into() },
                "the buttons you press, in solo play and replays  ·  ←→".into(),
            ),
            Item::VersusIntro => (
                "Versus intro".into(),
                if st.versus_intro { "On".into() } else { "Off".into() },
                "who you play, announced in the countdown  ·  ←→".into(),
            ),
            Item::Randomizer => (
                "Randomizer".into(),
                st.randomizer().name().into(),
                match st.randomizer() {
                    riceltris_core::Randomizer::SevenBag => "each piece once per 7  ·  ←→ change",
                    riceltris_core::Randomizer::FourteenBag => "each piece twice per 14  ·  ←→ change",
                    riceltris_core::Randomizer::Random => "fully random  ·  ←→ change",
                }
                .into(),
            ),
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
            Item::Replays => ("Replays".into(), String::new(), "watch saved rounds".into()),
            Item::About => ("About".into(), String::new(), "credits and licenses".into()),
            Item::Scoring => ("Scoring".into(), String::new(), "attack and combo tables".into()),
            Item::Update => {
                use crate::update::{Status, VERSION};
                match &app.updater.status {
                    Status::Checking => ("Update".into(), format!("v{VERSION}"), "checking for updates…".into()),
                    Status::UpToDate => ("Update".into(), format!("v{VERSION}"), "up to date  ·  Enter checks again".into()),
                    Status::Available(r) => {
                        (format!("Update to v{}", r.version), format!("v{VERSION}"), "new version  ·  Enter installs".into())
                    }
                    Status::Installing(v) => (format!("Updating to v{v}…"), String::new(), "downloading".into()),
                    Status::Installed(v) => {
                        (format!("Restart into v{v}"), String::new(), "installed  ·  Enter restarts".into())
                    }
                    Status::Failed(e) => ("Update".into(), format!("v{VERSION}"), format!("{e}  ·  Enter retries")),
                }
            }
            Item::Quit => ("Quit".into(), String::new(), String::new()),
        };
        let marker = if selected { Span::styled(" ▶ ", Style::new().fg(accent).bold()) } else { Span::raw("   ") };
        let base = if selected { Style::new().fg(Color::White).bold() } else { Style::new().fg(Color::Rgb(200, 200, 210)) };
        let top_level =
            matches!(item, Item::Resume | Item::Quit | Item::ResetBindings | Item::ResetCc | Item::Update | Item::Replays | Item::About | Item::Scoring | Item::Multiplayer);
        let indent = if top_level { "" } else { "  " };
        let label_w = if top_level && !matches!(item, Item::Update | Item::Replays | Item::About | Item::Scoring | Item::Multiplayer) || matches!(item, Item::Mode(_)) {
            40
        } else {
            20
        };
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
                .border_style(Style::new().fg(Color::Rgb(90, 90, 120)))
                .title(Span::styled(" MENU ", Style::new().fg(accent).bold())),
        ),
        r,
    );
}
