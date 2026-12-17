extends Control
## A room's map, painted with the tools of a Zen board. As text a map is its rows from the top down, joined with
## "|", without the empty ones over it: see maps.rs. A `fixed` one is only there to be looked at.

signal changed(text: String)
## Esc was pressed. Without anyone listening the key goes on to whatever is behind.
signal left

const W := 10
## The tallest map the game takes.
const ROWS := 16
const TILES := ".IJLOSTZ#"
const GARBAGE := 8
const NOTE_H := 26.0
const FULL := "A full row can't stay: leave a gap in it."

var app: Node
var fixed := false
var _grid := PackedInt32Array()
var _text := ""
## Where the keyboard paints, and the cell that is lit: the pointer's, or that one while this has the focus.
var _at := Vector2i(4, ROWS - 1)
var _lit := Vector2i(-1, -1)
## What the stroke under way paints, and the last cell it reached.
var _stroke := -1
var _from := Vector2i.ZERO
var _brushes: Array = []


func _init(owner_app: Node, text := "", is_fixed := false) -> void:
	app = owner_app
	fixed = is_fixed
	focus_mode = Control.FOCUS_NONE if fixed else Control.FOCUS_ALL
	mouse_filter = Control.MOUSE_FILTER_IGNORE if fixed else Control.MOUSE_FILTER_STOP
	mouse_default_cursor_shape = Control.CURSOR_CROSS
	load_map(text)
	focus_entered.connect(_light)
	focus_exited.connect(_light)
	mouse_exited.connect(_light)
	resized.connect(queue_redraw)


func load_map(text: String) -> void:
	if text == _text and not _grid.is_empty():
		return
	_text = text
	_grid = grid_of(text)
	queue_redraw()


static func grid_of(text: String) -> PackedInt32Array:
	var rows: Array[String] = []
	for line in text.replace("/", "|").replace("\n", "|").replace("\r", "").split("|"):
		if line.strip_edges() != "":
			rows.append(line.to_upper())
	var grid := PackedInt32Array()
	grid.resize(W * ROWS)
	for i in mini(rows.size(), ROWS):
		var row := rows[rows.size() - 1 - i]
		for x in mini(row.length(), W):
			grid[(ROWS - 1 - i) * W + x] = GARBAGE if row[x] in "XG" else maxi(0, TILES.find(row[x]))
	return grid


static func text_of(grid: PackedInt32Array) -> String:
	var rows := PackedStringArray()
	for y in ROWS:
		var row := ""
		for x in W:
			row += TILES[grid[y * W + x]]
		if not rows.is_empty() or row != ".".repeat(W):
			rows.append(row)
	return "|".join(rows)


static func _is_full(grid: PackedInt32Array, y: int) -> bool:
	return not grid.slice(y * W, (y + 1) * W).has(0)


## Whether some row of the map has no gap: the game doesn't take one.
static func has_full_row(text: String) -> bool:
	var grid := grid_of(text)
	for y in ROWS:
		if _is_full(grid, y):
			return true
	return false


func _light() -> void:
	_lit = _at if has_focus() else Vector2i(-1, -1)
	queue_redraw()


func _cell() -> float:
	return maxf(4.0, floorf((size.y - NOTE_H) / ROWS))


func _brush_cell() -> float:
	return clampf((size.y - NOTE_H - 30.0) / app.BRUSHES.size() - 4.0, 12.0, app.BRUSH_CELL)


func _board() -> Rect2:
	var c := _cell()
	var across := c * W + (0.0 if fixed else 22.0 + _brush_cell() + 12.0)
	return Rect2(Vector2(maxf(1.0, (size.x - across) / 2.0), 1.0).floor(), Vector2(W, ROWS) * c)


func _cell_at(p: Vector2) -> Vector2i:
	return Vector2i(((p - _board().position) / _cell()).floor())


## Everything from one cell to the other, so a fast stroke leaves no gaps.
func _paint(from: Vector2i, to: Vector2i, k: int) -> void:
	var n := maxi(1, maxi(absi(to.x - from.x), absi(to.y - from.y)))
	for i in n + 1:
		var c := Vector2i(Vector2(from).lerp(Vector2(to), float(i) / n).round())
		if c.x >= 0 and c.x < W and c.y >= 0 and c.y < ROWS:
			_grid[c.y * W + c.x] = k
	var text := text_of(_grid)
	if text == _text:
		return
	_text = text
	queue_redraw()
	changed.emit(text)


