class_name Disc
extends Control

const W := 10
const H := 20
const SHAPES := [
	[[0, 1], [1, 1], [2, 1], [3, 1]],
	[[0, 0], [0, 1], [1, 1], [2, 1]],
	[[2, 0], [0, 1], [1, 1], [2, 1]],
	[[0, 0], [1, 0], [0, 1], [1, 1]],
	[[1, 0], [2, 0], [0, 1], [1, 1]],
	[[1, 0], [0, 1], [1, 1], [2, 1]],
	[[0, 0], [1, 0], [1, 1], [2, 1]],
]

var console: Control
var mode: Dictionary = {}
var record: Dictionary = {}
var _grid: Array = []
var _piece: Dictionary = {}
var _garbage := 0
var _spin := 0.0
var _timer := Timer.new()


func _init(owner: Control) -> void:
	console = owner
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_timer.wait_time = 0.09
	_timer.timeout.connect(_step)
	add_child(_timer)
	visibility_changed.connect(_sync_timer)


func _ready() -> void:
	_sync_timer()


func _sync_timer() -> void:
	if not _timer.is_inside_tree():
		return
	if is_visible_in_tree():
		_timer.start()
	else:
		_timer.stop()


func set_mode(m: Dictionary, r: Dictionary) -> void:
	mode = m
	record = r
	_garbage = 7 if m.get("art", "") == "cheese" else 0
	_reset()
	queue_redraw()


func _reset() -> void:
	_grid = []
	for y in H:
		var row := []
		row.resize(W)
		row.fill(0)
		if y >= H - _garbage:
			var hole := randi() % W
			for x in W:
				row[x] = 0 if x == hole else 8
		_grid.append(row)
	_spawn()


func _fits(cells: Array, x: int, y: int) -> bool:
	for c in cells:
		var gx: int = x + c[0]
		var gy: int = y + c[1]
		if gx < 0 or gx >= W or gy >= H or (gy >= 0 and _grid[gy][gx] != 0):
			return false
	return true


func _evaluate(cells: Array, x: int, y: int) -> float:
	var g: Array = []
	for row in _grid:
		g.append(row.duplicate())
	for c in cells:
		g[y + c[1]][x + c[0]] = 1
	var holes := 0
	var height := 0
	var full := 0
	for col in W:
		var seen := false
		for r in H:
			if g[r][col] != 0:
				if not seen:
					height += H - r
				seen = true
			elif seen:
				holes += 1
	for row in g:
		if not row.has(0):
			full += 1
	return full * 8 - holes * 6 - height * 0.4 + randf() * 1.5


func _spawn() -> void:
	var k := randi() % 7
	var best: Dictionary = {}
	for rot in 4:
		var cells: Array = SHAPES[k].duplicate(true)
		for _r in rot:
			var turned: Array = []
			for c in cells:
				turned.append([2 - c[1], c[0]])
			cells = turned
		var min_x := 99
		var min_y := 99
		var max_x := 0
		for c in cells:
			min_x = mini(min_x, c[0])
			min_y = mini(min_y, c[1])
		for c in cells:
			c[0] -= min_x
			c[1] -= min_y
			max_x = maxi(max_x, c[0])
		for x in W - max_x:
			if not _fits(cells, x, 0):
				continue
			var y := 0
			while _fits(cells, x, y + 1):
				y += 1
			var score := _evaluate(cells, x, y)
			if best.is_empty() or score > best.score:
				best = {"cells": cells, "x": x, "y": y, "score": score}
	if best.is_empty():
		_reset()
		return
	_piece = {"k": k + 1, "cells": best.cells, "x": best.x, "y": -2, "target": best.y}


