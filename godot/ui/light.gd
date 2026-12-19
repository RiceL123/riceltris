extends RefCounted
## The menu in the light theme (console.gd draws with these when Style.light is on): a board printed on greyboard. Paper
## panels with cut shapes, notches where a round chip nests and a tab cut into the board's frame where its name sits,
## joined by inverted curves; black for structure and the board, and the accent for what you are about to do. Only the
## paint is different: where everything stands and how big it is stays the dark theme's.

const GROUND := Color("c9c7c0")
const PAPER := Color("f4f3ee")
const MIST := Color("e4e3dd")
const INK := Color.BLACK
const GRAPH := Color("4a4944")
const ASH := Color("a3a19a")
const RULE := Color(0, 0, 0, 0.18)
const OFF := Color("6d6c66")
const ACCENT := Style.YELLOW
const ACCENT_HI := Color("ffed66")
## The three channels, split apart on edges that catch light.
const SPLIT := [[Vector2(-1, 0), Color(1, 0, 0.19, 0.5)], [Vector2(1, 0), Color(0, 0.27, 1, 0.5)], [Vector2(0, 1), Color(0, 0.88, 0.37, 0.55)]]
const GROUND_TILE := 512.0
const PAPER_TILE := 360.0
const DOTS := 12

static var _ground: Texture2D
static var _paper: Texture2D
static var _dots: Texture2D
static var _word_font: FontVariation


static func _textures() -> void:
	if _ground == null:
		_ground = load("res://textures/ground.webp")
		_paper = load("res://textures/paper.webp")
		# The well's grid of faint dots, one to a tile.
		var im := Image.create(DOTS, DOTS, false, Image.FORMAT_RGBA8)
		im.fill(Color(1, 1, 1, 0))
		for p in [Vector2i(5, 5), Vector2i(6, 5), Vector2i(5, 6), Vector2i(6, 6)]:
			im.set_pixelv(p, Color(1, 1, 1, 0.07))
		_dots = ImageTexture.create_from_image(im)


# ---------- shapes ----------


## The points of an arc around `c` from angle `a0` to `a1`, both included.
static func arc(c: Vector2, r: float, a0: float, a1: float) -> PackedVector2Array:
	var out := PackedVector2Array()
	var steps := maxi(2, ceili(absf(a1 - a0) * maxf(r, 1.0) / 6.0))
	for k in steps + 1:
		var a := lerpf(a0, a1, float(k) / steps)
		out.append(c + Vector2(cos(a), sin(a)) * r)
	return out


## A rectangle with round corners, each its own radius: top left, top right, bottom right, bottom left.
static func rounded(r: Rect2, tl: float, tr := -1.0, br := -1.0, bl := -1.0) -> PackedVector2Array:
	tr = tl if tr < 0 else tr
	br = tl if br < 0 else br
	bl = tl if bl < 0 else bl
	var p := r.position
	var e := r.end
	var lim := minf(r.size.x, r.size.y) / 2.0
	tl = minf(tl, lim)
	tr = minf(tr, lim)
	br = minf(br, lim)
	bl = minf(bl, lim)
	var out := PackedVector2Array()
	out.append_array(arc(Vector2(p.x + tl, p.y + tl), tl, PI, PI * 1.5))
	out.append_array(arc(Vector2(e.x - tr, p.y + tr), tr, -PI / 2.0, 0.0))
	out.append_array(arc(Vector2(e.x - br, e.y - br), br, 0.0, PI / 2.0))
	out.append_array(arc(Vector2(p.x + bl, e.y - bl), bl, PI / 2.0, PI))
	return out


static func pill_shape(r: Rect2) -> PackedVector2Array:
	return rounded(r, r.size.y / 2.0)


## A panel with round corners and a round notch at its top right corner for a chip to nest in: the notch's centre is
## `c` in from both edges, its radius `n`, and it meets the edges along curves of radius `f`. With `bottom` the notch is
## at the bottom right instead.
static func notched(r: Rect2, radius: float, c: float, n: float, f: float, bottom := false) -> PackedVector2Array:
	var w := r.size.x
	var h := r.size.y
	# The corner below the notch is no rounder than the room left under it.
	var low := clampf(h - c - n - f, 0.0, radius)
	var out := PackedVector2Array()
	out.append_array(arc(Vector2(radius, radius), radius, PI, PI * 1.5))
	out.append_array(arc(Vector2(w - c - n - f, f), f, -PI / 2.0, 0.0))
	out.append_array(arc(Vector2(w - c, c), n, PI, PI / 2.0))
	out.append_array(arc(Vector2(w - f, c + n + f), f, -PI / 2.0, 0.0))
	out.append_array(arc(Vector2(w - low, h - low), low, 0.0, PI / 2.0))
	out.append_array(arc(Vector2(radius, h - radius), radius, PI / 2.0, PI))
	for k in out.size():
		var q := out[k]
		out[k] = r.position + (Vector2(q.x, h - q.y) if bottom else q)
	return out


