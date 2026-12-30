class_name VersusIntro
extends Node2D
## The announcement over a versus game's countdown: the screen dims, a band across its middle splits along a slanted
## seam into two plates that slide in from the sides, you on the left and who you play on the right, a VS stamp lands
## on the seam with the countdown under it, and all of it slides back out before the last number is done, so the GO
## is clean. The dark theme draws it as a dark screen with scanlines and a glowing seam; the light one as print, paper
## and ink with hard shadows and a stamp. The web game draws the same, on the same clock (site/src).
##
## main.gd calls start() the frame a countdown with an opponent begins, follow() on each frame of it and stop() after.

## The clock, in ms from the countdown's start (`_total` is its whole length): when the screen dims, the plates slide
## in, the stamp lands, the words come in one after another, and when it all leaves and is gone.
const DIM_IN := 200.0
const SLIDE_IN := 260.0
const STAMP_FROM := 180.0
const STAMP_TO := 420.0
const SHAKE := 110.0
const WORDS_FROM := 260.0
const WORD_STEP := 60.0
const WORD_TIME := 200.0
const OUT_FROM := 600.0
const OUT_TO := 250.0
const DIM := 0.55
## The band's height as a share of the window's, the seam's lean from upright, and how far the stamp comes down from.
const BAND := 0.38
const SEAM_LEAN := 12.0
const STAMP_START := 2.2

## {"you": name, "label": over the opponent's name, "name": the opponent's, "lines": the bot's tunings, one a line}
var _info := {}
var _total := 2100.0
var _step := 700.0
var _t := 0.0
var _left := 0.0
var _digit := 0
var _motion := true
var _on := false
## How much of the bottom of the screen to keep the band off: the touch buttons, when they are shown.
var clear_below := 0.0
static var _dots: ImageTexture
static var _scan: ImageTexture


func _init() -> void:
	texture_repeat = CanvasItem.TEXTURE_REPEAT_ENABLED
	visible = false


## Begins the announcement of `info` for a countdown `total_ms` long in steps of `step_ms`; with `motion` false (reduced
## motion, or effects off) nothing slides, shakes or streaks, and it only fades in and out.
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
	_t = _total - left_ms
	_digit = digit
	var done := _t >= _total - OUT_TO
	visible = not done
	if not done:
		queue_redraw()


func stop() -> void:
	_on = false
	visible = false


## Whether it is showing, or would be but for the menu over it.
func running() -> bool:
	return _on and _t < _total - OUT_TO


static func _clamp01(v: float) -> float:
	return clampf(v, 0.0, 1.0)


static func _out_cubic(p: float) -> float:
	return 1.0 - pow(1.0 - p, 3.0)


static func _out_back(p: float) -> float:
	var c := 1.70158
	return 1.0 + (c + 1.0) * pow(p - 1.0, 3.0) + c * pow(p - 1.0, 2.0)


static func _in_cubic(p: float) -> float:
	return p * p * p


## A repeating tile of the light theme's halftone dot, 9 pixels apart, and of the dark theme's scanline, every 3.
static func _tiles() -> void:
	if _dots:
		return
	var im := Image.create_empty(9, 9, false, Image.FORMAT_RGBA8)
	im.fill_rect(Rect2i(3, 2, 2, 4), Color.WHITE)
	im.fill_rect(Rect2i(2, 3, 4, 2), Color.WHITE)
	_dots = ImageTexture.create_from_image(im)
	var sc := Image.create_empty(4, 3, false, Image.FORMAT_RGBA8)
	sc.fill_rect(Rect2i(0, 0, 4, 1), Color.WHITE)
	_scan = ImageTexture.create_from_image(sc)


## The same number between 0 and 1 for the same `i` and `salt`, for streaks that stay put from frame to frame.
static func _hash(i: int, salt: int) -> float:
	var h := (i * 374761393 + salt * 668265263) & 0x7fffffff
	h = ((h ^ (h >> 13)) * 1274126177) & 0x7fffffff
	return float(h % 10007) / 10007.0


