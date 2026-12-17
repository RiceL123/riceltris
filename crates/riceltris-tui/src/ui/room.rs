use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};
use riceltris_core::board::cell;
use riceltris_core::{EXPORT_HEIGHT, GameState, GarbageStyle, Randomizer, SHOWN_ABOVE, WIDTH};
use riceltris_net::protocol::{ChatLine, Mode, PlayerId, RoomPhase, gravity_about, gravity_name};

use super::{DIM, FIELD_BG, GOLD, Px, RED, blend, cell_color, render_cells, rgb, stat};
use crate::online::{Online, Row};

const ACCENT: Color = Color::Rgb(120, 220, 170);
const TEAM_COLORS: [Color; 4] =
    [Color::Rgb(110, 170, 255), Color::Rgb(255, 120, 120), Color::Rgb(120, 220, 120), Color::Rgb(240, 200, 90)];
const SELECTED_BG: Color = Color::Rgb(34, 34, 52);

fn mini_dims(size: usize) -> (u16, u16) {
    ((WIDTH * size) as u16 + 2, ((EXPORT_HEIGHT - SHOWN_ABOVE) * size).div_ceil(2) as u16 + 2)
}

fn layout(area: Rect, size: usize) -> (u16, u16) {
    let (w, h) = mini_dims(size);
    ((area.width / w).max(1), (area.height / h).max(1))
}

fn pick_size(area: Rect, n: usize) -> usize {
    [2, 1].into_iter().find(|&s| {
        let (cols, rows) = layout(area, s);
        (cols * rows) as usize >= n && mini_dims(s).1 <= area.height
    })
    .unwrap_or(1)
}

pub fn grid_width(area: Rect, n: usize) -> u16 {
    let half = Rect { width: area.width / 2, ..area };
    let size = pick_size(half, n);
    let (w, h) = mini_dims(size);
    let rows = (area.height / h).max(1) as usize;
    (n.div_ceil(rows) as u16 * w).min(half.width.max(w))
}

pub fn team_color(team: u8) -> Color {
    TEAM_COLORS[team as usize % TEAM_COLORS.len()]
}

fn name_style(o: &Online, id: PlayerId) -> Style {
    match (o.room.mode(), o.room.player(id)) {
        (Mode::Teams { .. }, Some(p)) => Style::new().fg(team_color(p.team)).bold(),
        _ => Style::new().fg(Color::White).bold(),
    }
}

pub fn draw_grid(f: &mut Frame, o: &Online, ids: &[PlayerId], area: Rect) {
    let size = pick_size(area, ids.len());
    let (w, h) = mini_dims(size);
    let (cols, rows) = layout(area, size);
    let fit = (cols * rows) as usize;
    let shown = if ids.len() > fit { fit.saturating_sub(1) } else { ids.len() };
    for (i, &id) in ids.iter().take(shown).enumerate() {
        let r = Rect { x: area.x + (i as u16 % cols) * w, y: area.y + (i as u16 / cols) * h, width: w, height: h };
        draw_mini(f, o, id, r.intersection(area), size);
    }
    if shown < ids.len() {
        let i = shown as u16;
        let r = Rect { x: area.x + (i % cols) * w, y: area.y + (i / cols) * h, width: w, height: 3 };
        f.render_widget(Paragraph::new(format!("+{} more", ids.len() - shown)).fg(DIM), r.intersection(area));
    }
}

