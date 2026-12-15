class_name Attract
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

var app: Node
var _grid: Array = []
var _piece: Dictionary = {}
var _garbage := 0
var _timer := Timer.new()
var _rng := RandomNumberGenerator.new()
var skin := {}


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
	_grid = []
	for y in H:
		var row := []
		row.resize(W)
		row.fill(0)
		if y >= H - _garbage:
			var hole := _rng.randi() % W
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
	return full * 8 - holes * 6 - height * 0.4 + _rng.randf() * 1.5


func _spawn() -> void:
	var k := _rng.randi() % 7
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
	queue_redraw()


func _draw() -> void:
	var s := size.y / H
	var dot := Color(1, 1, 1, 0.07)
	for y in H:
		for x in W:
			draw_rect(Rect2(Vector2(x * s + s / 2 - 1, y * s + s / 2 - 1), Vector2(2, 2)), dot)
	for y in H:
		for x in W:
			if _grid.size() == H and _grid[y][x] != 0:
				_block(Rect2(Vector2(x, y) * s, Vector2(s, s)), _grid[y][x])
	if not _piece.is_empty():
		for cell in _piece.cells:
			var py: int = _piece.y + cell[1]
			if py >= 0:
				_block(Rect2(Vector2(_piece.x + cell[0], py) * s, Vector2(s, s)), _piece.k)


func _block(r: Rect2, k: int) -> void:
	if skin.is_empty():
		app.draw_block(self, r, k)
	else:
		Blocks.draw(self, r, k, skin.style, skin.colors, false, false, skin.tex, skin.src)