func _draw() -> void:
	if not _on:
		return
	_tiles()
	var vp := get_viewport_rect().size
	var light := Style.light
	var t := _t
	var out := _clamp01((t - (_total - OUT_FROM)) / (OUT_FROM - OUT_TO))
	var fade := _clamp01(t / DIM_IN) * (1.0 - out)
	draw_rect(Rect2(Vector2.ZERO, vp), Color(0, 0, 0, DIM * fade))
	# Without motion the whole picture fades in and out where it would slide.
	var whole := 1.0 if _motion else fade
	# Ease-out without overshoot: a plate that overshot would cross the seam into the other.
	var enter := _out_cubic(_clamp01(t / SLIDE_IN)) if _motion else 1.0
	var leave := _in_cubic(out) if _motion else 0.0
	var gone := (1.0 - enter) + leave
	var room := vp.y - clear_below
	var cy := room / 2.0
	var band := minf(vp.y * BAND, room - 16.0)
	var top := cy - band / 2.0
	var bottom := cy + band / 2.0
	# The unit everything inside is sized by: the band's height, unless the window is too narrow for it.
	var u := minf(band, vp.x * 0.34)
	var lean := tan(deg_to_rad(SEAM_LEAN))
	var cx := vp.x / 2.0
	var gap := maxf(2.0, roundf(u * 0.012))
	var seam := func(y: float) -> float: return cx + (cy - y) * lean
	var reach := vp.x / 2.0 + band * lean + 60.0
	var shift := gone * reach
	var line_w := maxf(2.0, roundf(u * 0.012)) if light else 0.0
	var px := 24.0
	var left_pts := PackedVector2Array([Vector2(-px, top), Vector2(seam.call(top) - gap, top),
		Vector2(seam.call(bottom) - gap, bottom), Vector2(-px, bottom)])
	var right_pts := PackedVector2Array([Vector2(seam.call(top) + gap, top), Vector2(vp.x + px, top),
		Vector2(vp.x + px, bottom), Vector2(seam.call(bottom) + gap, bottom)])
	var you_at := Vector2(-shift, 0)
	var them_at := Vector2(shift, 0)
	var accent := Style.YELLOW
	var red := Style.BAD
	if light:
		var drop := Vector2(1, 1) * maxf(3.0, roundf(u * 0.022))
		for side: Array in [[left_pts, you_at], [right_pts, them_at]]:
			_poly(side[0], side[1] + drop, Color(0, 0, 0, whole))
		_plate(left_pts, you_at, Color(Style.panel(), whole), Color(0, 0, 0, 0.16 * whole), _dots, Vector2(9, 9))
		_plate(right_pts, them_at, Color(Style.INK, whole), Color(1, 1, 1, 0.07 * whole), _dots, Vector2(9, 9))
		for side: Array in [[left_pts, you_at], [right_pts, them_at]]:
			var ring: PackedVector2Array = (side[0] as PackedVector2Array).duplicate()
			ring.append(ring[0])
			draw_set_transform(side[1])
			draw_polyline(ring, Color(0, 0, 0, whole), line_w, true)
		draw_set_transform(Vector2.ZERO)
	else:
		_plate(left_pts, you_at, Color(Style.BG, 0.96 * whole), Color(1, 1, 1, 0.035 * whole), _scan, Vector2(4, 3))
		_plate(right_pts, them_at, Color(Style.BG, 0.96 * whole), Color(1, 1, 1, 0.035 * whole), _scan, Vector2(4, 3))
		_wash(left_pts, you_at, accent, whole, top, bottom, vp.x)
		_wash(right_pts, them_at, red, whole, top, bottom, vp.x)
		# The seam glows in the accent while the plates meet on it.
		var meet := _clamp01(1.0 - gone * 3.0) * whole
		if meet > 0.0:
			var a := Vector2(seam.call(top - u * 0.08), top - u * 0.08)
			var b := Vector2(seam.call(bottom + u * 0.08), bottom + u * 0.08)
			for g: Array in [[14.0, 0.05], [7.0, 0.12], [2.0, 1.0]]:
				draw_line(a, b, Color(accent, g[1] * meet), maxf(g[0], g[0] * u / 340.0), true)
		if _motion:
			_streaks(t, out, top, band, u, vp.x, seam, you_at, them_at)
	_words(t, u, top, bottom, cy, seam, gap, you_at, them_at, whole, light, vp.x)
	# VS sits a little up the seam and the count under it further down, each centred on the seam where it crosses.
	var r := u * 0.15
	var vs_y := cy - r * 0.5
	var count_y := cy + r * 1.75
	_stamp(t, out, u, Vector2(seam.call(vs_y), vs_y), Vector2(seam.call(count_y), count_y), whole, light)


