class_name Icons

const PATHS := {
	"versus": "M6 8l9 8-9 8M26 8l-9 8 9 8M3 28h26",
	"sprint": "M7 28V4M7 5h17l-4 5 4 5H7M12 20h12M16 24h8",
	"blitz": "M18 3L7 18h8l-2 11 12-16h-8l3-10z",
	"cheese": "M4 8h24M4 14h9m6 0h9M4 20h17m4 0h3M4 26h3m4 0h17",
	"zen": "M16 4a12 12 0 1 0 12 12M16 10a6 6 0 1 0 6 6",
	"settings": "M13 3h6l1 4 4 2 4-2 3 5-3 3v4l3 3-3 5-4-2-4 2-1 4h-6l-1-4-4-2-4 2-3-5 3-3v-4l-3-3 3-5 4 2 4-2zM12 12h8v8h-8z",
	"controls": "M10 9h12a6 6 0 0 1 5.8 4.4l2 8.2a3 3 0 0 1-5.2 2.8L21 21H11l-3.6 3.4a3 3 0 0 1-5.2-2.8l2-8.2A6 6 0 0 1 10 9zM10 13.5v5M7.5 16h5M20.8 15a1.2 1.2 0 0 0 2.4 0a1.2 1.2 0 0 0-2.4 0M23.8 18a1.2 1.2 0 0 0 2.4 0a1.2 1.2 0 0 0-2.4 0",
	"skins": "M4 4h10v10H4zM18 4h10v10H18zM4 18h10v10H4zM18 18h10v10H18z",
	"sound": "M4 12h6l8-7v22l-8-7H4zM22 11l3 5-3 5M26 7l4 9-4 9",
	# The volume button's: muted, quiet, and `sound` for loud.
	"muted": "M4 12h6l8-7v22l-8-7H4zM22 12l8 8M30 12l-8 8",
	"quiet": "M4 12h6l8-7v22l-8-7H4zM22 11l3 5-3 5",
	"replays": "M6 16a10 10 0 1 0 3-7M5 4v6h6M16 10v7l5 3",
	# The buttons under a replay.
	"play": "M9 5l17 11L9 27z",
	"pause": "M7 5h6v22H7zM19 5h6v22h-6z",
	"back5": "M5 17a11 11 0 1 0 4-8.5M5 4v6h6M19 12h-5l-0.6 4.4h2.8a2.8 2.8 0 0 1 0 5.6h-2.8",
	"forward5": "M27 17a11 11 0 1 1-4-8.5M27 4v6h-6M19 12h-5l-0.6 4.4h2.8a2.8 2.8 0 0 1 0 5.6h-2.8",
	"slower": "M7 16h18",
	"faster": "M7 16h18M16 7v18",
	"restart": "M7 6v20M26 6L12 16l14 10z",
	"exit": "M18 5H6v22h12M13 16h15M22 10l6 6-6 6",
	"scoring": "M5 28V18h5v10M13 28V8h5v20M21 28V13h5v15M3 28h26",
	"lan": "M13 4h6v6h-6zM4 22h6v6H4zM22 22h6v6h-6zM16 10v6M7 22v-6h18v6",
	"bot": "M6 10h20v16H6zM16 10V5M13 5h6M11 16h3v3h-3zM18 16h3v3h-3zM12 22.5h8",
	"search": "M13 4a9 9 0 1 0 0 18a9 9 0 1 0 0-18M20 20l8 8",
	"about": "M16 3l13 13-13 13L3 16zM16 13v9M16 9v1",
	# The themes, as a light/dark/system switch: light, dark, and the system's choice of them.
	"sun": "M16 9a7 7 0 1 0 0 14a7 7 0 1 0 0-14M16 2v3.5M16 26.5V30M2 16h3.5M26.5 16H30M6.1 6.1l2.5 2.5M23.4 23.4l2.5 2.5M6.1 25.9l2.5-2.5M23.4 8.6l2.5-2.5",
	"moon": "M27 18.5A11.5 11.5 0 1 1 13.5 5a9 9 0 0 0 13.5 13.5z",
	"system": "M4 6h24v16H4zM10 27h12M16 22v5",
}
const LETTERS := {"hold": "H", "restart": "R"}

static var _parsed := {}


static func line(ci: CanvasItem, name: String, r: Rect2, col: Color, width := 2.4) -> void:
	if not _parsed.has(name):
		_parsed[name] = _parse(PATHS[name])
	var s := minf(r.size.x, r.size.y) / 32.0
	var o := r.get_center() - Vector2(16, 16) * s
	for poly in _parsed[name]:
		var pts := PackedVector2Array()
		for p in poly:
			pts.append(o + p * s)
		ci.draw_polyline(pts, col, maxf(1.0, width * s), true)


