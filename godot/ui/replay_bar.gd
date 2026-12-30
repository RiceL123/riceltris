class_name ReplayBar
extends HBoxContainer
## The buttons under a replay. They do what the replay's keys do, and never take the focus, so the keys go on working
## whatever was clicked.

const GAP := 8
const BUTTON := Vector2(38, 34)
const SPEED_W := 48.0
## The groups of buttons: an icon, what it does, its key, and what the app runs for it. The speed goes between the two
## that change it.
const GROUPS := [
	[["restart", "Restart", "R", "restart"], ["back5", "Back 5 s", "←", "back"], ["pause", "Pause", "Space", "pause"],
		["forward5", "Forward 5 s", "→", "forward"]],
	[["slower", "Slower", "↓", "slower"], ["speed"], ["faster", "Faster", "↑", "faster"]],
	[["controls", "Practice from here", "Z", "practice"], ["exit", "Exit", "Esc", "exit"]],
]

var app: Node
var _speed: Control
var _pause: Button
var _info := {}


func _init(owner_app: Node) -> void:
	app = owner_app
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	theme = Style.theme()
	add_theme_constant_override("separation", GAP)
	for group: Array in GROUPS:
		var row := HBoxContainer.new()
		row.mouse_filter = Control.MOUSE_FILTER_STOP
		row.add_theme_constant_override("separation", 0)
		row.draw.connect(_draw_group.bind(row))
		add_child(row)
		for spec: Array in group:
			if spec[0] == "speed":
				_speed = Control.new()
				_speed.mouse_filter = Control.MOUSE_FILTER_IGNORE
				_speed.custom_minimum_size = Vector2(SPEED_W, BUTTON.y)
				_speed.draw.connect(_draw_speed)
				row.add_child(_speed)
			else:
				row.add_child(_button(spec))


## Shows how the replay stands, as game.replay_info() has it.
func follow(info: Dictionary) -> void:
	var speed: float = info.get("speed", 1.0)
	var now := {"still": info.get("paused", false) or info.get("finished", false), "finished": info.get("finished", false), "speed": speed}
	if now == _info:
		return
	_info = now
	_name(_pause, ("Watch again" if now.finished else "Play") if now.still else "Pause", "Space")
	_pause.queue_redraw()
	_speed.queue_redraw()


## Draws it again in the theme now chosen.
func restyle() -> void:
	for row in get_children():
		(row as CanvasItem).queue_redraw()
		for c in row.get_children():
			(c as CanvasItem).queue_redraw()


func _button(spec: Array) -> Button:
	var b := Button.new()
	b.focus_mode = Control.FOCUS_NONE
	b.custom_minimum_size = BUTTON
	for st in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
		b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
	_name(b, spec[1], spec[2])
	if spec[0] == "pause":
		_pause = b
	b.draw.connect(_draw_button.bind(b, spec[0]))
	match spec[3]:
		"practice": b.pressed.connect(func() -> void: app.practice())
		"exit": b.pressed.connect(func() -> void: app.exit_replay())
		_: b.pressed.connect(func() -> void: app.replay_control(spec[3]))
	return b


func _name(b: Button, what: String, key: String) -> void:
	b.tooltip_text = "%s (%s)" % [what, key]
	# Godot before 4.5 has no names for screen readers.
	if "accessibility_name" in b:
		b.set("accessibility_name", b.tooltip_text)


func _draw_group(row: Control) -> void:
	var r := Rect2(Vector2.ZERO, row.size)
	if Style.light:
		Style.rounded(row, r, Style.panel(), r.size.y / 2.0)
		return
	row.draw_rect(r, Style.PANEL)
	row.draw_rect(r.grow(0.5), Color("2c2f35"), false, 1.0)


func _draw_button(b: Button, icon: String) -> void:
	var r := Rect2(Vector2.ZERO, b.size)
	var hot := b.is_hovered()
	var main := icon == "pause"
	var col := Color.BLACK if Style.light else Color("a5a7ae")
	if hot or main:
		var bg := Style.YELLOW_HI if hot and main else Style.YELLOW
		col = Style.INK
		if b.is_pressed():
			bg = Style.fg()
			col = Color.WHITE if Style.light else Style.INK
		if Style.light:
			Style.rounded(b, r, bg, r.size.y / 2.0)
		else:
			b.draw_rect(r, bg)
	if main and _info.get("still", false):
		icon = "play"
	Icons.line(b, icon, Rect2(r.get_center() - Vector2(11, 11), Vector2(22, 22)), col)


func _draw_speed() -> void:
	var family := Style.SANS if Style.light else Style.MONO
	var weight := 600 if Style.light else 700
	Style.text(_speed, Vector2(0, _speed.size.y / 2.0 + Style.baseline(14, family, weight)), "%s×" % str(_info.get("speed", 1.0)).trim_suffix(".0"), 14,
		Color.BLACK if Style.light else Style.YELLOW, family, weight, 0.0, HORIZONTAL_ALIGNMENT_CENTER, _speed.size.x)