func _poly(pts: PackedVector2Array, at: Vector2, color: Color) -> void:
	draw_set_transform(at)
	draw_colored_polygon(pts, color)
	draw_set_transform(Vector2.ZERO)


## A plate: `fill`, then `tile` over it in `grain`, the tile staying with the plate as it slides.
func _plate(pts: PackedVector2Array, at: Vector2, fill: Color, grain: Color, tile: Texture2D, step: Vector2) -> void:
	_poly(pts, at, fill)
	var uvs := PackedVector2Array()
	for p in pts:
		uvs.append(p / step)
	draw_set_transform(at)
	draw_colored_polygon(pts, grain, uvs, tile)
	draw_set_transform(Vector2.ZERO)


## The dark theme's plate tinted by `color`: a wash fading toward the seam, and an edge along its top and bottom.
func _wash(pts: PackedVector2Array, at: Vector2, color: Color, whole: float, top: float, bottom: float, width: float) -> void:
	var outer := pts[0].x < width / 2.0
	var cols := PackedColorArray()
	for p in pts:
		var near_edge := (p.x < width / 2.0) == outer and absf(p.x - width / 2.0) > width * 0.3
		cols.append(Color(color, (0.07 if near_edge else 0.015) * whole))
	draw_set_transform(at)
	draw_polygon(pts, cols)
	var edge := maxf(2.0, roundf((bottom - top) * 0.008))
	draw_line(pts[0], pts[1], Color(color, whole), edge)
	draw_line(pts[3], pts[2], Color(color, whole), edge)
	draw_set_transform(Vector2.ZERO)


## Fast thin lines across the plates while they slide, in the way they go.
func _streaks(t: float, out: float, top: float, band: float, u: float, width: float, seam: Callable, you_at: Vector2,
		them_at: Vector2) -> void:
	var strength := maxf(1.0 - _clamp01(t / (SLIDE_IN + 80.0)), sin(PI * out))
	if strength <= 0.01:
		return
	var thick := maxf(1.0, roundf(u * 0.005))
	for side in 2:
		var at: Vector2 = you_at if side == 0 else them_at
		var dir := 1.0 if side == 0 else -1.0
		for i in 7:
			var y := top + band * (0.08 + 0.84 * _hash(i, side * 7 + 1))
			var length := u * (0.4 + 0.9 * _hash(i, side * 7 + 2))
			var lo: float = 0.0 if side == 0 else seam.call(y)
			var hi: float = seam.call(y) if side == 0 else width
			var span := hi - lo + length
			var x: float = lo - length + fposmod(_hash(i, side * 7 + 3) * span + dir * t * 2.4, span)
			var a := clampf(x, lo, hi)
			var b := clampf(x + length, lo, hi)
			if b - a < 2.0:
				continue
			var color := Style.TEXT if i % 3 else (Style.YELLOW if side == 0 else Style.BAD)
			draw_rect(Rect2(a + at.x, y, b - a, thick), Color(color, 0.35 * strength))


