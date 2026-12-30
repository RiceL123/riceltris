class_name Style

## Whether the light theme is drawn, rather than the dark one. main.gd sets it (set_light) from the "theme" setting
## ("system", "light" or "dark"; "system" follows the OS) and emits `theme_changed`, after which everything drawn in the
## theme redraws.
static var light := false

const PAPER_3 := Color("f7f6f2")
const HAIR := Color("c3c2bb")
const INK := Color("121316")
const INK_3 := Color("2a2d33")
const INK_LINE := Color("3a3d45")
const MUTE := Color("6a6c71")
const MUTE_ON_INK := Color("8d9098")
const ON_INK := Color("f2f1ec")
const YELLOW := Color("ffe100")
const GREEN := Color("2f9e57")

const BG := Color("0d0e10")
const PANEL := Color("17181b")
const LINE := Color("33363d")
const TICK := Color("8a8d95")
const TEXT := Color("ecebe6")
const DIM := Color("80838b")
const FAINT := Color("2c2f35")
const FIELD := Color("08090a")
const GOOD := Color("4fd27a")
const BAD := Color("f0503c")
const ORANGE := Color("ff9f3a")
const PURPLE := Color("c06ae6")

## The menu's big buttons: how far their outer ends are cut in, and the darker lip along the bottom.
const CUT := 26.0
const LIP := 5.0
const YELLOW_HI := Color("fff066")
const YELLOW_LIP := Color("b89f00")

const DISPLAY := 0
const SANS := 1
const MONO := 2
const LIGHT_DISPLAY := "res://fonts/Anybody.woff2"
const LIGHT_SANS := "res://fonts/Outfit.woff2"

const PIECES := [
	Color(0, 0, 0, 0),
	Color("4fd6e3"), Color("4f6df0"), Color("f59b3d"), Color("f2d04b"),
	Color("62d468"), Color("b05de0"), Color("ef4f62"), Color("6b7385"),
]

const _FILES := {
	"0:600": "res://fonts/BarlowCondensed-SemiBold.woff2",
	"0:700": "res://fonts/BarlowCondensed-Bold.woff2",
	"1:500": "res://fonts/Barlow-Medium.woff2",
	"1:600": "res://fonts/Barlow-SemiBold.woff2",
}

static var _fonts := {}
static var _mono_file: FontFile
static var _light_files := {}


static func _mono() -> FontFile:
	if _mono_file == null:
		_mono_file = load("res://fonts/JetBrainsMono.woff2")
	return _mono_file


## A face of the family, the same object for the same arguments. In the light theme the display face is Anybody,
## heavy and stretched, and the other two Outfit, set without tracking; set_light() turns the faces already handed
## out to the theme's, so a Label keeps up without being told.
static func font(family := SANS, weight := 500, spacing := 0) -> Font:
	var key := "%d:%d:%d" % [family, weight, spacing]
	if _fonts.has(key):
		return _fonts[key]
	var f := FontVariation.new()
	_face(f, family, weight, spacing)
	_fonts[key] = f
	return f


static func _face(f: FontVariation, family: int, weight: int, spacing: int) -> void:
	var server := TextServerManager.get_primary_interface()
	if light:
		f.base_font = _light_font(LIGHT_DISPLAY if family == DISPLAY else LIGHT_SANS)
		f.fallbacks = [_mono()]
		if family == DISPLAY:
			f.variation_opentype = {server.name_to_tag("wght"): 900 if weight >= 700 else 850, server.name_to_tag("wdth"): 125}
		else:
			f.variation_opentype = {server.name_to_tag("wght"): weight}
		f.spacing_glyph = 0
		return
	f.variation_opentype = {}
	if family == MONO:
		f.base_font = _mono()
		f.fallbacks = []
		f.variation_opentype = {server.name_to_tag("wght"): weight}
	else:
		var w := 700 if family == DISPLAY and weight >= 700 else (600 if weight >= 600 or family == DISPLAY else 500)
		f.base_font = load(_FILES["%d:%d" % [family, w]])
		f.fallbacks = [_mono()]
	f.spacing_glyph = spacing


