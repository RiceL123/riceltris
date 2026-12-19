class_name Pages
extends CanvasLayer
## Everything over the game: the menu and its pages (see console.gd), and the search box.

const RANDOMIZERS := ["7-bag", "14-bag", "Random"]
const TABS := ["play", "lan", "replays", "scoring", "settings", "about"]
const TAB_LABELS := {"play": "Play", "lan": "LAN", "replays": "Replays", "scoring": "Scoring", "settings": "Settings", "about": "About"}
const SETTING_TABS := [["Handling", "handling"], ["Controls", "controls"], ["Cold Clear", "bot"], ["Sound", "sound"], ["Appearance", "skin"]]
## The menu and its pages in the order the shoulder buttons go through them.
const SCENE_ORDER := ["", "handling", "controls", "skin", "sound", "replays", "scoring", "bot", "about", "lan"]

var app: Node
var current := "play"
var settings_tab := 0
## Whether the settings were opened from a game, which leaving them goes back to. Another page of the menu drops that.
var settings_from_game := false
var capture_action := ""
var capture_kind := "key"
## The mode and the button last used on the menu, and the item last selected on each of its pages.
var home_selected := -1
var home_spot := -1
var picked := {}
## The map being drawn for a room. It follows the room's own until it is painted on.
var map_draft := ""
var rules_error := ""

var _root: Control
## Under the menu while it shows settings opened from a game: the game, blurred a little and dimmed.
var _veil: ColorRect
var _console: Console
var _map_seen := ""
var _search: SearchBox


func _init(owner_app: Node) -> void:
	app = owner_app
	layer = 10


func _ready() -> void:
	var theme := Style.theme()
	_root = Control.new()
	_root.theme = theme
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(_root)
	_veil = ColorRect.new()
	_veil.set_anchors_preset(Control.PRESET_FULL_RECT)
	_veil.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_veil.material = ShaderMaterial.new()
	(_veil.material as ShaderMaterial).shader = preload("res://ui/veil.gdshader")
	_veil.visible = false
	_root.add_child(_veil)
	_search = SearchBox.new(app)
	_search.theme = theme
	add_child(_search)


func search_open() -> bool:
	return _search.visible


func open_search() -> void:
	_search.open()


func close_search() -> void:
	_search.close()


## Whether the controllers move about in here, and not a piece.
func steering() -> bool:
	if capture_action != "":
		return false
	if search_open():
		return true
	return is_open() and _console != null and _console.steering()


## A direction of a controller, `again` while it is held. Only while `steering()`.
func steer(way: Vector2, again: bool) -> void:
	if search_open():
		_search.steer(int(way.y))
	elif is_open():
		_console.steer(way, again)


## Goes to the setting marked `spot` on the page that was just opened.
func spotlight(spot: String) -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	if not _console:
		return
	if spot == "name":
		_console.focus_name()
	else:
		_console.reveal(spot)


func is_open() -> bool:
	return _root.visible


## Whether the menu is open over a game, which then waits behind it, still to be seen: settings opened from one, or any
## page while there is a game to go back to.
func over_game() -> bool:
	return is_open() and (settings_from_game or app.has_game_to_resume())


## A game against the clock goes on behind the menu and can end there: the veil goes with it.
func _process(_dt: float) -> void:
	if _veil and _veil.visible != over_game():
		_sync_over_game()


## Shows the game behind the menu, or hides it, as `over_game()` now says.
func _sync_over_game() -> void:
	_veil.visible = over_game()
	if _console:
		_console.queue_redraw()
	app.queue_redraw()


func open(page := "") -> void:
	if page != "":
		current = page
	_root.visible = true
	if _console == null:
		var wrap := ScrollContainer.new()
		wrap.set_anchors_preset(Control.PRESET_FULL_RECT)
		wrap.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
		wrap.follow_focus = true
		_console = Console.new(app, self)
		_console.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_console.size_flags_vertical = Control.SIZE_EXPAND_FILL
		wrap.add_child(_console)
		_root.add_child(wrap)
	show_page(current)
	_sync_over_game()


func close() -> void:
	capture_action = ""
	settings_from_game = false
	_root.visible = false
	if _console:
		_console.get_parent().queue_free()
		_console = null
	_sync_over_game()


func show_page(page: String) -> void:
	capture_action = ""
	if settings_from_game and page != "settings":
		settings_from_game = false
		app.left_settings()
		_sync_over_game()
	current = page
	if _console:
		_console.turn_to(scene_key())


## The page the menu shows, as scenes.gd names it, or "" for the menu itself.
func scene_key() -> String:
	if current == "play":
		return ""
	return SETTING_TABS[settings_tab][1] if current == "settings" else current


func open_scene(key: String) -> void:
	var at := SETTING_TABS.find_custom(func(t: Array) -> bool: return t[1] == key)
	if at >= 0:
		settings_tab = at
	show_page("settings" if at >= 0 else ("play" if key == "" else key))


