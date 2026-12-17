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


## One rotation of a piece, with what dropping it onto a stack asks about.
class Turn:
	var cells: Array[Vector2i] = []
	## The lowest and the highest cell of each column.
	var feet: Array[Vector2i] = []
	var heads: Array[Vector2i] = []
	## How many cells each row holds.
	var rows := PackedInt32Array([0, 0, 0, 0])
	var width := 0


static var _turns: Array[Turn] = []

var app: Node
## Rows of W cells from the top; empty until the board is first shown.
var _grid := PackedInt32Array()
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
	set_process(false)
	_sync_timer()


## Starts over with a new stack on `garbage` rows, built when it is next drawn.
func deal(garbage: int) -> void:
	_garbage = garbage
	skin = {}
	_grid = PackedInt32Array()
	_piece = {}
	_flash = []
	_sync_timer()
	queue_redraw()


func _sync_timer() -> void:
	if not _timer.is_inside_tree():
		return
	if is_visible_in_tree():
		_timer.start()
	else:
		_timer.stop()


func _reset() -> void:
	_grid = build_stack(_rng, _garbage)
	_queue = []
	_hold = _take()
	_flash = []
	_spawn()


## The first filled row of every column, H for an empty one.
static func _tops(g: PackedInt32Array) -> PackedInt32Array:
	var tops := PackedInt32Array()
	for x in W:
		var y := 0
		while y < H and g[y * W + x] == 0:
			y += 1
		tops.append(y)
	return tops


## The row a piece comes to rest on when dropped at column `x`, negative when it does not fit.
static func _drop(tops: PackedInt32Array, t: Turn, x: int) -> int:
	var y := H
	for c in t.feet:
		y = mini(y, tops[x + c.x] - 1 - c.y)
	return y


func _spawn() -> void:
	var k := _take()
	if _rng.randf() < 0.2:
		var held := _hold
		_hold = k
		k = held
	var tops := _tops(_grid)
	var filled := PackedInt32Array()
	filled.resize(H)
	var holes := 0
	var height := 0
	for x in W:
		height += H - tops[x]
		for y in range(tops[x], H):
			if _grid[y * W + x] == 0:
				holes += 1
			else:
				filled[y] += 1
	var best: Turn = null
	var best_x := 0
	var best_y := 0
	var best_score := -INF
	for rot in 4:
		var t := _turn(k, rot)
		for x in W - t.width + 1:
			var y := _drop(tops, t, x)
			if y < 0:
				continue
			var gaps := holes
			var tall := height
			var full := 0
			for c in t.feet:
				gaps += tops[x + c.x] - 1 - y - c.y
			for c in t.heads:
				tall += tops[x + c.x] - y - c.y
			for r in 4:
				if t.rows[r] > 0 and filled[y + r] + t.rows[r] == W:
					full += 1
			var score := full * 8 - gaps * 6 - tall * 0.4 + _rng.randf() * 1.5
			if score > best_score:
				best = t
				best_x = x
				best_y = y
				best_score = score
	if best == null:
		_reset()
		return
	_piece = {"k": k + 1, "cells": best.cells, "x": best_x, "y": -1, "target": best_y}


func _step() -> void:
	if _grid.is_empty():
		_reset()
	if _piece.is_empty():
		return
	if _piece.y < _piece.target:
		_piece.y += 1
	else:
		for c: Vector2i in _piece.cells:
			var gy: int = _piece.y + c.y
			if gy >= 0:
				_grid[gy * W + _piece.x + c.x] = _piece.k
		var kept := PackedInt32Array()
		_flash = []
		for y in H:
			var row := _grid.slice(y * W, (y + 1) * W)
			if row.has(0):
				kept.append_array(row)
			else:
				_flash.append(y)
		_flash_at = Time.get_ticks_msec() / 1000.0
		if not _flash.is_empty():
			_grid = PackedInt32Array()
			_grid.resize(_flash.size() * W)
			_grid.append_array(kept)
			set_process(true)
		if _grid.slice(7 * W, 8 * W).count(0) < W:
			_reset()
		else:
			_spawn()
	queue_redraw()