## The names and the bot's tunings, each line coming in a little after the one before.
func _words(t: float, u: float, top: float, bottom: float, cy: float, seam: Callable, gap: float, you_at: Vector2,
		them_at: Vector2, whole: float, light: bool, width: float) -> void:
	var pad := u * 0.24
	var margin := maxf(12.0, u * 0.1)
	var you := str(_info.get("you", "")).strip_edges().to_upper()
	var mine := [["label", "PLAYER"], ["name", you if you != "" else "YOU"]]
	var theirs := [["label", str(_info.get("label", "OPPONENT"))], ["name", str(_info.get("name", "")).to_upper()]]
	for l in _info.get("lines", []):
		theirs.append(["tune", str(l)])
	var nudge := 26.0 * u / 340.0
	for side in 2:
		var lines: Array = mine if side == 0 else theirs
		var sizes := []
		var height := 0.0
		for l: Array in lines:
			var size := u * (0.075 if l[0] == "label" else (0.24 if l[0] == "name" else 0.065))
			var lead := 1.3 if l[0] == "label" else (1.05 if l[0] == "name" else 1.45)
			sizes.append([size, size * lead])
			height += size * lead
		var y := cy - height / 2.0
		for i in lines.size():
			var kind: String = lines[i][0]
			var s: String = lines[i][1]
			var size: float = sizes[i][0]
			var mid: float = y + sizes[i][1] / 2.0
			y += sizes[i][1]
			var p := _clamp01((t - WORDS_FROM - i * WORD_STEP) / WORD_TIME)
			if p <= 0.0:
				continue
			var e := _out_cubic(p)
			var edge: float = seam.call(mid) - gap - pad if side == 0 else seam.call(mid) + gap + pad
			var room: float = edge - margin if side == 0 else width - margin - edge
			var family := Style.DISPLAY
			var weight := 700 if kind == "name" else 600
			var tracking := 0.02 if kind == "name" else 0.14
			var px := int(size)
			var tw := Style.text_width(s, px, family, weight, tracking)
			if tw > room and room > 0.0:
				px = maxi(6, int(px * room / tw))
				tw = Style.text_width(s, px, family, weight, tracking)
			var color := _word_color(kind, side, light)
			color.a *= e * whole
			var slide := (1.0 - e) * nudge * (-1.0 if side == 0 else 1.0) if _motion else 0.0
			var at: Vector2 = (you_at if side == 0 else them_at) + Vector2(slide, 0)
			var x: float = edge - tw if side == 0 else edge
			var base := mid + Style.baseline(px, family, weight)
			if kind == "label" and light:
				# In print the small label is set on a chip: ink on the paper plate, the accent on the ink one.
				var ch := px * 1.5
				var cp := px * 0.5
				var chip := Rect2(x - cp + at.x, mid - ch / 2.0, tw + 2.0 * cp, ch)
				draw_rect(chip, Color(Color.BLACK if side == 0 else Style.YELLOW, e * whole))
			Style.text(self, Vector2(x, base) + at, s, px, color, family, weight, tracking)


func _word_color(kind: String, side: int, light: bool) -> Color:
	if light:
		if kind == "label":
			return Style.panel() if side == 0 else Style.INK
		var ink := Color.BLACK if side == 0 else Style.panel()
		return Color(ink, 0.75) if kind == "tune" else ink
	if kind == "label":
		return Style.YELLOW if side == 0 else Style.BAD
	return Color(Style.TEXT, 0.7) if kind == "tune" else Style.TEXT