static func _parse(d: String) -> Array:
	var tokens := PackedStringArray()
	var num := ""
	for ch in d:
		if ch in "MmLlHhVvAaZz":
			if num != "":
				tokens.append(num)
				num = ""
			tokens.append(ch)
		elif ch == " " or ch == ",":
			if num != "":
				tokens.append(num)
				num = ""
		elif ch == "-" and num != "":
			tokens.append(num)
			num = "-"
		else:
			num += ch
	if num != "":
		tokens.append(num)
	var out: Array = []
	var cur: Array = []
	var p := Vector2.ZERO
	var start := Vector2.ZERO
	var cmd := ""
	var i := 0
	while i < tokens.size():
		if tokens[i] in ["M", "m", "L", "l", "H", "h", "V", "v", "A", "a", "Z", "z"]:
			cmd = tokens[i]
			i += 1
			if cmd == "Z" or cmd == "z":
				cur.append(start)
				p = start
				continue
		var rel := cmd == cmd.to_lower()
		match cmd.to_upper():
			"M":
				if cur.size() > 1:
					out.append(cur)
				p = Vector2(float(tokens[i]), float(tokens[i + 1])) + (p if rel else Vector2.ZERO)
				i += 2
				start = p
				cur = [p]
				cmd = "l" if rel else "L"
			"L":
				p = Vector2(float(tokens[i]), float(tokens[i + 1])) + (p if rel else Vector2.ZERO)
				i += 2
				cur.append(p)
			"H":
				p.x = float(tokens[i]) + (p.x if rel else 0.0)
				i += 1
				cur.append(p)
			"V":
				p.y = float(tokens[i]) + (p.y if rel else 0.0)
				i += 1
				cur.append(p)
			"A":
				var radius := float(tokens[i])
				var large := tokens[i + 3] == "1"
				var sweep := tokens[i + 4] == "1"
				var end := Vector2(float(tokens[i + 5]), float(tokens[i + 6])) + (p if rel else Vector2.ZERO)
				i += 7
				cur.append_array(_arc(p, end, radius, large, sweep))
				p = end
	if cur.size() > 1:
		out.append(cur)
	return out


static func _arc(a: Vector2, b: Vector2, radius: float, large: bool, sweep: bool) -> Array:
	var mid := (a + b) / 2.0
	var half := a.distance_to(b) / 2.0
	var r := maxf(radius, half)
	var h := sqrt(maxf(0.0, r * r - half * half))
	var n := (a - b).normalized().orthogonal()
	var center := mid + n * h * (1.0 if large != sweep else -1.0)
	var t0 := (a - center).angle()
	var t1 := (b - center).angle()
	var span := t1 - t0
	if sweep and span < 0:
		span += TAU
	if not sweep and span > 0:
		span -= TAU
	var out: Array = []
	var steps := maxi(6, int(absf(span) * 8))
	for k in range(1, steps + 1):
		var t := t0 + span * k / steps
		out.append(center + Vector2(cos(t), sin(t)) * r)
	return out


static func action(ci: CanvasItem, name: String, r: Rect2, col: Color) -> void:
	var c := r.get_center()
	var a := minf(r.size.x, r.size.y) * 0.3
	var w := maxf(1.5, a * 0.28)
	if LETTERS.has(name):
		var size := int(minf(r.size.x, r.size.y) * 0.62)
		if size < 1:
			return
		Style.text(ci, Vector2(r.position.x, c.y + Style.baseline(size, Style.MONO, 700)), LETTERS[name], size, col,
			Style.MONO, 700, 0.0, HORIZONTAL_ALIGNMENT_CENTER, r.size.x)
		return
	match name:
		"move_left":
			_arrow(ci, c, a, Vector2.LEFT, col, w)
		"move_right":
			_arrow(ci, c, a, Vector2.RIGHT, col, w)
		"soft_drop":
			_arrow(ci, c, a, Vector2.DOWN, col, w)
		"hard_drop":
			_arrow(ci, c - Vector2(0, a * 0.2), a * 0.8, Vector2.DOWN, col, w)
			ci.draw_rect(Rect2(c + Vector2(-a * 0.8, a * 0.75), Vector2(1.6 * a, w)), col)
		"rotate_cw":
			_arc_icon(ci, c, a, -PI * 0.75, PI * 0.75, true, col, w)
		"rotate_ccw":
			_arc_icon(ci, c, a, PI * 1.75, PI * 0.25, false, col, w)
		"rotate_180":
			_arc_icon(ci, c, a, PI, 0.0, true, col, w)
			_arc_head(ci, c, a, PI, false, col, w)


static func _arrow(ci: CanvasItem, c: Vector2, a: float, dir: Vector2, col: Color, w: float) -> void:
	var side := Vector2(-dir.y, dir.x)
	var tip := c + dir * a
	ci.draw_line(c - dir * a, tip - dir * w * 0.5, col, w)
	ci.draw_colored_polygon(PackedVector2Array([tip + dir * w * 0.3, tip - dir * a * 0.75 + side * a * 0.7,
		tip - dir * a * 0.75 - side * a * 0.7]), col)


static func _arc_icon(ci: CanvasItem, c: Vector2, a: float, from: float, to: float, clockwise: bool, col: Color, w: float) -> void:
	var span := to - from
	if clockwise and span < 0:
		span += TAU
	if not clockwise and span > 0:
		span -= TAU
	ci.draw_arc(c, a * 0.85, from, from + span, 24, col, w, true)
	_arc_head(ci, c, a, from + span, clockwise, col, w)


static func _arc_head(ci: CanvasItem, c: Vector2, a: float, at: float, clockwise: bool, col: Color, w: float) -> void:
	var p := c + Vector2(cos(at), sin(at)) * a * 0.85
	var tangent := Vector2(-sin(at), cos(at)) * (1.0 if clockwise else -1.0)
	var normal := Vector2(cos(at), sin(at))
	var s := a * 0.42 + w
	ci.draw_colored_polygon(PackedVector2Array([p + tangent * s, p - tangent * s * 0.2 + normal * s * 0.75, p - tangent * s * 0.2 - normal * s * 0.75]), col)
