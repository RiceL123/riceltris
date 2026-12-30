extends CanvasLayer
## The volume, for everything that changes it: the Sound page, the button on the menu, and the wheel. Turned over the
## button or its slider, or anywhere with Alt held, the wheel moves it a step at a time. Over everything else here is
## the note that shows it for a moment where the slider isn't open.

signal changed

const Light := preload("res://ui/light.gd")
const STEP := 5.0
## How far a trackpad scrolls for one step, in the units of a pan.
const PAN := 2.0
## It is kept once it has been left alone for this long, and what it was then is what mute goes back to.
const KEEP_S := 0.4
const NOTE_S := 1.2
## The sound it is tried with, no more often than this.
const CUE_MS := 70

## Whether the menu's slider is open.
var sliding := false:
	set(on):
		sliding = on
		if on:
			_note.visible = false
var app: Node
## The volume of a new install, for a mute that has nothing else to go back to.
var _default := 0.0
var _turn := 0.0
var _cued := 0
var _keep_timer := Timer.new()
var _note_timer := Timer.new()
var _note := Control.new()


func _init(owner_app: Node) -> void:
	app = owner_app
	_default = app.cfg.volume
	layer = 20


func _ready() -> void:
	for t: Timer in [_keep_timer, _note_timer]:
		t.one_shot = true
		add_child(t)
	_keep_timer.wait_time = KEEP_S
	_keep_timer.timeout.connect(_keep)
	_note_timer.wait_time = NOTE_S
	_note_timer.timeout.connect(func() -> void: _note.visible = false)
	_note.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_note.set_anchors_preset(Control.PRESET_CENTER_RIGHT)
	_note.offset_left = -76
	_note.offset_right = -20
	_note.offset_top = -103
	_note.offset_bottom = 103
	_note.visible = false
	_note.draw.connect(_draw_note)
	add_child(_note)
	changed.connect(_note.queue_redraw)


## Closed before it was kept.
func _exit_tree() -> void:
	if not _keep_timer.is_stopped():
		_keep()


func icon() -> String:
	return "muted" if app.cfg.volume <= 0 else ("quiet" if app.cfg.volume < 50 else "sound")


func change(v: float) -> void:
	if v == app.cfg.volume:
		return
	app.cfg.volume = v
	_keep_timer.start()
	changed.emit()
	# A game makes sounds of its own.
	var now := Time.get_ticks_msec()
	if app.pages.is_open() and now - _cued >= CUE_MS:
		_cued = now
		app.play_cue("rotate", 0)


func _keep() -> void:
	_keep_timer.stop()
	if app.cfg.volume > 0:
		app.cfg.volume_unmuted = app.cfg.volume
	app.save_settings()


func step(d: int) -> void:
	change(clampf(snappedf(app.cfg.volume + d * STEP, STEP), 0.0, 100.0))


func toggle() -> void:
	if app.cfg.volume > 0:
		app.cfg.volume_unmuted = app.cfg.volume
		change(0.0)
	else:
		change(app.cfg.volume_unmuted if app.cfg.volume_unmuted > 0 else _default)


static func is_scroll(e: InputEvent) -> bool:
	return e is InputEventPanGesture or (e is InputEventMouseButton and e.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN,
		MOUSE_BUTTON_WHEEL_LEFT, MOUSE_BUTTON_WHEEL_RIGHT])


## A turn of the wheel or a scroll of the trackpad, up for louder. A wheel does a step for each notch.
func turn(e: InputEvent) -> void:
	var d := 0.0
	if e is InputEventPanGesture:
		d = -e.delta.y / PAN
	elif e.pressed and e.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
		d = (e.factor if e.factor > 0.0 else 1.0) * (1.0 if e.button_index == MOUSE_BUTTON_WHEEL_UP else -1.0)
	if d == 0.0:
		return
	if d * _turn < 0.0:
		_turn = 0.0
	_turn += clampf(d, -1.0, 1.0)
	# Thirds and tenths of a step add up to a little less than one.
	var steps := int(_turn + signf(d) * 1e-4)
	_turn -= steps
	if steps != 0:
		step(steps)
	if not sliding:
		_note.visible = true
		_note_timer.start()


## Before the menu, the search and the game, so what is under the mouse doesn't scroll.
func _input(e: InputEvent) -> void:
	if is_scroll(e) and e.alt_pressed and not e.ctrl_pressed:
		turn(e)
		get_viewport().set_input_as_handled()