static func _light_font(path: String) -> FontFile:
	if not _light_files.has(path):
		_light_files[path] = load(path)
	return _light_files[path]


## Draws the light theme or the dark one from now on. main.gd calls it, and tells everything else to draw again.
static func set_light(on: bool) -> void:
	if on == light:
		return
	light = on
	for key: String in _fonts:
		var parts := key.split(":")
		_face(_fonts[key], int(parts[0]), int(parts[1]), int(parts[2]))


static func em(size: int, amount: float) -> int:
	return roundi(size * amount)


static func label(text: String, size := 15, color := INK, family := SANS, weight := 500, tracking := 0.0) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_override("font", font(family, weight, em(size, tracking)))
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	return l


static func box(bg: Color, border := Color(0, 0, 0, 0), border_w := 0, pad := Vector2(14, 8)) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(border_w)
	s.content_margin_left = pad.x
	s.content_margin_right = pad.x
	s.content_margin_top = pad.y
	s.content_margin_bottom = pad.y
	s.anti_aliasing = false
	return s


static func outline(color: Color, width := 2, grow := 3.0) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.draw_center = false
	s.border_color = color
	s.set_border_width_all(width)
	s.set_expand_margin_all(grow)
	s.anti_aliasing = false
	return s


static var _boxes := {}


static func cached_box(bg: Color, border := Color(0, 0, 0, 0), border_w := 0, pad := Vector2(14, 8)) -> StyleBoxFlat:
	var key := [bg, border, border_w, pad]
	if not _boxes.has(key):
		_boxes[key] = box(bg, border, border_w, pad)
	return _boxes[key]


static func theme() -> Theme:
	var t := Theme.new()
	t.default_font = font(SANS, 500)
	t.default_font_size = 15
	t.set_color("font_color", "Label", INK)
	var empty := StyleBoxEmpty.new()
	t.set_stylebox("normal", "Button", box(Color(0, 0, 0, 0), INK, 1, Vector2(18, 8)))
	t.set_stylebox("hover", "Button", box(INK, INK, 1, Vector2(18, 8)))
	t.set_stylebox("pressed", "Button", box(INK, INK, 1, Vector2(18, 8)))
	t.set_stylebox("hover_pressed", "Button", box(INK, INK, 1, Vector2(18, 8)))
	t.set_stylebox("disabled", "Button", box(Color(0, 0, 0, 0), HAIR, 1, Vector2(18, 8)))
	t.set_stylebox("focus", "Button", outline(INK))
	t.set_font("font", "Button", font(DISPLAY, 600, em(15, 0.1)))
	t.set_font_size("font_size", "Button", 15)
	t.set_color("font_color", "Button", INK)
	t.set_color("font_hover_color", "Button", PAPER_3)
	t.set_color("font_focus_color", "Button", INK)
	t.set_color("font_pressed_color", "Button", PAPER_3)
	t.set_color("font_hover_pressed_color", "Button", PAPER_3)
	t.set_color("font_disabled_color", "Button", HAIR)
	t.set_stylebox("normal", "LineEdit", box(PAPER_3, INK, 1, Vector2(10, 7)))
	t.set_stylebox("read_only", "LineEdit", box(INK, INK, 1, Vector2(12, 9)))
	t.set_stylebox("focus", "LineEdit", outline(YELLOW, 2, 0.0))
	t.set_font("font", "LineEdit", font(MONO, 500))
	t.set_font_size("font_size", "LineEdit", 14)
	t.set_color("font_color", "LineEdit", INK)
	t.set_color("font_uneditable_color", "LineEdit", YELLOW)
	t.set_color("font_placeholder_color", "LineEdit", MUTE)
	t.set_color("caret_color", "LineEdit", INK)
	t.set_color("selection_color", "LineEdit", YELLOW)
	t.set_color("font_selected_color", "LineEdit", INK)
	t.set_stylebox("panel", "PanelContainer", empty)
	t.set_stylebox("scroll", "VScrollBar", box(Color(0, 0, 0, 0), Color(0, 0, 0, 0), 0, Vector2(4, 0)))
	t.set_stylebox("scroll_focus", "VScrollBar", box(Color(0, 0, 0, 0), Color(0, 0, 0, 0), 0, Vector2(4, 0)))
	t.set_stylebox("grabber", "VScrollBar", box(Color(INK, 0.35), Color(0, 0, 0, 0), 0, Vector2(4, 0)))
	t.set_stylebox("grabber_highlight", "VScrollBar", box(Color(INK, 0.6), Color(0, 0, 0, 0), 0, Vector2(4, 0)))
	t.set_stylebox("grabber_pressed", "VScrollBar", box(INK, Color(0, 0, 0, 0), 0, Vector2(4, 0)))
	t.set_stylebox("panel", "TooltipPanel", box(INK, INK, 0, Vector2(8, 5)))
	t.set_color("font_color", "TooltipLabel", ON_INK)
	t.set_font("font", "TooltipLabel", font(MONO, 500))
	t.set_font_size("font_size", "TooltipLabel", 12)
	t.set_color("font_color", "LinkButton", INK)
	t.set_color("font_hover_color", "LinkButton", INK)
	t.set_font("font", "LinkButton", font(SANS, 500))
	return t