fn draw_mini(f: &mut Frame, o: &Online, id: PlayerId, area: Rect, size: usize) {
    let player = o.room.player(id);
    let out = player.is_some_and(|p| !p.alive) || o.room.board(id).is_some_and(|g| g.state() == GameState::TopOut);
    let mut block = Block::bordered()
        .border_style(Style::new().fg(if out { RED } else { DIM }))
        .title(Span::styled(format!(" {} ", o.room.player_name(id)), name_style(o, id)));
    let Some(game) = o.room.board(id) else {
        f.render_widget(block.title_bottom(Line::from(" waiting ").fg(DIM)), area);
        return;
    };
    let pending = game.pending_garbage();
    if pending > 0 {
        block = block.title_bottom(Line::from(format!(" +{pending} ")).fg(RED));
    }
    if let Some(t) = o.room.target_of(id).filter(|_| !out) {
        block = block.title_bottom(Line::from(format!(" → {} ", o.room.player_name(t))).right_aligned().fg(DIM));
    }
    if game.state() == GameState::Finished {
        block = block.border_style(Style::new().fg(GOLD));
    }
    let bytes = game.board_bytes();
    let flashes = o.flashes.get(&id);
    let mut cells: Vec<Vec<Px>> = bytes
        .chunks(WIDTH)
        .skip(SHOWN_ABOVE)
        .map(|row| {
            row.iter()
                .map(|&c| {
                    if c == cell::EMPTY {
                        Px::Bg
                    } else if c & cell::GHOST_FLAG != 0 {
                        Px::Fill(blend(rgb(cell_color(c)), FIELD_BG, 0.3))
                    } else if out {
                        Px::Fill(blend(rgb(cell_color(c)), FIELD_BG, 0.35))
                    } else {
                        Px::Fill(rgb(cell_color(c)))
                    }
                })
                .collect()
        })
        .collect();
    for (rows, at) in flashes.into_iter().flatten() {
        let t = at.elapsed().as_secs_f32() / super::FLASH_TIME.as_secs_f32();
        for &r in rows.iter().filter(|_| t < 1.0) {
            if let Some(row) = (r as usize).checked_sub(SHOWN_ABOVE).and_then(|r| cells.get_mut(r)) {
                row.iter_mut().for_each(|c| *c = Px::Fill(blend((255, 255, 255), c.rgb().unwrap_or(FIELD_BG), 1.0 - t)));
            }
        }
    }
    let inner = block.inner(area);
    f.render_widget(block, area);
    f.render_widget(Paragraph::new(render_cells(&cells, size, false)), inner);
    if out {
        let r = Rect { y: inner.y + inner.height / 2, height: 1, ..inner };
        f.render_widget(Paragraph::new(Line::from("K.O.").bold().fg(RED).centered()), r);
    }
}

fn chat_line(o: &Online, l: &ChatLine) -> Line<'static> {
    match l.from {
        Some(p) => Line::from(vec![Span::styled(format!("{}: ", l.name), name_style(o, p)), Span::raw(l.text.clone())]),
        None => Line::from(Span::styled(l.text.clone(), Style::new().fg(DIM).italic())),
    }
}

fn input_line(o: &Online, width: usize) -> Line<'static> {
    let text: String = o.input.chars().rev().take(width.saturating_sub(4)).collect::<Vec<_>>().into_iter().rev().collect();
    Line::from(vec![Span::styled("> ", Style::new().fg(ACCENT).bold()), Span::raw(text), Span::raw("▏")]).style(Style::new().bg(SELECTED_BG))
}

fn wrapped_height(line: &Line, width: usize) -> usize {
    line.width().max(1).div_ceil(width.max(1))
}

pub fn draw_chat(f: &mut Frame, o: &Online, area: Rect) {
    if area.height < 4 {
        return;
    }
    let width = area.width.saturating_sub(2) as usize;
    let typing = o.chatting;
    let room_for = area.height.saturating_sub(3) as usize;
    let mut lines: Vec<Line> = Vec::new();
    let mut used = 0;
    for l in o.room.chat_log().collect::<Vec<_>>().into_iter().rev() {
        let line = chat_line(o, l);
        used += wrapped_height(&line, width);
        if used > room_for {
            break;
        }
        lines.insert(0, line);
    }
    let pad = room_for.saturating_sub(lines.iter().map(|l| wrapped_height(l, width)).sum());
    let mut body: Vec<Line> = vec![Line::raw(""); pad];
    body.extend(lines);
    body.push(if typing { input_line(o, width) } else { Line::from("Enter: chat").fg(DIM) });
    f.render_widget(
        Paragraph::new(body)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" CHAT ").border_style(Style::new().fg(if typing { ACCENT } else { DIM }))),
        area,
    );
}

pub fn status_lines(o: &Online) -> Vec<Line<'static>> {
    let room = &o.room;
    let score = |p: Option<PlayerId>| p.and_then(|p| room.player(p)).map_or(0, |p| p.score);
    let mut lines = vec![
        stat("Round", room.round().to_string()),
        stat("Score", format!("{} – {}", score(o.focus()), score(o.duel_opponent()))).bold(),
        stat("Mode", room.mode().name()),
        stat("Garbage", room.passthrough().name().to_string()),
    ];
    if let Some(reason) = room.closed() {
        lines.push(Line::raw(""));
        lines.push(Line::from("Disconnected").fg(RED).bold());
        lines.push(Line::from(reason.to_string()).fg(RED));
    }
    lines
}

fn code_lines(code: &str, width: usize) -> Vec<Line<'static>> {
    code.as_bytes()
        .chunks(width.max(10))
        .map(|c| Line::from(Span::styled(String::from_utf8_lossy(c).to_string(), Style::new().fg(ACCENT).bold())))
        .collect()
}