func _step() -> void:
	if _piece.is_empty():
		return
	if _piece.y < _piece.target:
		_piece.y += 1
	else:
		for c in _piece.cells:
			var gy: int = _piece.y + c[1]
			if gy >= 0:
				_grid[gy][_piece.x + c[0]] = _piece.k
		var kept: Array = []
		for row in _grid:
			if row.has(0):
				kept.append(row)
		while kept.size() < H:
			var empty := []
			empty.resize(W)
			empty.fill(0)
			kept.push_front(empty)
		_grid = kept
		if (_grid[2] as Array).any(func(v: int) -> bool: return v != 0):
			_reset()
		else:
			_spawn()
	if not console.app.reduced_motion:
		_spin = fmod(_spin + TAU * 0.09 / 120.0, TAU)
	queue_redraw()


func _draw() -> void:
	var d := size.x
	var c := size / 2.0
	var r := d / 2.0
	draw_circle(c + Vector2(0, 26), r + 4, Color(0, 0, 0, 0.28))
	draw_circle(c, r, Color("0a0b0c"))
	var rot := deg_to_rad(-28)
	var ring := r - 5
	var sides := [[-PI / 2, Color("d9d9d4")], [0.0, Color("3a3e44")], [PI / 2, Color("d9d9d4")], [PI, Color("3a3e44")]]
	draw_arc(c, ring, 0, TAU, 128, Color("2a2e33"), 10.0, true)
	for s in sides:
		var mid: float = s[0] + rot
		draw_arc(c, ring, mid - PI / 4 + 0.02, mid + PI / 4 - 0.02, 32, s[1], 10.0, true)
	draw_arc(c, r - 22, 0, TAU, 128, Color(1, 0.62, 0.23, 0.55), 1.0, true)
	var dashes := 90
	for i in dashes:
		var a0 := _spin + TAU * i / dashes
		draw_arc(c, r - 30, a0, a0 + TAU / dashes * 0.5, 3, Color(1, 1, 1, 0.12), 1.0, true)
	var well := r - 36
	var steps := 10
	for i in steps:
		var k := 1.0 - float(i) / steps
		var col := Color("121417").lerp(Color("08090a"), clampf(k / 0.75, 0.0, 1.0))
		draw_circle(c + Vector2(0, -well * 0.2 * (1.0 - k)), well * k, col)
	var bh := well * 2 * 0.74
	var s := floorf(bh / H)
	var origin := c - Vector2(W * s, H * s) / 2.0
	var dot := Color(1, 1, 1, 0.07 * 0.55)
	for y in H:
		for x in W:
			draw_rect(Rect2(origin + Vector2(x * s + s / 2 - 1, y * s + s / 2 - 1), Vector2(2, 2)), dot)
	var app: Node = console.app
	for y in H:
		for x in W:
			if _grid.size() == H and _grid[y][x] != 0:
				app.draw_block(self, Rect2(origin + Vector2(x, y) * s, Vector2(s, s)), _grid[y][x], 0.55)
	if not _piece.is_empty():
		for cell in _piece.cells:
			var py: int = _piece.y + cell[1]
			if py >= 0:
				app.draw_block(self, Rect2(origin + Vector2(_piece.x + cell[0], py) * s, Vector2(s, s)), _piece.k, 0.55)
	_side_fade(c, well, -1)
	_side_fade(c, well, 1)
	_tri(Vector2(d * 0.09 + 7, d * 0.47 + 8), deg_to_rad(-80))
	_tri(Vector2(d * 0.92 - 7, d * 0.40 + 8), deg_to_rad(95))
	_pill(Vector2(d * 0.04, d * 0.13))
	_caption()


func _side_fade(c: Vector2, r: float, side: int) -> void:
	var edge := Color(0.031, 0.035, 0.039, 0.9)
	var clear := Color(edge, 0.0)
	var inner := c.x + side * r * (1.0 - 2.0 * 0.28)
	var pts := PackedVector2Array()
	var cols := PackedColorArray()
	var h := sqrt(maxf(0.0, r * r - pow(inner - c.x, 2)))
	pts.append(Vector2(inner, c.y - h))
	cols.append(clear)
	var n := 24
	var a0 := asin(h / r)
	for i in n + 1:
		var t := -a0 + 2 * a0 * i / n
		var p := Vector2(c.x + side * r * cos(t), c.y + r * sin(t))
		if side < 0:
			p = Vector2(c.x - r * cos(t), c.y - r * sin(t))
		pts.append(p)
		cols.append(edge.lerp(clear, clampf(absf(p.x - (c.x + side * r)) / (r * 2 * 0.28), 0.0, 1.0)))
	pts.append(Vector2(inner, c.y + h))
	cols.append(clear)
	if side < 0:
		pts.reverse()
		cols.reverse()
	draw_polygon(pts, cols)