## A panel with round corners on the right whose left side curves in around a disc: the disc's centre `c`, its radius
## `n`, joined to the top and bottom edges by curves of radius `f`.
static func scooped(r: Rect2, radius: float, c: Vector2, n: float, f: float) -> PackedVector2Array:
	var h := r.size.y
	var w := r.size.x
	var fx := c.x + sqrt(maxf(0.0, (n + f) * (n + f) - (c.y - f) * (c.y - f)))
	var top := Vector2(fx, f)
	var low := Vector2(fx, h - f)
	var out := PackedVector2Array()
	out.append_array(arc(Vector2(w - radius, radius), radius, -PI / 2.0, 0.0))
	out.append_array(arc(Vector2(w - radius, h - radius), radius, 0.0, PI / 2.0))
	out.append_array(arc(low, f, PI / 2.0, wrapf((c - low).angle(), PI / 2.0, PI / 2.0 + TAU)))
	out.append_array(arc(c, n, (low - c).angle(), (top - c).angle()))
	out.append_array(arc(top, f, wrapf((c - top).angle(), 0.0, TAU), PI * 1.5))
	for k in out.size():
		out[k] += r.position
	return out


static func fill(ci: CanvasItem, pts: PackedVector2Array, col: Color) -> void:
	if pts.size() > 2 and not Geometry2D.triangulate_polygon(pts).is_empty():
		ci.draw_colored_polygon(pts, col)


## Paper: the shape filled with the panels' colour and its tooth. `col` tints it, white for a panel pointed at.
static func paper(ci: CanvasItem, pts: PackedVector2Array, col := Color.WHITE) -> void:
	if pts.size() < 3 or Geometry2D.triangulate_polygon(pts).is_empty():
		return
	_textures()
	ci.texture_repeat = CanvasItem.TEXTURE_REPEAT_ENABLED
	var uvs := PackedVector2Array()
	for p in pts:
		uvs.append(p / PAPER_TILE)
	ci.draw_colored_polygon(pts, col, uvs, _paper)


## The greyboard ground over `r`.
static func ground(ci: CanvasItem, r: Rect2) -> void:
	_textures()
	ci.texture_repeat = CanvasItem.TEXTURE_REPEAT_ENABLED
	ci.draw_texture_rect_region(_ground, r, Rect2(r.position, r.size * (512.0 / GROUND_TILE)))


## The black well a board sits in, with its faint grid of dots. With `tab` (the far corner of a name tab cut into its top
## left corner, from that corner), the well is shaped around the tab: the tab's foot rounds into it by 16 and its
## corners beside the tab round away by 18.
static func well(ci: CanvasItem, r: Rect2, radius := 12.0, tab := Vector2.ZERO) -> void:
	_textures()
	var pts := rounded(r, radius) if tab == Vector2.ZERO else Style.tabbed_points(r, tab, 16.0, 18.0, radius)
	fill(ci, pts, INK)
	ci.draw_polyline(pts + PackedVector2Array([pts[0]]), INK, 1.0, true)
	# The dots, in the same shape, a dot to a tile from just inside the well's corner.
	ci.texture_repeat = CanvasItem.TEXTURE_REPEAT_ENABLED
	var inner := r.grow(-radius / 2.0)
	var dots := PackedVector2Array()
	var uvs := PackedVector2Array()
	for p in pts:
		var q := p.clamp(inner.position, inner.end)
		dots.append(q)
		uvs.append((q - inner.position) / float(DOTS))
	if not Geometry2D.triangulate_polygon(dots).is_empty():
		ci.draw_colored_polygon(dots, Color.WHITE, uvs, _dots)


static func outline(ci: CanvasItem, pts: PackedVector2Array, col: Color, width := 1.5) -> void:
	if pts.size() > 1:
		ci.draw_polyline(pts + PackedVector2Array([pts[0]]), col, width, true)


static func disc(ci: CanvasItem, c: Vector2, r: float, col: Color) -> void:
	ci.draw_circle(c, r, col, true, -1.0, true)


static func ring(ci: CanvasItem, c: Vector2, r: float, col: Color, width := 1.5) -> void:
	ci.draw_arc(c, r - width / 2.0, 0.0, TAU, maxi(24, int(r * 1.5)), col, width, true)


