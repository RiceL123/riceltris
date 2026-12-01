class_name Icons


static func action(ci: CanvasItem, name: String, r: Rect2, col: Color) -> void:
	var c := r.get_center()
	var a := minf(r.size.x, r.size.y) * 0.3
	var w := maxf(1.5, a * 0.28)
	match name:
		"move_left":
			_tri(ci, c, a, Vector2.LEFT, col)
		"move_right":
			_tri(ci, c, a, Vector2.RIGHT, col)
		"soft_drop":
			_tri(ci, c, a, Vector2.DOWN, col)
		"hard_drop":
			_tri(ci, c - Vector2(0, a * 0.25), a * 0.85, Vector2.DOWN, col)
			ci.draw_rect(Rect2(c + Vector2(-a, a * 0.75), Vector2(2 * a, w)), col)
		"rotate_cw":
			_arc(ci, c, a, -PI * 0.75, PI * 0.75, true, col, w)
		"rotate_ccw":
			_arc(ci, c, a, PI * 1.75, PI * 0.25, false, col, w)
		"rotate_180":
			_arc(ci, c, a, PI, 0.0, true, col, w)
			_arc_head(ci, c, a, PI, false, col, w)
		"hold":
			ci.draw_rect(Rect2(c - Vector2(a, a), Vector2(2 * a, 2 * a)), col, false, w)
			ci.draw_rect(Rect2(c - Vector2(a, a) * 0.42, Vector2(a, a) * 0.84), col)
		"restart":
			_arc(ci, c, a, -PI * 0.4, PI * 1.45, true, col, w)


static func _tri(ci: CanvasItem, c: Vector2, a: float, dir: Vector2, col: Color) -> void:
	var side := Vector2(-dir.y, dir.x)
	ci.draw_colored_polygon(PackedVector2Array([c + dir * a, c - dir * a * 0.7 + side * a, c - dir * a * 0.7 - side * a]), col)


static func _arc(ci: CanvasItem, c: Vector2, a: float, from: float, to: float, clockwise: bool, col: Color, w: float) -> void:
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
