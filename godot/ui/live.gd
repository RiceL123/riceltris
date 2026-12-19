class_name LiveBoard
extends Control
## A board that runs on its own: one to play in the menu, the bot playing, or a replay.

const GHOST := 0x40
const FLASH_TIME := 0.18
const SIDE := 4.4

var app: Node
var kind := "zen"
var text := ""
## Only the board, without HOLD and NEXT beside it.
var bare := false
var game := RiceltrisGame.new()
## Whether a "zen" board takes keys. It stands still until it does.
var playing := false:
	set(on):
		playing = on
		_held = {}
		game.release_all()
		queue_redraw()
## Draws the input display under HOLD while the setting is on, as the game does beside its board.
var hud := false
var _held := {}
var _pressed_at := {}
var _set: Array = []
var _params := {}
var _shown: Array = []
var _stats := {}
var _bytes := PackedByteArray()
var _flashes: Array = []
var _done_at := -1.0
var _worker: JavaScriptObject
var _worker_cb: JavaScriptObject


func _init(owner_app: Node, board_kind: String, replay_text := "") -> void:
	app = owner_app
	kind = board_kind
	text = replay_text
	clip_contents = true
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	resized.connect(queue_redraw)
	_sync_config()
	restart()


func _exit_tree() -> void:
	if _worker:
		_worker.terminate()
		_worker = null


func restart() -> void:
	var start := Time.get_ticks_usec() ^ randi()
	_flashes = []
	match kind:
		"replay":
			game.start_replay(text)
		"bot":
			game.reset(start, RiceltrisGame.MODE_VERSUS, 0)
			_start_worker()
		_:
			game.reset(start, RiceltrisGame.MODE_ZEN, 0)
			_paint_stack()
	_bytes = _read_board()


func _read_board() -> PackedByteArray:
	return game.get_bot_board_bytes() if kind == "bot" else game.get_board_bytes()


func _paint_stack() -> void:
	var rng := RandomNumberGenerator.new()
	rng.randomize()
	var grid := Attract.build_stack(rng)
	var top := RiceltrisGame.BOARD_HEIGHT - Attract.H
	for y in Attract.H:
		for x in Attract.W:
			var k := grid[y * Attract.W + x]
			if k != 0:
				game.paint(x, top + y, k)


func _start_worker() -> void:
	if _worker or RiceltrisGame.net_native():
		return
	_worker = JavaScriptBridge.create_object("Worker", "cc-worker.js")
	_worker_cb = JavaScriptBridge.create_callback(func(args: Array) -> void: game.bot_deliver(str(args[0].data)))
	_worker.onmessage = _worker_cb


func _sync_config() -> void:
	var c: Dictionary = app.cfg
	var now := [c.das, c.arr, c.sdf, c.randomizer, c.bot_turn_based, c.bot_pps, c.bot_think]
	if now == _set and app.bot_params == _params:
		return
	var redeal: bool = kind == "zen" and not _set.is_empty() and _set[3] != now[3]
	_set = now
	_params = app.bot_params.duplicate()
	game.set_handling(c.das, c.arr, c.sdf)
	game.set_countdown(false)
	game.set_randomizer(int(c.randomizer))
	if redeal:
		restart()
	if kind == "bot":
		game.reset_bot_params()
		for key in app.bot_params:
			game.set_bot_param(key, app.bot_params[key])
		game.set_bot_speed(false, c.bot_pps)
		game.set_bot_think(c.bot_think)
		game.set_bot_solo(true)


func _process(dt: float) -> void:
	if not is_visible_in_tree():
		return
	_sync_config()
	if kind != "zen" or playing:
		game.tick(minf(dt, 0.1))
	if _worker:
		for msg in game.bot_take_messages():
			_worker.postMessage(msg)
	var now := Time.get_ticks_msec() / 1000.0
	var heard := {}
	var mine: Array = game.pop_bot_events() if kind == "bot" else game.pop_events()
	var _drained: Array = game.pop_events() if kind == "bot" else game.pop_bot_events()
	for ev in mine:
		if playing and ev.has("cue") and not heard.has(ev.cue + str(ev.variant)):
			heard[ev.cue + str(ev.variant)] = true
			app.play_cue(ev.cue, ev.variant)
		if ev.type == "lines_cleared":
			_flashes.append([ev.rows, now])
	_stats = game.get_bot_stats() if kind == "bot" else game.get_stats()
	if kind == "replay" and game.replay_info().get("finished", false):
		if _done_at < 0.0:
			_done_at = now
		elif now - _done_at > 2.5:
			_done_at = -1.0
			restart()
	elif kind == "zen" and str(_stats.get("state", "")) in ["top_out", "finished"]:
		restart()
	_flashes = _flashes.filter(func(f: Array) -> bool: return now - f[1] < FLASH_TIME)
	_bytes = _read_board()
	var shown := [_bytes, _stats.get("can_hold", true), _stats.get("hold", 0), _stats.get("next", null), now if not _flashes.is_empty() else 0.0,
		app.skin_tex, app.skin_style, app.skin_colors, _lit_keys(now) if _hud_on() else null]
	if shown != _shown:
		_shown = shown
		queue_redraw()


## Plays one event, if it is one of the game's keys. A stick sends many for one push, and one for both its ends.
func key(e: InputEvent) -> bool:
	var ours := false
	for a: String in app.ACTION_ORDER:
		if not e.is_action(a):
			continue
		ours = true
		var down := e.is_action_pressed(a)
		if down == bool(_held.get(a, false)) or not (down or e.is_action_released(a)):
			continue
		_held[a] = down
		if down:
			_pressed_at[a] = Time.get_ticks_msec() / 1000.0
		if a != "restart":
			game.push_input(app.ACTION_IDS[a], down, 1)
		elif down:
			restart()
	return ours