## The arrow pointing up and to the right that marks what opens something, `size` across, centred on `c`.
static func arrow(ci: CanvasItem, c: Vector2, size: float, col: Color, width := 2.2) -> void:
	var s := size / 24.0
	var o := c - Vector2(12, 12) * s
	var w := maxf(1.2, width * s)
	ci.draw_line(o + Vector2(7, 17) * s, o + Vector2(17, 7) * s, col, w, true)
	ci.draw_polyline(PackedVector2Array([o + Vector2(9, 7) * s, o + Vector2(17, 7) * s, o + Vector2(17, 15) * s]), col, w, true)


## Text with its three channels split apart on its edges, as on the names that catch the light.
static func split_text(ci: CanvasItem, pos: Vector2, s: String, size: int, col: Color, family := Style.DISPLAY, weight := 700,
		align := HORIZONTAL_ALIGNMENT_LEFT, width := -1.0) -> void:
	var f := Style.font(family, weight)
	for ch: Array in SPLIT:
		ci.draw_string(f, pos + ch[0], s, align, width, size, ch[1])
	ci.draw_string(f, pos, s, align, width, size, col)


static func text(ci: CanvasItem, pos: Vector2, s: String, size: int, col: Color, family := Style.SANS, weight := 500,
		align := HORIZONTAL_ALIGNMENT_LEFT, width := -1.0) -> void:
	ci.draw_string(Style.font(family, weight), pos, s, align, width, size, col)


static func width(s: String, size: int, family := Style.SANS, weight := 500) -> float:
	return Style.text_width(s, size, family, weight)


## Where to put the baseline of a line of text to centre it on `cy`.
static func mid(cy: float, size: int, family := Style.SANS, weight := 500) -> float:
	return cy + Style.baseline(size, family, weight)


## A pill outlined in `edge`, or filled with `bg`, its text centred.
static func chip(ci: CanvasItem, r: Rect2, s: String, size: int, ink: Color, bg := Color(0, 0, 0, 0), edge := Color(0, 0, 0, 0),
		family := Style.SANS, weight := 600) -> void:
	var shape := pill_shape(r)
	if bg.a > 0:
		fill(ci, shape, bg)
	if edge.a > 0:
		outline(ci, shape, edge)
	text(ci, Vector2(r.position.x, mid(r.get_center().y, size, family, weight)), s, size, ink, family, weight, HORIZONTAL_ALIGNMENT_CENTER, r.size.x)


static func chip_width(s: String, size: int, pad: float, family := Style.SANS, weight := 600) -> float:
	return width(s, size, family, weight) + pad * 2.0


## A word in sentence case: the first letter big, the rest small.
static func sentence(s: String) -> String:
	return s.left(1).to_upper() + s.substr(1).to_lower() if s != "" else s


# ---------- the menu's parts ----------


## The ground of the whole menu.
static func back(ci: CanvasItem, size: Vector2) -> void:
	ground(ci, Rect2(Vector2.ZERO, size))
	Style.halftone(ci, size)


## The name of the mode or page, set huge and outlined along the bottom of the menu as a graphic.
static func field_word(ci: CanvasItem, stage: Vector2, word: String) -> void:
	if _word_font == null:
		_word_font = FontVariation.new()
		_word_font.base_font = load(Style.LIGHT_DISPLAY)
		var server := TextServerManager.get_primary_interface()
		_word_font.variation_opentype = {server.name_to_tag("wght"): 900, server.name_to_tag("wdth"): 150}
		_word_font.spacing_glyph = -8
	var s := word.to_upper()
	var size := 260
	var w := _word_font.get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	var pos := Vector2((stage.x - w) / 2.0, stage.y + 18)
	for ch in [[Vector2(-2, 0), Color(1, 0, 0.19, 0.35)], [Vector2(2, 0), Color(0, 0.27, 1, 0.35)], [Vector2(0, 2), Color(0, 0.78, 0.35, 0.4)]]:
		ci.draw_string_outline(_word_font, pos + ch[0], s, HORIZONTAL_ALIGNMENT_LEFT, -1, size, 2, ch[1])
	ci.draw_string_outline(_word_font, pos, s, HORIZONTAL_ALIGNMENT_LEFT, -1, size, 2, Color(0, 0, 0, 0.42))