static func text(ci: CanvasItem, pos: Vector2, s: String, size: int, color: Color, family := SANS, weight := 500,
		tracking := 0.0, align := HORIZONTAL_ALIGNMENT_LEFT, width := -1.0) -> void:
	ci.draw_string(font(family, weight, em(size, tracking)), pos, s, align, width, size, color)


static func text_width(s: String, size: int, family := SANS, weight := 500, tracking := 0.0) -> float:
	return font(family, weight, em(size, tracking)).get_string_size(s, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x


## `s`, cut short with an ellipsis when it is wider than `width`.
static func fit(s: String, size: int, width: float, family := SANS, weight := 500, tracking := 0.0) -> String:
	var out := s
	while out.length() > 1 and text_width(out, size, family, weight, tracking) > width:
		out = out.left(out.length() - 2).strip_edges() + "…"
	return out


## `s` as lines no wider than `width`, broken between words.
static func wrap(s: String, size: int, width: float, family := SANS, weight := 500, tracking := 0.0) -> Array[String]:
	var out: Array[String] = [""]
	for word in s.split(" "):
		var joined: String = word if out[-1] == "" else out[-1] + " " + word
		if out[-1] != "" and text_width(joined, size, family, weight, tracking) > width:
			out.append(word)
		else:
			out[-1] = joined
	return out


## The face of one of the menu's big buttons, its lower corners cut in by `left` and `right`.
static func slab(ci: CanvasItem, r: Rect2, left: float, right: float, face: Color, lip: Color) -> void:
	if r.size.x <= left + right or r.size.y <= LIP:
		return
	var p := r.position
	var e := r.end
	var k := (r.size.y - LIP) / r.size.y
	var low := PackedVector2Array([Vector2(e.x - right, e.y), Vector2(p.x + left, e.y)])
	ci.draw_colored_polygon(PackedVector2Array([p, Vector2(e.x, p.y)]) + low, face)
	ci.draw_colored_polygon(PackedVector2Array([Vector2(p.x + left * k, e.y - LIP), Vector2(e.x - right * k, e.y - LIP)]) + low, lip)


static func baseline(size: int, family := SANS, weight := 500) -> float:
	var f := font(family, weight)
	return (f.get_ascent(size) - f.get_descent(size)) / 2.0


## Draws `s` with the middle of its ink, not of its line, at `at`: a digit's ink sits off its line's middle.
static func text_inked(ci: CanvasItem, at: Vector2, s: String, size: int, color: Color, family := SANS, weight := 500,
		tracking := 0.0) -> void:
	var line := TextLine.new()
	line.add_string(s, font(family, weight, em(size, tracking)), size)
	var server := TextServerManager.get_primary_interface()
	var ink := Rect2()
	var x := 0.0
	for g: Dictionary in server.shaped_text_get_glyphs(line.get_rid()):
		var px := Vector2i(g.font_size, 0)
		var r := Rect2(Vector2(x, 0) + g.offset + server.font_get_glyph_offset(g.font_rid, px, g.index),
			server.font_get_glyph_size(g.font_rid, px, g.index))
		ink = ink.merge(r) if ink.has_area() else r
		x += g.advance
	text(ci, at - ink.get_center(), s, size, color, family, weight, tracking)


static func tag(ci: CanvasItem, x: float, cy: float, s: String, size: int, bg: Color, fg: Color, center := false,
		square := Color(0, 0, 0, 0), height := 0.0) -> float:
	var h := roundf(height if height > 0 else size * 1.8)
	var pad := roundf(size * 0.62)
	var mark := roundf(size * 0.46) if square.a > 0 else 0.0
	var tw := text_width(s, size, DISPLAY, 700, 0.12)
	var w := pad + (mark + pad * 0.7 if mark > 0 else 0.0) + tw + pad + h * 0.35
	var left := roundf(x - w / 2.0 if center else x)
	var top := roundf(cy - h / 2.0)
	# A pill in the light theme, slanted at its end in the dark.
	if light:
		rounded(ci, Rect2(left, top, w, h), bg, h / 2.0)
	else:
		ci.draw_colored_polygon(PackedVector2Array([Vector2(left, top), Vector2(left + w, top),
			Vector2(left + w - h * 0.35, top + h), Vector2(left, top + h)]), bg)
	var tx := left + pad
	if mark > 0:
		ci.draw_rect(Rect2(tx, roundf(cy - mark / 2.0), mark, mark), square)
		tx += mark + pad * 0.7
	text(ci, Vector2(tx, cy + baseline(size, DISPLAY, 700)), s, size, fg, DISPLAY, 700, 0.12)
	return w


static func frame(ci: CanvasItem, r: Rect2, tick: float) -> void:
	var x := roundf(r.position.x)
	var y := roundf(r.position.y)
	var rr := roundf(r.end.x)
	var b := roundf(r.end.y)
	ci.draw_rect(Rect2(x + 0.5, y + 0.5, rr - x, b - y), LINE, false, 1.0)
	ci.draw_rect(Rect2(rr - tick + 1, y, tick, 2), TICK)
	ci.draw_rect(Rect2(rr - 1, y, 2, tick), TICK)
	ci.draw_rect(Rect2(x, b - 1, tick, 2), TICK)
	ci.draw_rect(Rect2(x, b - tick + 1, 2, tick), TICK)


static func hazard(ci: CanvasItem, r: Rect2, band := 6.0) -> void:
	ci.draw_rect(r, INK)
	var x := r.position.x - r.size.y
	while x < r.end.x:
		ci.draw_colored_polygon(PackedVector2Array([Vector2(x, r.end.y), Vector2(x + band, r.end.y),
			Vector2(x + band + r.size.y, r.position.y), Vector2(x + r.size.y, r.position.y)]), YELLOW)
		x += band * 2


static func notched(r: Rect2, top_right := 0.0, bottom_right := 0.0) -> PackedVector2Array:
	var p := r.position
	var e := r.end
	var pts := PackedVector2Array([p])
	if top_right > 0:
		pts.append_array([Vector2(e.x - top_right, p.y), Vector2(e.x, p.y + top_right)])
	else:
		pts.append(Vector2(e.x, p.y))
	if bottom_right > 0:
		pts.append_array([Vector2(e.x, e.y - bottom_right), Vector2(e.x - bottom_right, e.y)])
	else:
		pts.append(e)
	pts.append(Vector2(p.x, e.y))
	return pts


## The colours of the game in the theme drawn: the dark ones above, or the light theme's (the web's, game.js): a
## greyboard ground, each player's panel a paper bezel, and the boards, hold and next black wells. `well_text` and
## `well_dim` are for words on a board, `on_fg` for words on a tag in the colour of text, `dots` for the grid in a board,
## `key` for an unlit key of the input display.
static func bg() -> Color:
	return Color("c9c7c0") if light else BG


static func panel() -> Color:
	return Color("f4f3ee") if light else PANEL


static func line() -> Color:
	return Color(0, 0, 0, 0.16) if light else LINE


static func fg() -> Color:
	return Color.BLACK if light else TEXT


static func dim() -> Color:
	return Color("4a4944") if light else DIM


static func faint() -> Color:
	return Color(0, 0, 0, 0.13) if light else FAINT


static func ink() -> Color:
	return Color.BLACK if light else INK


static func orange() -> Color:
	return Color("f08a1c") if light else ORANGE


static func field() -> Color:
	return Color.BLACK if light else FIELD


static func dots() -> Color:
	return Color("262626") if light else FAINT


static func well_text() -> Color:
	return Color("f4f3ee") if light else TEXT


static func well_dim() -> Color:
	return Color("a3a19a") if light else DIM


static func on_fg() -> Color:
	return Color("f4f3ee") if light else INK


static func key() -> Color:
	return Color("e3e1da") if light else PANEL


static var _rounds := {}


## Fills `r` in `color` with its corners rounded to `radius`, or only those corners given in `which` (top left, top
## right, bottom right, bottom left).
static func rounded(ci: CanvasItem, r: Rect2, color: Color, radius: float, which := [true, true, true, true]) -> void:
	var id := [color, roundi(radius), which]
	if not _rounds.has(id):
		var s := StyleBoxFlat.new()
		s.bg_color = color
		var k := roundi(radius)
		s.corner_radius_top_left = k if which[0] else 0
		s.corner_radius_top_right = k if which[1] else 0
		s.corner_radius_bottom_right = k if which[2] else 0
		s.corner_radius_bottom_left = k if which[3] else 0
		s.corner_detail = clampi(k / 2, 4, 16)
		_rounds[id] = s
	(_rounds[id] as StyleBoxFlat).draw(ci.get_canvas_item(), r)


## The points around `r` with its corners rounded to `radius`, or only those corners given in `which` (top left, top
## right, bottom right, bottom left).
static func rounded_points(r: Rect2, radius: float, which := [true, true, true, true]) -> PackedVector2Array:
	var pts := PackedVector2Array()
	var corners := [[r.position, Vector2(1, 1), PI], [Vector2(r.end.x, r.position.y), Vector2(-1, 1), PI * 1.5],
		[r.end, Vector2(-1, -1), 0.0], [Vector2(r.position.x, r.end.y), Vector2(1, -1), PI * 0.5]]
	var steps := clampi(roundi(radius / 2.0), 4, 16)
	for i in 4:
		var at: Vector2 = corners[i][0]
		if not which[i] or radius <= 0.0:
			pts.append(at)
			continue
		var c: Vector2 = at + corners[i][1] * radius
		for s in steps + 1:
			var a: float = corners[i][2] + PI / 2.0 * s / steps
			pts.append(c + Vector2(cos(a), sin(a)) * radius)
	return pts


static var _tiles := {}


## The light theme's texture `name` (textures/SOURCES.txt) repeated from the top left over at least `size`, for any
## surface on screen to take its own part of it and so line up with every other.
static func tiles(name: String, size: Vector2) -> Texture2D:
	var t: ImageTexture = _tiles.get(name)
	if t and t.get_width() >= size.x and t.get_height() >= size.y:
		return t
	var tile := (load("res://textures/%s.webp" % name) as Texture2D).get_image()
	if tile.is_compressed():
		tile.decompress()
	var step := tile.get_size()
	var across := ceili(maxf(size.x, t.get_width() if t else 0.0) / step.x)
	var down := ceili(maxf(size.y, t.get_height() if t else 0.0) / step.y)
	var img := Image.create(across * step.x, down * step.y, false, tile.get_format())
	for y in down:
		for x in across:
			img.blit_rect(tile, Rect2i(Vector2i.ZERO, step), Vector2i(x * step.x, y * step.y))
	t = ImageTexture.create_from_image(img)
	_tiles[name] = t
	return t


## Fills the polygon `pts` with the light theme's paper, or else its ground, tiled from the screen's top left.
static func surface(ci: CanvasItem, pts: PackedVector2Array, on_paper := true) -> void:
	var o := ci.get_global_transform().origin
	var tex := tiles("paper" if on_paper else "ground", ci.get_viewport_rect().size + o.abs() + Vector2(64, 64))
	var uvs := PackedVector2Array()
	for p in pts:
		uvs.append((p + o) / Vector2(tex.get_size()))
	ci.draw_colored_polygon(pts, Color.WHITE, uvs, tex)


## The dark theme's ground over `size` from the top left, as its menu has it and the game behind it: `bg`, a faint line
## every 3 pixels and a grid of faint blue lines 96 pixels apart.
static func dark_ground(ci: CanvasItem, size: Vector2, bg := Color("101214")) -> void:
	ci.draw_rect(Rect2(Vector2.ZERO, size), bg)
	var y := 0.0
	while y < size.y:
		ci.draw_rect(Rect2(0, y, size.x, 1), Color(1, 1, 1, 0.022))
		y += 3
	var x := 0.0
	while x < size.x:
		ci.draw_rect(Rect2(x, 0, 1, size.y), Color(0.588, 0.784, 0.941, 0.045))
		x += 96
	y = 0.0
	while y < size.y:
		ci.draw_rect(Rect2(0, y, size.x, 1), Color(0.588, 0.784, 0.941, 0.045))
		y += 96


static var _halftone: ImageTexture
static var _halftone_size := Vector2i.ZERO


## The light theme's halftone over `size` from the top left, as the web's menu and game print it (site/src/game.js):
## dots 9 pixels apart in two patches that fade out, one at the top left and a bigger one at the bottom right. Made
## once for a size, as a picture.
static func halftone(ci: CanvasItem, size: Vector2) -> void:
	var s := Vector2i(size.ceil())
	if s.x <= 0 or s.y <= 0:
		return
	if _halftone == null or _halftone_size != s:
		var im := Image.create_empty(s.x, s.y, false, Image.FORMAT_RGBA8)
		# Each: its middle, half its width and height, its darkest, and how far out from the middle it stays that dark.
		for p: Array in [[260.0, 160.0, 380.0, 280.0, 0.2, 0.0], [s.x - 290.0, s.y - 120.0, 450.0, 300.0, 0.22, 0.2]]:
			var c := Vector2(p[0], p[1])
			var rad := Vector2(p[2], p[3])
			var y := maxf(4.0, floorf((c.y - rad.y) / 9.0) * 9.0 + 4.0)
			while y < minf(s.y - 3.0, c.y + rad.y):
				var x := maxf(4.0, floorf((c.x - rad.x) / 9.0) * 9.0 + 4.0)
				while x < minf(s.x - 3.0, c.x + rad.x):
					var d := ((Vector2(x, y) - c) / rad).length()
					if d < 1.0:
						var col := Color(0, 0, 0, p[4] * minf(1.0, (1.0 - d) / (1.0 - p[5])))
						# A round dot about 4 pixels across, the plus of two bars, its corners softer.
						im.fill_rect(Rect2i(int(x) - 1, int(y) - 2, 2, 4), col)
						im.fill_rect(Rect2i(int(x) - 2, int(y) - 1, 4, 2), col)
					x += 9.0
				y += 9.0
		_halftone = ImageTexture.create_from_image(im)
		_halftone_size = s
	ci.draw_texture(_halftone, Vector2.ZERO)


## The light theme's ground over `r`.
static func ground(ci: CanvasItem, r: Rect2) -> void:
	var o := ci.get_global_transform().origin
	var tex := tiles("ground", ci.get_viewport_rect().size + o.abs() + Vector2(64, 64))
	ci.draw_texture_rect_region(tex, r, Rect2(r.position + o, r.size))


## A piece of the light theme's paper: `r` with its corners rounded to `radius`, smooth at its edges.
static func paper_rect(ci: CanvasItem, r: Rect2, radius: float) -> void:
	rounded(ci, r, panel(), radius)
	surface(ci, rounded_points(r.grow(-0.5), maxf(0.0, radius - 0.5)))


## A black well for the light theme's boards, hold and next: a rounded rectangle.
## A black well at `r`, its corners rounded by `radius`; with `tab`, a name tab that size cut out of its top left corner
## (see tabbed_points), its edges drawn smooth.
static func well(ci: CanvasItem, r: Rect2, radius: float, tab := Vector2.ZERO) -> void:
	if tab == Vector2.ZERO:
		rounded(ci, r, field(), radius)
		return
	var k := tab.y * 0.4
	var pts := tabbed_points(r, tab, k, k, radius)
	ci.draw_colored_polygon(pts, field())
	ci.draw_polyline(pts + PackedVector2Array([pts[0]]), field(), 1.0, true)


## The size of the light theme's name tab for a well, for `label`: as wide as the name and a column either side of it.
static func tab_size(label: String, unit: float) -> Vector2:
	return Vector2(text_width(label, roundi(unit * 1.3), DISPLAY, 700, 0.12) + unit * 2.0, unit * 1.75)


## The light theme's name for a well whose top left corner is `at`, on what lies around the well, which shows there as
## the well is cut away around it (well() with a tab). `unit` is a column.
static func notch(ci: CanvasItem, at: Vector2, label: String, unit: float) -> void:
	var size := roundi(unit * 1.3)
	# A little over the middle of the tab, which the curve below it makes look lower than it is.
	text(ci, Vector2(at.x + unit * 0.9, at.y + tab_size(label, unit).y * 0.43 + baseline(size, DISPLAY, 700)), label, size, fg(),
		DISPLAY, 700, 0.12)


## The points of an arc around `c` from angle `a0` to `a1`, both included.
static func arc_points(c: Vector2, r: float, a0: float, a1: float) -> PackedVector2Array:
	var out := PackedVector2Array()
	var steps := maxi(2, ceili(absf(a1 - a0) * maxf(r, 1.0) / 4.0))
	for k in steps + 1:
		var a := lerpf(a0, a1, float(k) / steps)
		out.append(c + Vector2(cos(a), sin(a)) * r)
	return out


## The outline of a well at `r` with a tab cut out of its top left corner, `tab` being the tab's far corner from the
## well's: the tab's foot rounds into the well by `foot`, the well's corners beside the tab round away from it by
## `fillet`, and its other corners round by `radius`. The well is shaped, not covered, so none of it shows at the tab.
static func tabbed_points(r: Rect2, tab: Vector2, foot: float, fillet: float, radius: float) -> PackedVector2Array:
	var p := r.position
	var e := r.end
	var pts := arc_points(Vector2(p.x + fillet, p.y + tab.y + fillet), fillet, PI, PI * 1.5)
	# Beside a tab nearly as wide as the well there is not the room for both corners whole: they would cross.
	var fits := minf(1.0, maxf(0.0, r.size.x - tab.x) * 0.98 / maxf(fillet + radius, 0.01))
	var near := fillet * fits
	var far := radius * fits
	pts.append_array(arc_points(p + tab - Vector2(foot, foot), foot, PI * 0.5, 0.0))
	pts.append_array(arc_points(Vector2(p.x + tab.x + near, p.y + near), near, PI, PI * 1.5))
	pts.append_array(arc_points(Vector2(e.x - far, p.y + far), far, PI * 1.5, TAU))
	pts.append_array(arc_points(e - Vector2(radius, radius), radius, 0.0, PI * 0.5))
	pts.append_array(arc_points(Vector2(p.x + radius, e.y - radius), radius, PI * 0.5, PI))
	return pts
