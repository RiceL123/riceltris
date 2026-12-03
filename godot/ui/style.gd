class_name Style

const BG := Color("0b0d12")
const SURFACE := Color("141821")
const RAISED := Color("1c212d")
const LINE := Color("2a3142")
const TEXT := Color("eef1f6")
const MUTED := Color("8c95a8")
const ACCENT := Color("ffb547")
const ACCENT_TEXT := Color("1a1206")
const GOOD := Color("4cd38a")
const BAD := Color("ff5d6c")
const FIELD := Color("0f1218")
const GRID := Color("262c3a")

const PIECES := [
	Color(0, 0, 0, 0),
	Color("4fd6e3"), Color("4f6df0"), Color("f59b3d"), Color("f2d04b"),
	Color("62d468"), Color("b05de0"), Color("ef4f62"), Color("6b7385"),
]

static var _fonts := {}


static func font(weight := 500) -> Font:
	if _fonts.has(weight):
		return _fonts[weight]
	var f := FontVariation.new()
	f.base_font = load("res://fonts/SpaceGrotesk.ttf")
	var wght := TextServerManager.get_primary_interface().name_to_tag("wght")
	f.variation_opentype = {wght: weight}
	_fonts[weight] = f
	return f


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


static var _boxes := {}


static func cached_box(bg: Color, border := Color(0, 0, 0, 0), border_w := 0, pad := Vector2(14, 8)) -> StyleBoxFlat:
	var key := [bg, border, border_w, pad]
	if not _boxes.has(key):
		_boxes[key] = box(bg, border, border_w, pad)
	return _boxes[key]


static func theme() -> Theme:
	var t := Theme.new()
	t.default_font = font(500)
	t.default_font_size = 16
	t.set_color("font_color", "Label", TEXT)
	for cls in ["Button", "OptionButton", "CheckButton"]:
		t.set_stylebox("normal", cls, box(RAISED))
		t.set_stylebox("hover", cls, box(RAISED.lightened(0.08)))
		t.set_stylebox("pressed", cls, box(ACCENT))
		t.set_stylebox("disabled", cls, box(SURFACE))
		t.set_stylebox("focus", cls, box(Color(0, 0, 0, 0), ACCENT, 2))
		t.set_color("font_color", cls, TEXT)
		t.set_color("font_hover_color", cls, TEXT)
		t.set_color("font_focus_color", cls, TEXT)
		t.set_color("font_pressed_color", cls, ACCENT_TEXT)
		t.set_color("font_hover_pressed_color", cls, ACCENT_TEXT)
		t.set_color("font_disabled_color", cls, MUTED.darkened(0.3))
	t.set_stylebox("normal", "CheckButton", box(Color(0, 0, 0, 0)))
	t.set_stylebox("pressed", "CheckButton", box(Color(0, 0, 0, 0)))
	t.set_stylebox("hover", "CheckButton", box(Color(0, 0, 0, 0)))
	t.set_stylebox("hover_pressed", "CheckButton", box(Color(0, 0, 0, 0)))
	t.set_color("font_pressed_color", "CheckButton", TEXT)
	t.set_color("font_hover_pressed_color", "CheckButton", TEXT)
	t.set_stylebox("panel", "PopupMenu", box(RAISED, LINE, 1, Vector2(6, 6)))
	t.set_color("font_color", "PopupMenu", TEXT)
	t.set_color("font_hover_color", "PopupMenu", ACCENT)
	t.set_stylebox("hover", "PopupMenu", box(SURFACE))
	t.set_stylebox("panel", "PanelContainer", box(SURFACE, LINE, 1, Vector2(22, 18)))
	t.set_stylebox("scroll", "VScrollBar", box(Color(0, 0, 0, 0), Color(0, 0, 0, 0), 0, Vector2(3, 0)))
	t.set_stylebox("grabber", "VScrollBar", box(LINE, Color(0, 0, 0, 0), 0, Vector2(3, 0)))
	t.set_stylebox("grabber_highlight", "VScrollBar", box(MUTED, Color(0, 0, 0, 0), 0, Vector2(3, 0)))
	t.set_stylebox("grabber_pressed", "VScrollBar", box(ACCENT, Color(0, 0, 0, 0), 0, Vector2(3, 0)))
	t.set_color("default_color", "RichTextLabel", TEXT)
	t.set_font("bold_font", "RichTextLabel", font(700))
	t.set_font("normal_font", "RichTextLabel", font(400))
	t.set_color("font_color", "LinkButton", ACCENT)
	return t


static func label(text: String, size := 16, color := TEXT, weight := 500) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_override("font", font(weight))
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	return l