## One of the round buttons at the top left: black, white when pointed at.
static func quick(ci: Control, b: Button, icon: String, hot: bool) -> void:
	var c := b.size / 2.0
	var r := minf(b.size.x, b.size.y) * 0.46
	disc(ci, c, r, Color.WHITE if hot else INK)
	var k := r * 0.92
	Icons.line(ci, icon, Rect2(c - Vector2(k, k) / 2.0, Vector2(k, k)), INK if hot else Color.WHITE, 2.2)


## The logo, a T in white on a black disc, the name, and the version in an outlined pill.
static func brand(ci: Control, fitted: bool, version: String, show_version: bool, hot: bool) -> void:
	var h := ci.size.y
	var d := 52.0 if fitted else 40.0
	var c := Vector2(d / 2.0, h / 2.0)
	disc(ci, c, d / 2.0, INK)
	var cell := 8.0 if fitted else 6.0
	var gap := 2.0
	var o := c - Vector2(cell * 1.5 + gap, cell + gap / 2.0)
	for p in [[1, 0], [0, 1], [1, 1], [2, 1]]:
		fill(ci, rounded(Rect2(o + Vector2(p[0], p[1]) * (cell + gap), Vector2(cell, cell)), 1.5), ACCENT if hot else Color.WHITE)
	var fs := 26 if fitted else 20
	var x := d + 10.0
	text(ci, Vector2(x, mid(h / 2.0, fs, Style.DISPLAY, 700)), "RICELTRIS", fs, INK, Style.DISPLAY, 700)
	if not show_version:
		return
	x += width("RICELTRIS", fs, Style.DISPLAY, 700) + 10.0
	var v := "v" + version
	var vw := chip_width(v, 11, 8)
	chip(ci, Rect2(x, h / 2.0 - 11, vw, 22), v, 11, INK, Color(0, 0, 0, 0), INK)


## A readout at the top: paper, its name and its value on a chip.
static func readout(ci: Control, r: Rect2, label: String, value: String) -> void:
	paper(ci, pill_shape(r))
	var cy := r.get_center().y
	text(ci, Vector2(r.position.x + 16, mid(cy, 13)), sentence(label), 13, GRAPH)
	if value == "":
		return
	var vw := maxf(30.0, width(value, 18, Style.DISPLAY, 700) + 18.0)
	var chip_r := Rect2(r.end.x - 4 - vw, r.position.y + 4, vw, r.size.y - 8)
	fill(ci, pill_shape(chip_r), MIST)
	text(ci, Vector2(chip_r.position.x, mid(cy, 18, Style.DISPLAY, 700)), value, 18, INK, Style.DISPLAY, 700, HORIZONTAL_ALIGNMENT_CENTER, vw)


## Back to the menu, on a page: a black pill with a round accent chip, its arrow pointing back.
static func back_pill(ci: Control, b: Button, hot: bool, word := "MENU") -> void:
	var r := Rect2(Vector2.ZERO, b.size)
	fill(ci, pill_shape(r), Color("2b2b29") if hot else INK)
	var cy := r.size.y / 2.0
	var d := r.size.y - 10.0
	disc(ci, Vector2(5 + d / 2.0, cy), d / 2.0, ACCENT)
	var a := Vector2(5 + d / 2.0, cy)
	var s := d * 0.22
	ci.draw_line(a + Vector2(s, 0), a - Vector2(s, 0), INK, 2.0, true)
	ci.draw_polyline(PackedVector2Array([a + Vector2(-s * 0.2, -s * 0.8), a - Vector2(s, 0), a + Vector2(-s * 0.2, s * 0.8)]), INK, 2.0, true)
	text(ci, Vector2(d + 14, mid(cy, 17, Style.DISPLAY, 700)), word, 17, Color.WHITE, Style.DISPLAY, 700)
	var kw := chip_width("Esc", 11, 8)
	chip(ci, Rect2(r.size.x - 6 - kw, cy - 12, kw, 24), "Esc", 11, Color.WHITE, Color(0, 0, 0, 0), Color(1, 1, 1, 0.5))


## Beside the button back, on paper: which item of how many is selected, when there are many. The page's name is on
## the board's tab.
static func title(ci: Control, r: Rect2, _name: String, count: String) -> void:
	if count == "":
		return
	paper(ci, pill_shape(r))
	var cy := r.get_center().y
	text(ci, Vector2(r.position.x + 16, mid(cy, 13)), "Item", 13, GRAPH)
	if count != "":
		var cw := width(count, 13, Style.SANS, 600) + 18.0
		var cr := Rect2(r.end.x - 4 - cw, r.position.y + 4, cw, r.size.y - 8)
		fill(ci, pill_shape(cr), MIST)
		text(ci, Vector2(cr.position.x, mid(cy, 13, Style.SANS, 600)), count, 13, INK, Style.SANS, 600, HORIZONTAL_ALIGNMENT_CENTER, cw)