func _tri(at: Vector2, angle: float) -> void:
	var pts := PackedVector2Array([Vector2(0, -8), Vector2(7, 8), Vector2(-7, 8)])
	var out := PackedVector2Array()
	for p in pts:
		out.append(at + p.rotated(angle))
	draw_colored_polygon(out, Style.YELLOW)


func _pill(at: Vector2) -> void:
	var runs := int(record.get("runs", 0))
	var last: String = record.get("last", "")
	var runs_text := ("%d RUN%s" % [runs, "" if runs == 1 else "S"]) if runs > 0 else "NO RUNS YET"
	var value := last if last != "" else "—"
	var w := 16 + Style.text_width("LAST", 12, Style.MONO, 600, 0.1) + 12 + Style.text_width(value, 22, Style.MONO, 700) + 12 \
		+ Style.text_width(runs_text, 12, Style.MONO, 600, 0.1) + 16
	var r := Rect2(at, Vector2(w, 36))
	draw_rect(r, Color(0.078, 0.086, 0.098, 0.92))
	draw_rect(Rect2(r.position + Vector2(0.5, 0.5), r.size - Vector2(1, 1)), Style.INK_LINE, false, 1.0)
	draw_rect(Rect2(r.position, Vector2(3, r.size.y)), Style.YELLOW)
	var y := r.position.y + 25
	var x := r.position.x + 16
	Style.text(self, Vector2(x, y), "LAST", 12, READOUT_COLOR, Style.MONO, 600, 0.1)
	x += Style.text_width("LAST", 12, Style.MONO, 600, 0.1) + 12
	Style.text(self, Vector2(x, y + 2), value, 22, Color.WHITE, Style.MONO, 700)
	x += Style.text_width(value, 22, Style.MONO, 700) + 12
	Style.text(self, Vector2(x, y), runs_text, 12, READOUT_COLOR, Style.MONO, 600, 0.1)


const READOUT_COLOR := Color("9a9da4")


func _caption() -> void:
	if mode.is_empty():
		return
	var d := size.x
	var fs := roundi(d * 0.1)
	var name := str(mode.name).to_upper()
	var sub: String = mode.sub
	var width := d * 0.7
	var left := (d - width) / 2.0
	var f := Style.font(Style.SANS, 500)
	var sub_h := f.get_multiline_string_size(sub, HORIZONTAL_ALIGNMENT_CENTER, width, 14).y
	var bottom := d * 0.77
	var sub_top := bottom - sub_h
	var name_base := sub_top - 8 - fs * 0.12
	for o in [Vector2(0, 3), Vector2(0, 1)]:
		Style.text(self, Vector2(left, name_base) + o, name, fs, Color(0, 0, 0, 0.55), Style.DISPLAY, 700, 0.04, HORIZONTAL_ALIGNMENT_CENTER, width)
	Style.text(self, Vector2(left, name_base), name, fs, Color("e9e8e3"), Style.DISPLAY, 700, 0.04, HORIZONTAL_ALIGNMENT_CENTER, width)
	var asc := f.get_ascent(14)
	draw_multiline_string(f, Vector2(left, sub_top + asc + 1), sub, HORIZONTAL_ALIGNMENT_CENTER, width, 14, -1, Color(0, 0, 0, 0.7))
	draw_multiline_string(f, Vector2(left, sub_top + asc), sub, HORIZONTAL_ALIGNMENT_CENTER, width, 14, -1, Color("c9cad0"))