func _pick_brush(k: int) -> void:
	app.brush = k
	queue_redraw()


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseButton:
		_mouse_button(e as InputEventMouseButton)
	elif e is InputEventMouseMotion:
		var to := _cell_at((e as InputEventMouseMotion).position)
		if to != _lit:
			_lit = to
			queue_redraw()
		if _stroke >= 0:
			_paint(_from, to, _stroke)
			_from = to
	elif e is InputEventKey and e.is_pressed():
		_key(e as InputEventKey)
	elif e is InputEventJoypadButton and e.is_pressed():
		_act(e)
	elif e is InputEventJoypadMotion:
		accept_event()


func _mouse_button(e: InputEventMouseButton) -> void:
	if not e.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT]:
		return
	accept_event()
	if not e.pressed:
		_stroke = -1
		return
	for b: Array in _brushes:
		if (b[1] as Rect2).has_point(e.position):
			_pick_brush(b[0])
			return
	var c := _cell_at(e.position)
	if c.x < 0 or c.x >= W or c.y < 0 or c.y >= ROWS:
		return
	_at = c
	grab_focus()
	_stroke = 0 if e.button_index == MOUSE_BUTTON_RIGHT else app.brush
	_from = c
	_paint(c, c, _stroke)


func _key(e: InputEventKey) -> void:
	if e.ctrl_pressed or e.alt_pressed or e.meta_pressed:
		return
	if e.unicode >= KEY_0 and e.unicode <= KEY_8:
		_pick_brush(int(e.unicode) - KEY_0)
		accept_event()
	elif e.keycode in [KEY_BACKSPACE, KEY_DELETE]:
		_paint(_at, _at, 0)
		accept_event()
	else:
		_act(e)


## Moves the cursor, from the keys or a controller.
func step(way: Vector2i) -> void:
	_at = (_at + way).clamp(Vector2i.ZERO, Vector2i(W - 1, ROWS - 1))
	_light()


## What the arrows, the accept and the cancel of a keyboard or a controller do.
func _act(e: InputEvent) -> void:
	for pair: Array in [["ui_left", Vector2i.LEFT], ["ui_right", Vector2i.RIGHT], ["ui_up", Vector2i.UP], ["ui_down", Vector2i.DOWN]]:
		if e.is_action_pressed(pair[0], true):
			step(pair[1])
			accept_event()
			return
	if e.is_action_pressed("ui_accept"):
		_paint(_at, _at, app.brush)
		accept_event()
	elif e.is_action_pressed("ui_cancel") and not left.get_connections().is_empty():
		accept_event()
		left.emit()


func _draw() -> void:
	var s := _cell()
	var r := _board()
	draw_rect(r, Color(0.02, 0.022, 0.027, 0.9))
	draw_rect(r.grow(0.5), Style.YELLOW if has_focus() else Color("4a4d55"), false, 1.0)
	for y in ROWS:
		for x in W:
			var k := _grid[y * W + x]
			var p := r.position + Vector2(x, y) * s
			if k == 0:
				draw_rect(Rect2(p + Vector2(s, s) / 2.0 - Vector2.ONE, Vector2(2, 2)), Color(1, 1, 1, 0.14))
			else:
				app.draw_block(self, Rect2(p, Vector2(s, s)), k)
	if fixed:
		return
	var full := false
	for y in ROWS:
		if _is_full(_grid, y):
			full = true
			draw_rect(Rect2(r.position + Vector2(1, y * s + 1), Vector2(r.size.x - 2, s - 2)), Style.BAD, false, 2.0)
	if _lit.x >= 0 and _lit.x < W and _lit.y >= 0 and _lit.y < ROWS:
		draw_rect(Rect2(r.position + Vector2(_lit) * s, Vector2(s, s)).grow(-1.0), Style.YELLOW, false, 2.0)
	var bc := _brush_cell()
	var panel := Rect2(r.end.x + 22.0, r.position.y, bc + 12.0, 30.0 + app.BRUSHES.size() * (bc + 4.0) - 4.0)
	_brushes = []
	for i in app.BRUSHES.size():
		_brushes.append([app.BRUSHES[i], Rect2(panel.position + Vector2(6, 24 + i * (bc + 4.0)), Vector2(bc, bc))])
	app.draw_brushes(self, panel, _brushes, app.brush, [])
	if full:
		Style.text(self, Vector2(0, r.end.y + 18.0), FULL, 12, Style.BAD, Style.SANS, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, size.x)
