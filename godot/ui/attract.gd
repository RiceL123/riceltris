class_name Attract
extends Control

const W := 10
const H := 20
const FLASH_TIME := 0.2
const SHAPES := [
	[[0, 1], [1, 1], [2, 1], [3, 1]],
	[[0, 0], [0, 1], [1, 1], [2, 1]],
	[[2, 0], [0, 1], [1, 1], [2, 1]],
	[[0, 0], [1, 0], [0, 1], [1, 1]],
	[[1, 0], [2, 0], [0, 1], [1, 1]],
	[[1, 0], [0, 1], [1, 1], [2, 1]],
	[[0, 0], [1, 0], [1, 1], [2, 1]],
]

var app: Node
var _grid: Array = []
var _piece: Dictionary = {}
var _garbage := 0
var _timer := Timer.new()
var _rng := RandomNumberGenerator.new()
var skin := {}
var side := 0.0
var _queue: Array[int] = []
var _hold := 0
var _flash: Array = []
var _flash_at := 0.0


func _init(owner_app: Node, garbage := 0) -> void:
	app = owner_app
	_garbage = garbage
	_rng.randomize()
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


func _enter_tree() -> void:
	_reset()


func _reset() -> void:
	_grid = build_stack(_rng, _garbage)
	_queue = []
	_hold = _take()
	_flash = []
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
	return full * 8 - holes * 6 - height * 0.4 + _rng.randf() * 1.5


func _spawn() -> void:
	var k := _take()
	if _rng.randf() < 0.2:
		var held := _hold
		_hold = k
		k = held
	var best: Dictionary = {}
	for rot in 4:
		var cells := _cells(k, rot)
		var max_x := 0
		for c in cells:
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
	_piece = {"k": k + 1, "cells": best.cells, "x": best.x, "y": -1, "target": best.y}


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
		_flash = []
		for y in H:
			if (_grid[y] as Array).has(0):
				kept.append(_grid[y])
			else:
				_flash.append(y)
		_flash_at = Time.get_ticks_msec() / 1000.0
		while kept.size() < H:
			var empty := []
			empty.resize(W)
			empty.fill(0)
			kept.push_front(empty)
		_grid = kept
		if (_grid[7] as Array).any(func(v: int) -> bool: return v != 0):
			_reset()
		else:
			_spawn()
	queue_redraw()


func _draw() -> void:
	var s := size.y / H
	var bx := side
	var dot := Color(1, 1, 1, 0.07)
	for y in H:
		for x in W:
			draw_rect(Rect2(Vector2(bx + x * s + s / 2 - 1, y * s + s / 2 - 1), Vector2(2, 2)), dot)
	for y in H:
		for x in W:
			if _grid.size() == H and _grid[y][x] != 0:
				_block(Rect2(Vector2(bx + x * s, y * s), Vector2(s, s)), _grid[y][x])
	if not _piece.is_empty():
		for cell in _piece.cells:
			_block(Rect2(Vector2(bx + (_piece.x + cell[0]) * s, (_piece.target + cell[1]) * s), Vector2(s, s)), _piece.k, true)
		for cell in _piece.cells:
			var py: int = _piece.y + cell[1]
			if py >= 0:
				_block(Rect2(Vector2(bx + (_piece.x + cell[0]) * s, py * s), Vector2(s, s)), _piece.k)
	var t := Time.get_ticks_msec() / 1000.0 - _flash_at
	if t < FLASH_TIME:
		var a := 1.0 - t / FLASH_TIME
		for y in _flash:
			draw_rect(Rect2(bx, int(y) * s, W * s, s), Color(1, 1, 1, a * a))
	if side >= s * 2.4:
		var m := minf(s * 0.7, (side - 8.0) / 4.0)
		_mini(Vector2(side - 6.0 - m * 4.0, s * 0.5), m, _hold + 1, "HOLD")
		for i in 4:
			_mini(Vector2(bx + W * s + 6.0, s * 0.5 + i * m * 3.6), m, _queue[i] + 1 if i < _queue.size() else 0, "NEXT" if i == 0 else "")