fn marker(selected: bool) -> Span<'static> {
    if selected { Span::styled(" ▶ ", Style::new().fg(ACCENT).bold()) } else { Span::raw("   ") }
}

fn row_line(selected: bool, label: &str, value: String, about: &str) -> Line<'static> {
    let base = if selected { Style::new().fg(Color::White).bold() } else { Style::new().fg(Color::Rgb(200, 200, 210)) };
    let line = Line::from(vec![
        marker(selected),
        Span::styled(format!("{label:<18}"), base),
        Span::styled(value, Style::new().fg(ACCENT)),
        Span::styled(format!("  {about}"), Style::new().fg(DIM)),
    ]);
    if selected { line.style(Style::new().bg(SELECTED_BG)) } else { line }
}

fn results(o: &Online, lines: &mut Vec<Line<'static>>) {
    let room = &o.room;
    let names = |ids: &[PlayerId]| ids.iter().map(|&p| room.player_name(p)).collect::<Vec<_>>().join(", ");
    let head = match (room.phase(), room.winners()) {
        (RoomPhase::Finished, _) => match room.bracket().and_then(|b| b.champion()) {
            Some(c) => format!("{} wins the tournament", room.player_name(c)),
            None => "Tournament over".into(),
        },
        (_, []) => format!("Round {} is a draw", room.round()),
        (_, w) if matches!(room.mode(), Mode::Teams { .. }) => format!("Team {} wins round {}", names(w), room.round()),
        (_, w) => format!("{} wins round {}", names(w), room.round()),
    };
    lines.push(Line::from(head).fg(GOLD).bold());
    let standings = room.standings();
    let shown: Vec<Span> = standings
        .iter()
        .map(|&(p, place)| Span::styled(format!("{place}. {}   ", room.player_name(p)), name_style(o, p)))
        .collect();
    if !shown.is_empty() {
        lines.push(Line::from(shown));
    }
}

fn bracket(o: &Online, lines: &mut Vec<Line<'static>>) {
    let room = &o.room;
    let Some(b) = room.bracket() else { return };
    let current = room.current_pair();
    for (r, round) in b.rounds.iter().enumerate() {
        let title = match b.rounds.len() - r {
            1 => "Final".to_string(),
            2 => "Semis".to_string(),
            _ => format!("Round {}", r + 1),
        };
        let mut spans = vec![Span::styled(format!("{title:<9}"), Style::new().fg(DIM))];
        for p in round {
            let name = |x: Option<PlayerId>| x.map_or("?".to_string(), |x| room.player_name(x));
            let text = match (p.a, p.b) {
                (Some(a), None) | (None, Some(a)) if p.bye => format!("{} (bye)", room.player_name(a)),
                (a, c) => format!("{} {}–{} {}", name(a), p.wins[0], p.wins[1], name(c)),
            };
            let live = p.players().is_some() && p.players() == current && p.winner.is_none();
            let style = match p.winner {
                Some(_) => Style::new().fg(Color::Rgb(170, 170, 185)),
                None if live => Style::new().fg(GOLD).bold(),
                None => Style::new().fg(Color::White),
            };
            spans.push(Span::styled(text, style));
            spans.push(Span::raw("   "));
        }
        lines.push(Line::from(spans));
    }
}