func cycle_tab(d: int) -> void:
	var n := SCENE_ORDER.size()
	open_scene(SCENE_ORDER[(SCENE_ORDER.find(scene_key()) + d + n) % n])


func back() -> void:
	if capture_action != "":
		capture("", capture_kind)
	elif _console and _console.step_back():
		return
	elif settings_from_game and current == "settings":
		app.resume()
	elif current != "play":
		show_page("play")
	elif app.has_game_to_resume():
		app.resume()


func refresh(page: String) -> void:
	if _console and current == page:
		_console.reload()


func handle_console_key(e: InputEventKey) -> bool:
	return _console != null and _console.handle_key(e)


## Waits for the key, button or shortcut that is to do `action`, or stops waiting when that is "".
func capture(action: String, kind: String) -> void:
	capture_action = action
	capture_kind = kind
	if _console:
		_console.reload()


func rebuild() -> void:
	if _console:
		_console.reload(true)


static func chip(text: String, key: String, on_press: Callable, lit := false) -> Button:
	var b := Button.new()
	b.focus_mode = Control.FOCUS_ALL
	for st in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
		b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
	var label := text.to_upper()
	# In the light theme a chip is a paper pill, its words as written and its key on a black cap: `fit` sizes it to
	# whichever, again when the theme changes.
	var fit := func() -> void:
		var w := 10 + Style.text_width(label, 13, Style.DISPLAY, 600, 0.1) + (8 + Style.text_width(key.to_upper(), 10, Style.MONO, 600) + 8 if key != "" else 0.0) + 8
		if Style.light:
			w = 14 + Style.text_width(text, 13, Style.SANS, 600) + (6 + Style.text_width(key, 10, Style.MONO, 600) + 14 + 7 if key != "" else 14.0)
		b.custom_minimum_size = Vector2(w, 27)
	fit.call()
	b.set_meta("fit", fit)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.draw.connect(func() -> void:
		var hot := lit or b.is_hovered() or b.has_focus()
		var r := Rect2(Vector2.ZERO, b.size)
		if Style.light:
			Style.rounded(b, r, Style.YELLOW if hot else Style.panel(), r.size.y / 2.0)
			Style.text(b, Vector2(14, b.size.y / 2.0 + Style.baseline(13, Style.SANS, 600)), text, 13, Style.INK if hot else Color.BLACK,
				Style.SANS, 600)
			if key != "":
				var cw := Style.text_width(key, 10, Style.MONO, 600) + 14
				var cr := Rect2(b.size.x - 7 - cw, 5, cw, b.size.y - 10)
				Style.rounded(b, cr, Color.BLACK, cr.size.y / 2.0)
				Style.text(b, Vector2(cr.position.x, b.size.y / 2.0 + Style.baseline(10, Style.MONO, 600)), key, 10,
					Style.YELLOW if hot else Color.WHITE, Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, cw)
			return
		b.draw_rect(r, Style.YELLOW if hot else Style.PANEL)
		b.draw_rect(Rect2(0.5, 0.5, r.size.x - 1, r.size.y - 1), Style.YELLOW if hot else Color("2c2f35"), false, 1.0)
		var y := b.size.y / 2.0 + Style.baseline(13, Style.DISPLAY, 600)
		Style.text(b, Vector2(10, y), label, 13, Style.INK if hot else Color("a5a7ae"), Style.DISPLAY, 600, 0.1)
		if key != "":
			var kw := Style.text_width(key.to_upper(), 10, Style.MONO, 600) + 8
			var kr := Rect2(b.size.x - 8 - kw, 6, kw, b.size.y - 12)
			b.draw_rect(kr, Style.INK if hot else Color("24262b"))
			Style.text(b, Vector2(kr.position.x, b.size.y / 2.0 + Style.baseline(10, Style.MONO, 600)), key.to_upper(), 10,
				Style.YELLOW if hot else Color("d9d8d2"), Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, kw))
	b.pressed.connect(on_press)
	return b


func _input(event: InputEvent) -> void:
	if capture_action == "":
		return
	if event is InputEventKey and event.pressed and event.physical_keycode == KEY_ESCAPE:
		capture("", capture_kind)
		get_viewport().set_input_as_handled()
		return
	if capture_kind == "chord":
		var chord: InputEventKey = app.chord_of(event)
		if chord == null:
			return
		app.bind_shortcut(capture_action, chord)
	else:
		var b: InputEvent = app.bindable(event)
		if b == null or app.is_pad(b) != (capture_kind == "pad"):
			return
		app.bind(capture_action, b)
	capture("", capture_kind)
	get_viewport().set_input_as_handled()


## The rules of the room, or of the next one hosted here.
func room_rules() -> Dictionary:
	var r: Dictionary = app.game.net_rules()
	if r.map != _map_seen:
		_map_seen = r.map
		map_draft = r.map
	return r


func change_rule(key: String, value: Variant) -> void:
	if key == "map":
		map_draft = value
	rules_error = app.game.net_set_rules({key: value})
	rebuild()