func _draw_note() -> void:
	var r := Rect2(Vector2.ZERO, _note.size)
	Fader.plate(_note, r, false)
	Icons.line(_note, icon(), Rect2(r.size.x / 2.0 - 14, 12, 28, 28), Color.BLACK if Style.light else Color.WHITE, 1.4)
	Fader.bar(_note, Rect2(r.size.x / 2.0 - 3, 50, 6, 120), app.cfg.volume / 100.0, false)
	Fader.number(_note, r.size.x, 188.0, app.cfg.volume)


## The slider under the menu's button, a child of it: it turns with the button's plane. Its keys come from the console.
class Fader extends Control:
	const SIZE := Vector2(52, 182)
	const PLATE := Rect2(0, 10, 52, 172)
	const TRACK := Rect2(23, 30, 6, 120)
	## The menu turns to what is pointed at, which slides the button up from under the mouse: a press just below the
	## button is still for it, as on the website.
	const BUTTONS := 24.0

	var volume: CanvasLayer
	var dragging := false

	func _init(owner_volume: CanvasLayer) -> void:
		volume = owner_volume
		size = SIZE
		focus_mode = Control.FOCUS_ALL
		mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		visible = false
		volume.changed.connect(queue_redraw)
		for sig: Signal in [focus_entered, focus_exited]:
			sig.connect(queue_redraw)

	func _gui_input(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
			dragging = e.pressed and e.position.y >= BUTTONS
			if dragging:
				_at(e.position.y)
			elif e.pressed:
				volume.toggle()
		elif e is InputEventMouseMotion:
			if dragging:
				_at(e.position.y)
		elif e.is_action_pressed("ui_accept"):
			if not e.is_echo():
				volume.toggle()
		elif e.is_action_pressed("ui_cancel"):
			(get_parent() as Control).grab_focus()
		elif not (e is InputEventScreenTouch or e is InputEventScreenDrag):
			return
		accept_event()

	func _at(y: float) -> void:
		volume.change(snappedf(clampf((TRACK.end.y - y) / TRACK.size.y, 0.0, 1.0) * 100.0, STEP))

	func _draw() -> void:
		plate(self, PLATE, has_focus())
		bar(self, TRACK, volume.app.cfg.volume / 100.0, true)
		number(self, SIZE.x, 168.0, volume.app.cfg.volume)

	## What the note and the slider are drawn on: a dark plate, or in the light theme a paper capsule.
	static func plate(ci: CanvasItem, r: Rect2, lit: bool) -> void:
		if Style.light:
			var pts := Light.rounded(r, r.size.x / 2.0)
			Light.fill(ci, pts, Color.WHITE if lit else Light.PAPER)
			Light.outline(ci, pts, Light.INK, 3.0 if lit else 2.0)
			return
		ci.draw_rect(r, Color("16191c"))
		ci.draw_rect(r.grow(-0.5), Style.YELLOW if lit else Color("56595f"), false, 1.0)

	## The track `r`, filled to `t` of its height from the bottom, with its knob if it has one.
	static func bar(ci: CanvasItem, r: Rect2, t: float, knob: bool) -> void:
		var y := lerpf(r.end.y, r.position.y, t)
		var full := Rect2(r.position.x, y, r.size.x, r.end.y - y)
		if Style.light:
			Light.fill(ci, Light.rounded(r, 3.0), Light.ASH)
			if t > 0.0:
				Light.fill(ci, Light.rounded(full, minf(3.0, full.size.y / 2.0)), Light.INK)
			if knob:
				Light.disc(ci, Vector2(r.get_center().x, y), 14.0, Light.INK)
				Light.disc(ci, Vector2(r.get_center().x, y), 12.0, Light.ACCENT)
			return
		ci.draw_rect(r, Color("4a4e56"))
		ci.draw_rect(full, Style.YELLOW)
		if knob:
			ci.draw_rect(Rect2(r.get_center().x - 13, y - 6, 26, 12), Style.YELLOW)

	static func number(ci: CanvasItem, w: float, cy: float, v: float) -> void:
		var family := Style.DISPLAY if Style.light else Style.MONO
		var weight := 700 if Style.light else 600
		Style.text(ci, Vector2(0, cy + Style.baseline(13, family, weight)), str(int(v)), 13, Color.BLACK if Style.light else Color.WHITE, family, weight, 0.0,
			HORIZONTAL_ALIGNMENT_CENTER, w)