pub fn draw_panel(f: &mut Frame, o: &Online) {
    let area = f.area();
    let w = 104.min(area.width);
    let text_w = w.saturating_sub(4) as usize;
    let room = &o.room;
    let mut lines: Vec<Line> = vec![Line::raw("")];
    let rows = o.rows();
    let sel = o.selected();
    let hint: String;
    if let Some(reason) = room.closed() {
        lines.push(Line::from("Disconnected").fg(RED).bold());
        lines.push(Line::from(reason.to_string()).fg(RED));
        hint = "Enter: back to solo".into();
    } else if !room.welcomed() {
        if let Some(code) = &o.answer {
            lines.push(Line::from("Send this code back to the host:").fg(Color::White));
            lines.extend(code_lines(code, text_w));
            lines.push(Line::raw(""));
        }
        let msg = match (o.connecting() > 0, o.answer.is_some()) {
            (true, true) => "waiting for the host to enter your code…",
            (true, false) => "connecting to the host…",
            (false, _) => "connected, joining the room…",
        };
        lines.push(Line::from(msg).fg(DIM).italic());
        if o.unverified {
            lines.push(Line::from("joining by address: the host's identity is not checked (a room code checks it)").fg(DIM));
        }
        if o.copied {
            lines.push(Line::from("(also sent to your clipboard if this terminal allows it; otherwise select it)").fg(DIM));
        }
        hint = if o.answer.is_some() { "Tab copy code  ·  Esc menu" } else { "Esc menu" }.into();
    } else {
        let host_name = room.player_name(0);
        let phase = match room.phase() {
            RoomPhase::Lobby => "in the lobby",
            RoomPhase::Playing => "playing",
            RoomPhase::RoundOver => "between rounds",
            RoomPhase::Finished => "tournament over",
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{host_name}'s room"), Style::new().fg(Color::White).bold()),
            Span::styled(format!("  ·  {}  ·  garbage {}  ·  {phase}", room.mode().name(), room.passthrough().name()), Style::new().fg(DIM)),
        ]));
        if o.unverified {
            lines.push(Line::from("joined by address: the host's identity was not checked").fg(DIM));
        }
        if let Some(code) = o.room_code() {
            lines.push(Line::raw(""));
            lines.push(Line::from("Room code: anyone who pastes it joins, no reply needed").fg(Color::White));
            lines.extend(code_lines(code, text_w));
            lines.push(Line::from(vec![
                Span::styled("or join by address  ", Style::new().fg(DIM)),
                Span::styled(o.addresses().join("  "), Style::new().fg(ACCENT)),
            ]));
            if let Some(port) = o.port() {
                lines.push(Line::from(format!("forward UDP port {port} on your router to let players in over the internet")).fg(DIM));
            }
            if o.copied {
                lines.push(Line::from("(the code was also sent to your clipboard if this terminal allows it; Tab sends it again)").fg(DIM));
            }
        }
        if matches!(room.phase(), RoomPhase::RoundOver | RoomPhase::Finished) {
            lines.push(Line::raw(""));
            results(o, &mut lines);
        }
        if matches!(room.mode(), Mode::Knockout { .. }) && room.bracket().is_some() {
            lines.push(Line::raw(""));
            bracket(o, &mut lines);
        }
        lines.push(Line::raw(""));
        let mut typed_map = None;
        for &row in rows.iter().filter(|r| !matches!(r, Row::Player(_))) {
            let s = sel == Some(row);
            lines.extend(typed_map.take());
            lines.push(match row {
                Row::Mode => row_line(s, "Mode", format!("◀ {} ▶", room.mode().name()), room.mode().about()),
                Row::FirstTo => match room.mode() {
                    Mode::Knockout { first_to } => row_line(s, "Match length", format!("◀ first to {first_to} ▶"), "games a player must win to advance"),
                    _ => continue,
                },
                Row::Passthrough => row_line(s, "Garbage passthrough", format!("◀ {} ▶", room.passthrough().name()), room.passthrough().about()),
                Row::Bag => {
                    let bag = Randomizer::from_id(&room.settings().randomizer).unwrap_or(Randomizer::SevenBag);
                    row_line(s, "Piece bag", format!("◀ {} ▶", bag.name()), "how the next pieces are drawn")
                }
                Row::Damage => row_line(s, "Damage", format!("◀ {}% ▶", room.settings().attack_percent), "scales every attack"),
                Row::Garbage => {
                    let g = GarbageStyle::from_id(&room.settings().garbage).unwrap_or(GarbageStyle::Clean);
                    row_line(s, "Garbage", format!("◀ {} ▶", g.name()), g.about())
                }
                Row::Gravity => {
                    let ms = room.settings().gravity_ms;
                    row_line(s, "Gravity", format!("◀ {} ▶", gravity_name(ms)), gravity_about(ms))
                }
                Row::Previews => row_line(s, "Previews", format!("◀ {} ▶", room.settings().previews), "next pieces everyone can see"),
                Row::Hold => row_line(s, "Hold", format!("◀ {} ▶", if room.settings().hold { "on" } else { "off" }), "keeping a piece for later"),
                Row::Map => {
                    if o.typing_map {
                        typed_map = Some(input_line(o, text_w));
                        row_line(s, "Map", "typing".into(), "/ between rows, bottom row last: . empty  # garbage  IJLOSTZ")
                    } else {
                        row_line(s, "Map", format!("◀ {} ▶", room.settings().map_name()), "starting rows  ·  Enter to type your own")
                    }
                }
                Row::Start => row_line(
                    s,
                    if room.round() == 0 { "Start" } else { "Next round" },
                    String::new(),
                    match room.mode() {
                        Mode::Knockout { .. } => "plays the next match of the bracket",
                        _ => "everyone in the room plays",
                    },
                ),
                Row::Ready => row_line(s, "Ready", if room.ready() { "yes".into() } else { "no".into() }, "tells the host you are ready"),
                Row::Chat => row_line(s, "Chat", String::new(), "Enter, type, Enter to send"),
                Row::Player(_) => continue,
            });
        }
        lines.push(Line::raw(""));
        lines.push(Line::from(format!("PLAYERS ({}/8)", room.players().iter().filter(|p| p.connected).count())).fg(DIM).bold());
        for p in room.players() {
            let row = Row::Player(p.id);
            let s = sel == Some(row) && rows.contains(&row);
            let mut tags = Vec::new();
            if p.id == 0 {
                tags.push("host".to_string());
            }
            if Some(p.id) == room.me() {
                tags.push("you".to_string());
            }
            if !p.connected {
                tags.push("left".to_string());
            }
            let mut spans = vec![
                marker(s),
                Span::styled(format!("{:<26}", format!("{} {}", p.name, if tags.is_empty() { String::new() } else { format!("({})", tags.join(", ")) })), name_style(o, p.id)),
            ];
            if let Mode::Teams { .. } = room.mode() {
                spans.push(Span::styled(format!("team {:<4}", p.team + 1), Style::new().fg(team_color(p.team))));
            }
            spans.push(Span::styled(format!("score {:<4}", p.score), Style::new().fg(Color::Rgb(200, 200, 210))));
            if let Some(place) = p.place {
                spans.push(Span::styled(format!("place {place:<3}"), Style::new().fg(if place == 1 { GOLD } else { DIM })));
            }
            if p.ready && room.phase() != RoomPhase::Playing {
                spans.push(Span::styled("ready", Style::new().fg(ACCENT)));
            }
            if room.phase() == RoomPhase::Playing && p.playing {
                spans.push(Span::styled(if p.alive { "playing" } else { "out" }, Style::new().fg(if p.alive { ACCENT } else { RED })));
            }
            let line = Line::from(spans);
            lines.push(if s { line.style(Style::new().bg(SELECTED_BG)) } else { line });
        }
        // A short terminal shows less chat before it loses any of the rows above.
        let room_left = (area.height as usize).saturating_sub(lines.len() + 8).clamp(1, 6);
        let chat: Vec<Line> = room.chat_log().collect::<Vec<_>>().into_iter().rev().take(room_left).rev().map(|l| chat_line(o, l)).collect();
        if !chat.is_empty() || (o.chatting && !o.typing_map) {
            lines.push(Line::raw(""));
            lines.push(Line::from("CHAT").fg(DIM).bold());
            lines.extend(chat);
            if o.chatting && !o.typing_map {
                lines.push(input_line(o, text_w));
            }
        }
        hint = if o.typing_map {
            "Enter use map  ·  Esc cancel".into()
        } else if o.chatting {
            "Enter send  ·  Esc cancel".into()
        } else if o.is_host() {
            let team = if matches!(room.mode(), Mode::Teams { .. }) { "  ·  ←→ team" } else { "" };
            format!("↑↓ choose  ·  Enter  ·  ←→ change{team}  ·  Del remove player  ·  Tab copy code  ·  T chat  ·  Esc menu")
        } else {
            "↑↓ choose  ·  Enter  ·  T chat  ·  Esc menu".into()
        };
    }
    if let Some(e) = &o.error {
        lines.push(Line::raw(""));
        lines.push(Line::from(e.clone()).fg(RED));
    }
    lines.push(Line::raw(""));
    let key = Style::new().fg(Color::Black).bg(Color::Rgb(200, 200, 215)).bold();
    lines.push(Line::from(vec![Span::styled(" ROOM ", key), Span::raw("  "), Span::styled(hint, Style::new().fg(DIM))]));
    let h = (lines.len() as u16 + 2).min(area.height);
    let overflow = (lines.len() + 2).saturating_sub(area.height as usize);
    if overflow > 0 {
        lines.drain(1..1 + overflow.min(lines.len().saturating_sub(2)));
    }
    let r = Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h };
    f.render_widget(Clear, r);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_style(Style::new().fg(Color::Rgb(90, 90, 120)))
                .padding(ratatui::widgets::Padding::horizontal(1))
                .title(Span::styled(" MULTIPLAYER ", Style::new().fg(ACCENT).bold())),
        ),
        r,
    );
}