## The LAN room or the game to resume: paper with a scoop at its corner where a round button nests.
static func notice(ci: Control, b: Button, live: bool, tag: String, head: String, sub: String, hot: bool) -> void:
	var w := b.size.x
	var h := b.size.y
	var d := minf(60.0, h * 0.64)
	paper(ci, notched(Rect2(Vector2.ZERO, b.size), 18, d / 2.0, d / 2.0 + 10.0, 12, true))
	var c := Vector2(w - d / 2.0, h - d / 2.0)
	disc(ci, c, d / 2.0, ACCENT if live or hot else INK)
	arrow(ci, c, d * 0.43, INK if live or hot else Color.WHITE)
	var t := sentence(tag) if tag != "LAN" else tag
	var tw := chip_width(t, 12, 10)
	chip(ci, Rect2(20, 12, tw, 22), t, 12, INK, ACCENT if live else Color(0, 0, 0, 0), ACCENT if live else INK)
	text(ci, Vector2(20, 60), Style.fit(head, 23, w - d - 40, Style.DISPLAY, 700), 23, INK, Style.DISPLAY, 700)
	text(ci, Vector2(20, 80), Style.fit(sub, 13, w - d - 40), 13, GRAPH)


## A mode on the menu: paper, its icon on a round chip and its key in a ring. The one selected is lit, its key on a black
## chip nested in a notch of its corner.
static func card(ci: Control, b: Button, icon_name: String, label: String, key: String, on: bool, hot: bool, compact: bool) -> void:
	var w := b.size.x
	var h := b.size.y
	var r := Rect2(Vector2.ZERO, b.size)
	var kd := 30.0 if compact else 40.0
	if on:
		fill(ci, notched(r, 16, kd / 2.0, kd / 2.0 + 6.0, 8), ACCENT)
		disc(ci, Vector2(w - kd / 2.0, kd / 2.0), kd / 2.0, INK)
		text(ci, Vector2(w - kd, mid(kd / 2.0, 15, Style.SANS, 700)), key, 15, ACCENT, Style.SANS, 700, HORIZONTAL_ALIGNMENT_CENTER, kd)
	elif hot:
		fill(ci, rounded(r, 16), Color.WHITE)
	else:
		paper(ci, rounded(r, 16))
	var cr := 16.0 if compact else 23.0
	var left := 14.0 if compact else 22.0
	var cc := Vector2(left + cr, h / 2.0)
	disc(ci, cc, cr, INK if on else MIST)
	var k := cr * 1.05
	Icons.line(ci, icon_name, Rect2(cc - Vector2(k, k) / 2.0, Vector2(k, k)), ACCENT if on else INK, 2.2)
	var fs := 18 if compact else 26
	var x := cc.x + cr + (10.0 if compact else 16.0)
	var y := mid(h / 2.0, fs, Style.DISPLAY, 700)
	if on:
		split_text(ci, Vector2(x, y), label, fs, INK)
	else:
		text(ci, Vector2(x, y), label, fs, INK, Style.DISPLAY, 700)
		var kr := 13.0 if compact else 17.0
		var kc := Vector2(w - (14.0 if compact else 22.0) - kr, h / 2.0)
		if kc.x - kr > x + width(label, fs, Style.DISPLAY, 700) + 6:
			ring(ci, kc, kr, INK)
			text(ci, Vector2(kc.x - kr, mid(kc.y, 14, Style.SANS, 700)), key, 14, INK, Style.SANS, 700, HORIZONTAL_ALIGNMENT_CENTER, kr * 2)


## The black strap from the selected mode to the board, `reach` long from `x`.
static func strap(ci: Control, x: float, cy: float, reach: float) -> void:
	ci.draw_rect(Rect2(x, cy - 18, reach, 36), INK)


## The board: a paper bezel around a black well, and a paper tab cut into the well's corner with `tab` on it, joined to
## the well by two inverted curves. Returns where the tab ends.
static func frame(ci: Control, w: float, h: float, tab: String, hot: bool) -> float:
	paper(ci, rounded(Rect2(-14, -14, w + 28, h + 28), 26))
	# The tab is the bezel's own paper: the well is cut away around it.
	var e := Vector2(-14, -14) + Vector2(width(tab, 22, Style.DISPLAY, 700) + 60.0, 68)
	well(ci, Rect2(0, 0, w, h), 12.0, e)
	return e.x


