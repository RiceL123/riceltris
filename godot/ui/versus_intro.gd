class_name VersusIntro
extends Node2D
## The announcement over a versus game's countdown: a bar across the middle of the screen says who plays whom, you on
## the left and who you play on the right, with the count on a tile of the accent between them. It is cut as the menu's
## cards are, in their colours: slanted slabs in the dark theme, one white and one dark; in the light one rounded, one of
## paper and one black. It is gone again before the last number is done, so the GO is clean. The web game draws the same,
## on the same clock (site/src/versus.js).
##
## main.gd calls start() the frame a countdown with an opponent begins, follow() on each frame of it and stop() after.

## In ms: the sides slide out from behind the tile at the start of the count, and back `CLEAR` before it ends.
const OPENING := 260.0
const CLOSING := 200.0
const CLEAR := 120.0
## Each number comes in a little large.
const POP := 160.0
## The bar's length, and the tile's width and height, in heights of the bar; and how far the dark theme's ends lean.
const LONG := 7.6
const TILE := Vector2(1.12, 1.36)
const LEAN := 0.3
## The menu's cards.
const CARD := Color("e3e2dc")

## {"you": name, "name": the opponent's, "what": what goes under it}
var _info := {}
var _total := 2100.0
var _step := 700.0
var _left := 0.0
var _digit := 0
var _motion := true
var _on := false
## How much of the bottom of the screen to keep the bar off: the touch buttons, when they are shown.
var clear_below := 0.0


func _init() -> void:
	visible = false


## Begins the announcement of `info` for a countdown `total_ms` long in steps of `step_ms`; with `motion` false (reduced
## motion, or effects off) it only fades in and out.
func start(info: Dictionary, total_ms: float, step_ms: float, motion: bool) -> void:
	_info = info
	_total = maxf(total_ms, 1.0)
	_step = maxf(step_ms, 1.0)
	_motion = motion
	_on = true
	follow(_total, int(ceilf(_total / _step)))


## Moves the announcement to where the countdown is: `left_ms` of it to go, showing `digit`.
func follow(left_ms: float, digit: int) -> void:
	if not _on:
		return
	_left = left_ms
	_digit = digit
	visible = _left > CLEAR
	if visible:
		queue_redraw()


func stop() -> void:
	_on = false
	visible = false


## Whether this countdown is announced, though the panel may be gone already or be behind the menu.
func running() -> bool:
	return _on


func _draw() -> void:
	if not _on:
		return
	var vp := get_viewport_rect().size
	var light := Style.light
	var shut := clampf(1.0 - (_left - CLEAR) / CLOSING, 0.0, 1.0)
	var open := (1.0 - pow(1.0 - clampf((_total - _left) / OPENING, 0.0, 1.0), 3.0)) * (1.0 - pow(shut, 3.0))
	modulate.a = clampf(open * 2.0, 0.0, 1.0) if _motion else open
	# The game behind, dimmed to its ground.
	draw_rect(Rect2(Vector2.ZERO, vp), Color(Style.bg(), 0.72))
	var room := vp.y - clear_below
	var bar := roundf(maxf(64.0, minf(minf(150.0, room * 0.2), (vp.x - 24.0) / 6.2)))
	var half := minf(vp.x - 16.0 - (0.0 if light else bar * LEAN), bar * LONG) / 2.0
	var at := Vector2(vp.x, room) / 2.0
	var reach := half * open if _motion else half
	# A side is cut to where its words are only while it slides, by the tile over their inner ends.
	var inner := bar * (TILE.x / 2.0 + 0.24)
	var wide := half - inner - bar * (0.24 if light else 0.36)
	var words := clampf((reach / half - 0.6) / 0.4, 0.0, 1.0)
	for side: int in [-1, 1]:
		var mine := side < 0
		var r := Rect2(at.x - reach if mine else at.x, at.y - bar / 2.0, reach, bar)
		if light:
			var round := [mine, not mine, not mine, mine]
			Style.rounded(self, r, Style.panel() if mine else Color.BLACK, bar * 0.22, round)
			if mine and reach > bar:
				Style.surface(self, Style.rounded_points(r.grow(-0.5), bar * 0.22, round))
		else:
			var pts := _slanted(r, bar * LEAN)
			draw_colored_polygon(pts, CARD if mine else Style.PANEL)
			if not mine:
				pts.append(pts[0])
				draw_polyline(pts, Style.LINE, 1.0, true)
		if words <= 0.0:
			continue
		var x := at.x + side * inner - side * (half - reach)
		var who := str(_info.get("you" if mine else "name", "")).strip_edges().to_upper()
		if who == "":
			who = "YOU" if mine else "OPPONENT"
		var what: String = "PLAYER" if mine else str(_info.get("what", "OPPONENT"))
		_fitted(x, at.y + bar * 0.13, who, bar * 0.52, wide, Color(Style.INK if mine else Style.ON_INK, words), 700, 0.01, mine)
		_fitted(x, at.y + bar * 0.35, what, maxf(11.0, bar * 0.15), wide, Color(Style.INK, 0.66 * words) if mine else Color("a3a19a", words),
			600, 0.1, mine)
	if _digit > 0:
		var pop := 1.0 - clampf(fposmod(_total - _left, _step) / POP, 0.0, 1.0) if _motion else 0.0
		count(self, at, bar * TILE.y * (1.0 + 0.08 * pop), str(_digit))


## The corners of `r` leaning by `lean` from its foot to its head.
static func _slanted(r: Rect2, lean: float) -> PackedVector2Array:
	var k := Vector2(lean / 2.0, 0.0)
	return PackedVector2Array([r.position + k, Vector2(r.end.x, r.position.y) + k, r.end - k, Vector2(r.position.x, r.end.y) - k])


## Draws `s` on the line at the height `y`, from `x` or, with `ends`, up to it, set smaller where it is wider than `room`.
func _fitted(x: float, y: float, s: String, size: float, room: float, color: Color, weight: int, tracking: float, ends: bool) -> void:
	var px := maxi(6, int(size))
	var w := Style.text_width(s, px, Style.DISPLAY, weight, tracking)
	if w > room:
		px = maxi(6, int(px * maxf(room, 1.0) / w))
		w = Style.text_width(s, px, Style.DISPLAY, weight, tracking)
	Style.text(self, Vector2(x - w if ends else x, y), s, px, color, Style.DISPLAY, weight, tracking)


## Draws the number counting down on its tile, `h` tall, in the middle of `at`: on a board, and in the announcement.
static func count(ci: CanvasItem, at: Vector2, h: float, digit: String) -> void:
	var size := Vector2(h * TILE.x / TILE.y, h)
	var r := Rect2(at - size / 2.0, size)
	if Style.light:
		Style.rounded(ci, r, Style.YELLOW, h * 0.2)
	else:
		var pts := _slanted(r, h * LEAN)
		ci.draw_colored_polygon(pts, Style.YELLOW)
		pts.append(pts[0])
		ci.draw_polyline(pts, Style.YELLOW, 1.0, true)
	# The light theme's face is wide, and is set smaller to stay on the tile.
	Style.text_inked(ci, at, digit, int(h * (0.72 if Style.light else 0.92)), Style.INK, Style.DISPLAY, 700)