func _draw() -> void:
	if _grid.is_empty():
		_reset()
	var s := size.y / H
	var bx := side
	var dot := Color(1, 1, 1, 0.07)
	for y in H:
		for x in W:
			draw_rect(Rect2(Vector2(bx + x * s + s / 2 - 1, y * s + s / 2 - 1), Vector2(2, 2)), dot)
	for y in H:
		for x in W:
			var k := _grid[y * W + x]
			if k != 0:
				_block(Rect2(Vector2(bx + x * s, y * s), Vector2(s, s)), k)
	if not _piece.is_empty():
		for cell: Vector2i in _piece.cells:
			_block(Rect2(Vector2(bx + (_piece.x + cell.x) * s, (_piece.target + cell.y) * s), Vector2(s, s)), _piece.k, true)
		for cell: Vector2i in _piece.cells:
			var py: int = _piece.y + cell.y
			if py >= 0:
				_block(Rect2(Vector2(bx + (_piece.x + cell.x) * s, py * s), Vector2(s, s)), _piece.k)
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


static func _turn(k: int, rot: int) -> Turn:
	if _turns.is_empty():
		for shape: Array in SHAPES:
			var cells: Array[Vector2i] = []
			for c: Array in shape:
				cells.append(Vector2i(c[0], c[1]))
			for _r in 4:
				_turns.append(_measured(cells))
				var turned: Array[Vector2i] = []
				for c in cells:
					turned.append(Vector2i(2 - c.y, c.x))
				cells = turned
	return _turns[k * 4 + rot]


static func _measured(cells: Array[Vector2i]) -> Turn:
	var t := Turn.new()
	var low := cells[0]
	for c in cells:
		low = low.min(c)
	for c in cells:
		var p := c - low
		t.cells.append(p)
		t.rows[p.y] += 1
		t.width = maxi(t.width, p.x + 1)
		if not cells.has(c + Vector2i.DOWN):
			t.feet.append(p)
		if not cells.has(c + Vector2i.UP):
			t.heads.append(p)
	return t


## A mid-game stack: two bags of real pieces dropped beside an open well on the right, with a hole or two.
static func build_stack(rng: RandomNumberGenerator, garbage := 0) -> PackedInt32Array:
	var g := PackedInt32Array()
	g.resize(W * H)
	for y in range(H - garbage, H):
		var hole := rng.randi() % W
		for x in W:
			g[y * W + x] = 0 if x == hole else 8
	var order: Array[int] = []
	for _bag in 2:
		var bag: Array[int] = [0, 1, 2, 3, 4, 5, 6]
		bag.shuffle()
		order.append_array(bag)
	for k in order:
		var tops := _tops(g)
		var best: Turn = null
		var best_x := 0
		var best_y := 0
		var best_score := -INF
		for rot in 4:
			var t := _turn(k, rot)
			for x in W - t.width:
				var y := _drop(tops, t, x)
				if y < 0:
					continue
				var low := 0
				for c in t.cells:
					low += y + c.y
				var gaps := 0
				for c in t.feet:
					if y + c.y + 1 < tops[x + c.x]:
						gaps += 1
				var score := low - gaps * 3.0 + rng.randf() * 6.0
				if score > best_score:
					best = t
					best_x = x
					best_y = y
					best_score = score
		if best == null:
			break
		for c in best.cells:
			g[(best_y + c.y) * W + best_x + c.x] = k + 1
	return g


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
	for c in _turn(k - 1, 0).cells:
		_block(Rect2(pos + Vector2(c.x * m, y - pos.y + c.y * m), Vector2(m, m)), k)


## Runs only while cleared rows flash.
func _process(_dt: float) -> void:
	if Time.get_ticks_msec() / 1000.0 - _flash_at < FLASH_TIME + 0.05:
		queue_redraw()
	else:
		set_process(false)