func _hud_on() -> bool:
	return hud and not bare and bool(app.cfg.input_hud)


func _lit_keys(now: float) -> Array:
	var lit := []
	for row: Array in app.OVERLAY_LAYOUT:
		for action: String in row:
			lit.append(bool(_held.get(action, false)) or now - float(_pressed_at.get(action, -10.0)) < app.OVERLAY_FLASH)
	return lit


## The keys you press, two rows of four under the hold box.
func _draw_keys(x: float, y: float, w: float, cell: float) -> void:
	var gap := maxf(1.0, roundf(cell * 0.12))
	var kw := (w - gap * 3.0) / 4.0
	var kh := roundf(minf(kw * 0.8, cell * 1.3))
	var lit := _lit_keys(Time.get_ticks_msec() / 1000.0)
	var n := 0
	for r in app.OVERLAY_LAYOUT.size():
		for i in app.OVERLAY_LAYOUT[r].size():
			var action: String = app.OVERLAY_LAYOUT[r][i]
			var on: bool = lit[n]
			n += 1
			var rect := Rect2(x + i * (kw + gap), y + r * (kh + gap), kw, kh)
			draw_rect(rect, InputDiagram.ACTION_COLORS[action] if on else Color("24262b"))
			if not on:
				draw_rect(Rect2(rect.position.x, rect.end.y - 2, rect.size.x, 2), Color("33363d"))
			var g := minf(rect.size.x, rect.size.y) * 0.8
			Icons.action(self, action, Rect2(rect.get_center() - Vector2(g, g) / 2.0, Vector2(g, g)), Style.BG if on else Color("7e818a"))


func tally() -> String:
	var n := int(_stats.get("pieces", 0))
	return "%.2f PPS · %s" % [float(_stats.get("pps", 0.0)), "1 PIECE" if n == 1 else "%d PIECES" % n]


func _block(r: Rect2, k: int, ghost: bool) -> void:
	Blocks.draw(self, r, k, app.skin_style, app.skin_colors, ghost, false, app.skin_tex, app.skin_src)


func _draw() -> void:
	var w := RiceltrisGame.BOARD_WIDTH
	var h := RiceltrisGame.BOARD_HEIGHT
	var above := RiceltrisGame.SHOWN_ABOVE
	var sides := 0.0 if bare else SIDE * 2.0
	var rim := 0.0 if bare else 3.0
	var cell := minf(size.x / (w + sides), (size.y - rim * 2.0) / h)
	var x0 := floorf((size.x - cell * w) / 2.0)
	var y0 := floorf(size.y - rim - h * cell)
	var fy := y0 + above * cell
	var panel := Rect2(x0, y0, w * cell, h * cell)
	if not bare:
		draw_rect(panel, Style.FIELD)
		draw_rect(Rect2(x0, y0, w * cell, above * cell), Color(1, 1, 1, 0.03))
	for i in range(above * w, mini(_bytes.size(), w * h)):
		if _bytes[i] == 0:
			draw_rect(Rect2(x0 + (i % w) * cell + cell / 2 - 1, y0 + floori(i / float(w)) * cell + cell / 2 - 1, 2, 2), Color(1, 1, 1, 0.07))
	for i in _bytes.size():
		var c := _bytes[i]
		if c == 0:
			continue
		var r := Rect2(x0 + (i % w) * cell, y0 + floori(i / float(w)) * cell, cell, cell)
		_block(r, 8 if c == RiceltrisGame.CELL_BOMB else c & 0x0f, c != RiceltrisGame.CELL_BOMB and c & GHOST != 0)
	var now := Time.get_ticks_msec() / 1000.0
	for f in _flashes:
		var t: float = now - f[1]
		if t < FLASH_TIME:
			var k := 1.0 - t / FLASH_TIME
			for row in f[0]:
				draw_rect(Rect2(x0, y0 + int(row) * cell, w * cell, cell), Color(1, 1, 1, k * k))
	if bare:
		return
	var edge := Style.YELLOW if playing else Color("4a4d55")
	draw_rect(Rect2(x0, fy, w * cell, 1), Color(1, 1, 1, 0.12))
	draw_rect(panel.grow(1.0), edge, false, 2.0)
	draw_rect(Rect2(x0 - 2, panel.end.y, w * cell + 4, 3), Style.YELLOW if playing or kind == "bot" else Style.TEXT)
	var m := cell * 0.62
	if _stats.get("can_hold", true):
		_mini(Vector2(x0 - 8.0 - m * 4.0, fy), m, int(_stats.get("hold", 0)), "HOLD")
	if _hud_on():
		var end := x0 - 8.0
		var kw := minf(cell * 7.0, end - 4.0)
		_draw_keys(end - kw, fy + 14.0 + m * 3.0, kw, cell)
	var next: PackedByteArray = _stats.get("next", PackedByteArray())
	for i in mini(next.size(), 5):
		_mini(Vector2(x0 + w * cell + 8.0, fy + i * m * 3.4), m, next[i], "NEXT" if i == 0 else "")


func _mini(pos: Vector2, m: float, k: int, label: String) -> void:
	var y := pos.y
	if label != "":
		Style.text(self, Vector2(pos.x, y + 9), label, 9, Style.DIM, Style.MONO, 600, 0.14)
		y += 14
	if k <= 0:
		return
	var cells := RiceltrisGame.piece_cells(k)
	for i in range(0, cells.size(), 2):
		_block(Rect2(Vector2(pos.x + cells[i] * m, y + cells[i + 1] * m), Vector2(m, m)), k, false)