## Whatever is said along the bottom of the well about a click on it: on a dark pill, with a white round arrow.
static func prompt(ci: Control, pos: Vector2, s: String, hot: bool) -> Rect2:
	var t := sentence(s)
	var tw := width(t, 13, Style.SANS, 600)
	var r := Rect2(pos.x, pos.y - 14, tw + 46, 28)
	fill(ci, pill_shape(r), Color(0.13, 0.13, 0.12, 0.88))
	disc(ci, Vector2(r.position.x + 16, r.get_center().y), 11, ACCENT if hot else Color.WHITE)
	arrow(ci, Vector2(r.position.x + 16, r.get_center().y), 14, INK)
	return r


## A board's slot in the well, its name on a pill under it.
static func slot(ci: CanvasItem, r: Rect2) -> void:
	fill(ci, rounded(r, 4), Color(1, 1, 1, 0.03))
	outline(ci, rounded(r.grow(0.5), 4), Color(1, 1, 1, 0.14), 1.0)


static func board_tag(ci: CanvasItem, r: Rect2, label: String, theirs: bool) -> void:
	var tw := chip_width(label, 12, 12)
	var t := Rect2(r.position.x, r.end.y + 6, tw, 22)
	if theirs:
		chip(ci, t, label, 12, Color.WHITE, Color(0, 0, 0, 0), Color(1, 1, 1, 0.7))
	else:
		chip(ci, t, label, 12, INK, Color.WHITE)


static func versus(ci: CanvasItem, c: Vector2, fitted: bool) -> void:
	var r := 37.0 if fitted else 26.0
	paper(ci, arc(c, r, 0, TAU))
	var fs := 26 if fitted else 18
	split_text(ci, Vector2(c.x - r, mid(c.y, fs, Style.DISPLAY, 700)), "VS", fs, INK, Style.DISPLAY, 700, HORIZONTAL_ALIGNMENT_CENTER, r * 2)


## Start and the other big buttons under the board: an accent pill, or paper for `quiet`, with its key on a black pill.
static func go(ci: Control, b: Button, label: String, key: String, icon_name: String, quiet: bool, hot: bool, compact: bool) -> void:
	var r := Rect2(Vector2.ZERO, b.size)
	var shape := pill_shape(r)
	if quiet:
		paper(ci, shape)
		if hot:
			fill(ci, shape, Color.WHITE)
	else:
		fill(ci, shape, ACCENT_HI if hot else ACCENT)
	var h := r.size.y
	var icon := 22.0 if compact else 30.0
	var fs := 19 if compact else 26
	var x := 18.0 if compact else 30.0
	Icons.line(ci, icon_name, Rect2(Vector2(x, (h - icon) / 2.0), Vector2(icon, icon)), INK, 2.0)
	x += icon + (10.0 if compact else 14.0)
	var kt := sentence(key)
	var kw := 0.0 if compact else width(kt, 14, Style.SANS, 600) + 66.0
	var room := r.size.x - x - (kw + 24.0 if kw > 0 else 18.0)
	while fs > 14 and width(label, fs, Style.DISPLAY, 700) > room:
		fs -= 1
	text(ci, Vector2(x, mid(h / 2.0, fs, Style.DISPLAY, 700)), label, fs, INK, Style.DISPLAY, 700)
	if compact:
		return
	var kh := h - 24.0
	var kr := Rect2(r.size.x - 12 - kw, 12, kw, kh)
	fill(ci, pill_shape(kr), INK)
	text(ci, Vector2(kr.position.x + 20, mid(h / 2.0, 14, Style.SANS, 600)), kt, 14, Color.WHITE, Style.SANS, 600)
	arrow(ci, Vector2(kr.end.x - 24, h / 2.0), 20, ACCENT)


## One of the tiles to the right: paper with a notch at its corner for the arrow, black when its page is open.
static func tile(ci: Control, b: Button, icon_name: String, label: String, on: bool, hot: bool) -> void:
	var w := b.size.x
	var h := b.size.y
	var r := Rect2(Vector2.ZERO, b.size)
	var d := 34.0
	var shape := notched(r, 16, d / 2.0, d / 2.0 + 6.0, 8)
	if on:
		fill(ci, shape, INK)
	else:
		paper(ci, shape)
		if hot:
			fill(ci, shape, Color.WHITE)
	var c := Vector2(w - d / 2.0, d / 2.0)
	if on:
		disc(ci, c, d / 2.0, ACCENT)
	elif hot:
		disc(ci, c, d / 2.0, INK)
	else:
		ring(ci, c, d / 2.0, INK)
	arrow(ci, c, 16, Color.WHITE if hot and not on else INK)
	var ink := Color.WHITE if on else INK
	Icons.line(ci, icon_name, Rect2(Vector2(18, 16), Vector2(34, 34)), ink, 1.7)
	text(ci, Vector2(18, h - 18), label, 15, ink, Style.SANS, 600)