## The VS at `at` on the seam, landing from large with a shake, and the countdown's number at `count_at` under it.
func _stamp(t: float, out: float, u: float, at: Vector2, count_at: Vector2, whole: float, light: bool) -> void:
	var p := _clamp01((t - STAMP_FROM) / (STAMP_TO - STAMP_FROM))
	if p <= 0.0:
		return
	var r := u * 0.15
	var scale := lerpf(STAMP_START, 1.0, _out_back(p)) if _motion else 1.0
	var alpha := _clamp01(p * 3.0) * whole
	if _motion:
		scale *= 1.0 + 0.6 * _in_cubic(out)
	alpha *= 1.0 - out
	if alpha <= 0.0:
		return
	var shake := Vector2.ZERO
	var since := t - STAMP_TO
	if _motion and since > 0.0 and since < SHAKE:
		var k := 1.0 - since / SHAKE
		shake = Vector2(sin(since * 0.9), cos(since * 1.3)) * r * 0.07 * k
	var size := int(r * 1.15)
	var family := Style.DISPLAY
	var tw := Style.text_width("VS", size, family, 700, 0.04)
	# The light theme's face is wide: there the word is set smaller to stay inside the stamp.
	if tw > r * 1.4:
		size = maxi(6, int(size * r * 1.4 / tw))
		tw = Style.text_width("VS", size, family, 700, 0.04)
	var base := Style.baseline(size, family, 700)
	if light:
		draw_set_transform(at + shake, deg_to_rad(-8.0), Vector2(scale, scale))
		var drop := Vector2(1, 1) * maxf(3.0, roundf(u * 0.018))
		draw_circle(drop, r, Color(0, 0, 0, alpha))
		draw_circle(Vector2.ZERO, r, Color(Style.YELLOW, alpha))
		draw_arc(Vector2.ZERO, r, 0.0, TAU, 48, Color(0, 0, 0, alpha), maxf(2.0, roundf(u * 0.012)), true)
		Style.text(self, Vector2(-tw / 2.0, base), "VS", size, Color(0, 0, 0, alpha), family, 700, 0.04)
	else:
		draw_set_transform(at + shake, 0.0, Vector2(scale, scale))
		draw_circle(Vector2.ZERO, r, Color(Style.BG, 0.92 * alpha))
		for g: Array in [[r * 0.16, 0.08], [r * 0.08, 0.16]]:
			draw_arc(Vector2.ZERO, r, 0.0, TAU, 48, Color(Style.YELLOW, g[1] * alpha), g[0], true)
		draw_arc(Vector2.ZERO, r, 0.0, TAU, 48, Color(Style.YELLOW, alpha), maxf(2.0, u * 0.008), true)
		# The glow: the word again around itself, faint.
		var spread := r * 0.06
		for i in 8:
			var o := Vector2.from_angle(TAU * i / 8.0) * spread
			Style.text(self, Vector2(-tw / 2.0, base) + o, "VS", size, Color(Style.YELLOW, 0.12 * alpha), family, 700, 0.04)
		Style.text(self, Vector2(-tw / 2.0, base), "VS", size, Color(Style.YELLOW, alpha), family, 700, 0.04)
	draw_set_transform(Vector2.ZERO)
	if _digit <= 0:
		return
	# The number pops a little each time it changes.
	var into := _step - fposmod(_left, _step) if fposmod(_left, _step) > 0.0 else 0.0
	var pop := 1.0 + 0.35 * (1.0 - _clamp01(into / 160.0)) if _motion else 1.0
	count(self, count_at, u * 0.3 * pop, str(_digit), alpha)


## Draws the number counting down, its ink in the middle of `at`: in the dark theme in a slanted box `h` tall, dark and
## edged in the accent with the VS's faint glow; in the light one on a stamp as the VS is, smaller and set straight.
## main.gd draws the same in the middle of a board.
static func count(ci: CanvasItem, at: Vector2, h: float, digit: String, alpha := 1.0) -> void:
	if Style.light:
		var r := h * 0.54
		ci.draw_circle(at, r + 2.0, Color(0, 0, 0, alpha), true, -1.0, true)
		ci.draw_circle(at, r - 2.0, Color(Style.YELLOW, alpha), true, -1.0, true)
		ci.draw_arc(at, r * 0.84, 0.0, TAU, 64, Color(0, 0, 0, alpha), 1.5, true)
		Style.text_inked(ci, at, digit, int(h * 0.69), Color(0, 0, 0, alpha), Style.DISPLAY, 700)
		return
	var lean := Vector2(tan(deg_to_rad(SEAM_LEAN)) * h / 2.0, 0)
	var half := Vector2(h, h) / 2.0
	var box := PackedVector2Array([at - half + lean, at + Vector2(half.x, -half.y) + lean, at + half - lean,
		at + Vector2(-half.x, half.y) - lean])
	ci.draw_colored_polygon(box, Color(Style.BG, 0.95 * alpha))
	# Closed past its first corner, so that corner is as sharp as the others.
	box.append_array([box[0], box[1]])
	for g: Array in [[h * 0.16, 0.08], [h * 0.08, 0.16]]:
		ci.draw_polyline(box, Color(Style.YELLOW, g[1] * alpha), g[0], true)
	ci.draw_polyline(box, Color(Style.YELLOW, alpha), 2.0, true)
	Style.text_inked(ci, at, digit, int(h), Color(Style.TEXT, alpha), Style.DISPLAY, 700)