func _block(r: Rect2, k: int, ghost := false) -> void:
	if skin.is_empty():
		Blocks.draw(self, r, k, app.skin_style, app.skin_colors, ghost, false, app.skin_tex, app.skin_src)
	else:
		Blocks.draw(self, r, k, skin.style, skin.colors, ghost, false, skin.tex, skin.src)


static func _cells(k: int, rot: int) -> Array:
	var cells: Array = SHAPES[k].duplicate(true)
	for _r in rot:
		var turned: Array = []
		for c in cells:
			turned.append([2 - c[1], c[0]])
		cells = turned
	var min_x := 99
	var min_y := 99
	for c in cells:
		min_x = mini(min_x, c[0])
		min_y = mini(min_y, c[1])
	for c in cells:
		c[0] -= min_x
		c[1] -= min_y
	return cells


static func _grid_fits(g: Array, cells: Array, x: int, y: int) -> bool:
	for c in cells:
		var gx: int = x + c[0]
		var gy: int = y + c[1]
		if gx < 0 or gx >= W - 1 or gy >= H or (gy >= 0 and g[gy][gx] != 0):
			return false
	return true


## A mid-game stack: two bags of real pieces dropped beside an open well on the right, with a hole or two.
static func build_stack(rng: RandomNumberGenerator, garbage := 0) -> Array:
	var g: Array = []
	for y in H:
		var row := []
		row.resize(W)
		row.fill(0)
		if y >= H - garbage:
			var hole := rng.randi() % W
			for x in W:
				row[x] = 0 if x == hole else 8
		g.append(row)
	var order: Array[int] = []
	for _bag in 2:
		var bag: Array[int] = [0, 1, 2, 3, 4, 5, 6]
		bag.shuffle()
		order.append_array(bag)
	for k in order:
		var best: Array = []
		var best_score := -INF
		for rot in 4:
			var cells := _cells(k, rot)
			for x in W:
				if not _grid_fits(g, cells, x, 0):
					continue
				var y := 0
				while _grid_fits(g, cells, x, y + 1):
					y += 1
				var low := 0
				for c in cells:
					low += y + c[1]
				var score := low * 1.0 - _covered(g, cells, x, y) * 3.0 + rng.randf() * 6.0
				if score > best_score:
					best_score = score
					best = [cells, x, y]
		if best.is_empty():
			break
		for c in best[0]:
			g[best[2] + c[1]][best[1] + c[0]] = k + 1
	return g


static func _covered(g: Array, cells: Array, x: int, y: int) -> int:
	var n := 0
	for c in cells:
		var gx: int = x + c[0]
		var below: int = y + c[1] + 1
		var blocked := false
		for other in cells:
			if other[0] == c[0] and other[1] == c[1] + 1:
				blocked = true
		if not blocked and below < H and g[below][gx] == 0:
			n += 1
	return n


func _take() -> int:
	if _queue.size() < 8:
		var bag: Array[int] = [0, 1, 2, 3, 4, 5, 6]
		bag.shuffle()
		_queue.append_array(bag)
	return _queue.pop_front()


func _mini(pos: Vector2, m: float, k: int, label: String) -> void:
	var y := pos.y
	if label != "":
		Style.text(self, Vector2(pos.x, y + 9), label, 9, Color(1, 1, 1, 0.45), Style.MONO, 600, 0.14)
		y += 14
	if k <= 0:
		return
	for c in _cells(k - 1, 0):
		_block(Rect2(pos + Vector2(c[0] * m, y - pos.y + c[1] * m), Vector2(m, m)), k)


func _process(_dt: float) -> void:
	if Time.get_ticks_msec() / 1000.0 - _flash_at < FLASH_TIME + 0.05:
		queue_redraw()