## The player's badge: a paper panel stepping around the black disc of the avatar.
static func badge(ci: Control, app: Node, size: Vector2) -> void:
	var h := size.y
	var ar := 40.0
	var c := Vector2(ar + 4, h / 2.0)
	paper(ci, scooped(Rect2(0, 7, size.x, h - 14), 18, c - Vector2(0, 7), ar + 8, 10))
	disc(ci, c, ar, INK)
	var cells := RiceltrisGame.piece_cells(6)
	var cell := 12.0
	for k in range(0, cells.size(), 2):
		app.draw_block(ci, Rect2(c + Vector2(-1.5 * cell + cells[k] * cell, -cell + 2 + cells[k + 1] * cell), Vector2(cell, cell)), 6)
	text(ci, Vector2(96, (h - 64) / 2.0 + 14), "Player", 12, GRAPH)


## What is said at the very bottom, on outlined pills.
static func foot(ci: Control) -> void:
	var x := 0.0
	for s: String in ["P2P · no server", "Rust core · Godot"]:
		var dot := s.begins_with("P2P")
		var tw := width(s, 12) + 20 + (13.0 if dot else 0.0)
		var r := Rect2(x, -3, tw, 24)
		outline(ci, pill_shape(r), Color(0, 0, 0, 0.75))
		var tx := x + 10
		if dot:
			disc(ci, Vector2(tx + 3.5, r.get_center().y), 3.5, INK)
			tx += 13
		text(ci, Vector2(tx, mid(r.get_center().y, 12)), s, 12, INK)
		x += tw + 8


## The selector: four black corners, rounded.
static func selector(ci: Control, r: Rect2) -> void:
	var l := 24.0
	var rad := 14.0
	var wd := 3.0
	var p := r.grow(-wd / 2.0)
	for k in 4:
		var right := k == 1 or k == 2
		var low := k >= 2
		var cx := p.end.x if right else p.position.x
		var cy := p.end.y if low else p.position.y
		var sx := -1.0 if right else 1.0
		var sy := -1.0 if low else 1.0
		var centre := Vector2(cx + sx * rad, cy + sy * rad)
		var a0 := (Vector2(-sx, 0)).angle()
		var a1 := (Vector2(0, -sy)).angle()
		if absf(a1 - a0) > PI:
			a1 += TAU if a1 < a0 else -TAU
		var pts := PackedVector2Array([Vector2(cx, cy + sy * l)])
		pts.append_array(arc(centre, rad, a0, a1))
		pts.append(Vector2(cx + sx * l, cy))
		ci.draw_polyline(pts, INK, wd, true)


# ---------- a page ----------


## An item of a page in place of the modes: paper, lit when selected, with a ring before its name that is filled then.
static func item_face(ci: Control, w: float, h: float, on: bool, hot: bool) -> void:
	var shape := rounded(Rect2(0, 0, w, h), minf(16.0, h * 0.25))
	if on:
		fill(ci, shape, ACCENT)
	elif hot:
		fill(ci, shape, Color.WHITE)
	else:
		paper(ci, shape)


## The face names and numbers of a page's items are set in: Anybody, narrower than the menu's names.
static func narrow() -> Font:
	if _narrow == null:
		_narrow = FontVariation.new()
		_narrow.base_font = load(Style.LIGHT_DISPLAY)
		var server := TextServerManager.get_primary_interface()
		_narrow.variation_opentype = {server.name_to_tag("wght"): 850, server.name_to_tag("wdth"): 80}
	return _narrow


static var _narrow: FontVariation


static func narrow_width(s: String, size: int) -> float:
	return narrow().get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x


static func narrow_fit(s: String, size: int, room: float) -> String:
	var out := s
	while out.length() > 1 and narrow_width(out, size) > room:
		out = out.left(out.length() - 2).strip_edges() + "…"
	return out


static func narrow_text(ci: CanvasItem, pos: Vector2, s: String, size: int, col: Color) -> void:
	ci.draw_string(narrow(), pos, s, HORIZONTAL_ALIGNMENT_LEFT, -1, size, col)


