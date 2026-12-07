class_name Blocks


static func draw(ci: CanvasItem, r: Rect2, k: int, style: String, colors: Array, ghost := false, dim := false,
		tex: Texture2D = null, src: Array = [], alpha := 1.0) -> void:
	if tex != null:
		var idx := 0 if ghost and _has(src, 0) else k
		if _has(src, idx):
			var tint := Color.WHITE
			if ghost and idx != 0:
				tint = Color(1, 1, 1, 0.3)
			elif dim:
				tint = Color(0.45, 0.45, 0.45)
			tint.a *= alpha
			ci.draw_texture_rect_region(tex, r, src[idx], tint)
			return
	var col: Color = colors[8] if dim else colors[k]
	if alpha < 1.0:
		col.a *= alpha
	if ghost:
		ci.draw_rect(r.grow(-r.size.x * 0.12), Color(col, 0.32 * col.a), false, maxf(1.0, r.size.x * 0.05))
		return
	var inner := r.grow(-maxf(0.5, r.size.x * 0.03))
	var edge := inner.size.x * 0.16
	var p := inner.position
	var e := inner.end
	match style:
		"flat":
			ci.draw_rect(r, col)
		"bevel":
			ci.draw_rect(inner, col)
			ci.draw_colored_polygon(PackedVector2Array([p, Vector2(e.x, p.y), Vector2(e.x - edge, p.y + edge), p + Vector2(edge, edge), Vector2(p.x + edge, e.y - edge), Vector2(p.x, e.y)]), col.lightened(0.3))
			ci.draw_colored_polygon(PackedVector2Array([e, Vector2(p.x, e.y), Vector2(p.x + edge, e.y - edge), e - Vector2(edge, edge), Vector2(e.x - edge, p.y + edge), Vector2(e.x, p.y)]), col.darkened(0.3))
		"outline":
			ci.draw_rect(inner, Color(col, 0.16 * col.a))
			ci.draw_rect(inner.grow(-edge * 0.5), col, false, maxf(1.5, edge))
		"neon":
			ci.draw_rect(inner.grow(1), Color(col, 0.25 * col.a), false, maxf(2.0, edge * 1.4))
			ci.draw_rect(inner, Color(col, 0.12 * col.a))
			ci.draw_rect(inner.grow(-edge * 0.4), col.lightened(0.25), false, maxf(1.2, edge * 0.6))
		"gem":
			var c := inner.get_center()
			ci.draw_rect(inner, col.darkened(0.25))
			ci.draw_colored_polygon(PackedVector2Array([p, Vector2(e.x, p.y), c]), col.lightened(0.25))
			ci.draw_colored_polygon(PackedVector2Array([p, c, Vector2(p.x, e.y)]), col.lightened(0.05))
			ci.draw_colored_polygon(PackedVector2Array([Vector2(e.x, p.y), e, c]), col.darkened(0.1))
			ci.draw_rect(inner.grow(-inner.size.x * 0.24), col)
		"rounded":
			ci.draw_style_box(_rounded(col, int(inner.size.x)), inner.grow(-inner.size.x * 0.04))
		_:
			ci.draw_rect(inner, col)
			ci.draw_rect(Rect2(p, Vector2(inner.size.x, inner.size.y * 0.2)), col.lightened(0.22))
			ci.draw_rect(Rect2(p + Vector2(0, inner.size.y * 0.82), Vector2(inner.size.x, inner.size.y * 0.18)), col.darkened(0.18))


static func piece(ci: CanvasItem, kind: int, origin: Vector2, size: float, style: String, colors: Array,
		dim := false, tex: Texture2D = null, src: Array = []) -> void:
	var cells := RiceltrisGame.piece_cells(kind)
	var w := 0
	var top := 99
	var bottom := 0
	for i in range(0, cells.size(), 2):
		w = maxi(w, cells[i] + 1)
		top = mini(top, cells[i + 1])
		bottom = maxi(bottom, cells[i + 1] + 1)
	var offset := Vector2((4 - w) * size / 2.0, (2 - (bottom - top)) * size / 2.0 - top * size)
	for i in range(0, cells.size(), 2):
		draw(ci, Rect2(origin + offset + Vector2(cells[i], cells[i + 1]) * size, Vector2(size, size)), kind, style, colors, false, dim, tex, src)


static var _rounded_cache := {}


static func _rounded(col: Color, size: int) -> StyleBoxFlat:
	var key := [col, size]
	if not _rounded_cache.has(key):
		var sb := StyleBoxFlat.new()
		sb.bg_color = col
		sb.set_corner_radius_all(int(size * 0.32))
		sb.anti_aliasing = true
		sb.border_color = col.lightened(0.25)
		sb.border_width_top = maxi(1, int(size * 0.1))
		_rounded_cache[key] = sb
	return _rounded_cache[key]


static func _has(src: Array, k: int) -> bool:
	return k < src.size() and (src[k] as Rect2i).size.x > 0