## One of the buttons on the bar under the board: a pill in the accent, on paper when `tone` is "quiet", grey when "off".
static func bar_button(b: Button, label: String, key: String, icon_name: String, arrow_dir: int, tone: String, hot: bool, fs: int) -> void:
	var r := Rect2(Vector2.ZERO, b.size)
	var shape := pill_shape(r) if r.size.x > r.size.y * 1.15 else arc(r.get_center(), minf(r.size.x, r.size.y) / 2.0, 0, TAU)
	var ink := INK
	match tone:
		"quiet":
			if hot:
				fill(b, shape, Color.WHITE)
			else:
				paper(b, shape)
		"off":
			fill(b, shape, MIST)
			ink = OFF
		"on":
			fill(b, shape, INK)
			ink = Color.WHITE
		_:
			fill(b, shape, ACCENT_HI if hot else ACCENT)
	var c := r.get_center()
	if arrow_dir != 0:
		var d := 8.0 * arrow_dir
		fill(b, PackedVector2Array([Vector2(c.x - d, c.y - 11), Vector2(c.x + d, c.y), Vector2(c.x - d, c.y + 11)]), ink)
		return
	var icon := 30.0 if fs >= 22 else 22.0
	var kt := sentence(key)
	var kw := chip_width(kt, 13, 14) + 22.0 if key != "" else 0.0
	var extra := (icon + 12.0 if icon_name != "" else 0.0) + (kw + 12.0 if kw > 0 else 0.0)
	var t := label.to_upper()
	while fs > 12 and width(t, fs, Style.DISPLAY, 700) > r.size.x - extra - 28.0:
		fs -= 1
	t = Style.fit(t, fs, maxf(10.0, r.size.x - extra - 28.0), Style.DISPLAY, 700)
	var tw := width(t, fs, Style.DISPLAY, 700)
	var x := c.x - (tw + extra) / 2.0
	if icon_name != "":
		Icons.line(b, icon_name, Rect2(x, c.y - icon / 2.0, icon, icon), ink, 2.0)
		x += icon + 12.0
	text(b, Vector2(x, mid(c.y, fs, Style.DISPLAY, 700)), t, fs, ink, Style.DISPLAY, 700)
	if kw > 0:
		var kr := Rect2(x + tw + 12.0, c.y - 18.0, kw, 36.0)
		fill(b, pill_shape(kr), INK)
		text(b, Vector2(kr.position.x + 14, mid(c.y, 13, Style.SANS, 600)), kt, 13, Color.WHITE, Style.SANS, 600)
		arrow(b, Vector2(kr.end.x - 18, c.y), 16, ACCENT)


## A number on the bar: black round steps either side, a slider and the value on paper pills.
static func stepper(ci: Control, cell: float, slider: Rect2, field: Rect2, t: float, pad: float, hover: int, lit: bool, typing: bool) -> void:
	var h := ci.size.y
	for i in 2:
		var c := Vector2(cell / 2.0 if i == 0 else ci.size.x - cell / 2.0, h / 2.0)
		var on := hover == (-1 if i == 0 else 1)
		disc(ci, c, minf(cell, h) / 2.0, ACCENT if on else INK)
		var s := minf(cell, h) * 0.16
		var ink := INK if on else Color.WHITE
		ci.draw_line(c - Vector2(s, 0), c + Vector2(s, 0), ink, 3.0, true)
		if i == 1:
			ci.draw_line(c - Vector2(0, s), c + Vector2(0, s), ink, 3.0, true)
	if slider.size.x <= 0:
		return
	var sr := Rect2(slider.position.x, 0, slider.size.x, h)
	if lit:
		fill(ci, pill_shape(sr), Color.WHITE)
	else:
		paper(ci, pill_shape(sr))
	var x0 := sr.position.x + maxf(pad, 28.0)
	var w := sr.size.x - maxf(pad, 28.0) * 2.0
	ci.draw_rect(Rect2(x0, h / 2.0 - 2, w, 4), INK)
	var k := Vector2(x0 + w * t, h / 2.0)
	disc(ci, k, 16, INK)
	disc(ci, k, 14, ACCENT)
	var fr := Rect2(field.position.x, 0, field.size.x, h)
	if typing:
		fill(ci, pill_shape(fr), Color.WHITE)
		outline(ci, pill_shape(fr.grow(-1)), INK, 2.0)
	else:
		paper(ci, pill_shape(fr))


## A text field on the bar, or what it says when there is nothing to do: a paper pill.
static func bar_pill(ci: Control, r: Rect2, lit: bool) -> void:
	if lit:
		fill(ci, pill_shape(r), Color.WHITE)
		outline(ci, pill_shape(r.grow(-1)), INK, 2.0)
	else:
		paper(ci, pill_shape(r))
