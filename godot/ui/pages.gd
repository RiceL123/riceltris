class_name Pages
extends CanvasLayer
## Everything over the game: the menu and its pages (see console.gd), the panel beside the board, and the search box.

const Painter := preload("res://ui/painter.gd")
const RANDOMIZERS := ["7-bag", "14-bag", "Random"]
const TABS := ["play", "lan", "replays", "scoring", "settings", "about"]
const TAB_LABELS := {"play": "Play", "lan": "LAN", "replays": "Replays", "scoring": "Scoring", "settings": "Settings", "about": "About"}
const SETTING_TABS := [["Handling", "handling"], ["Controls", "controls"], ["Cold Clear", "bot"], ["Sound", "sound"], ["Skin", "skin"]]
const DRAWER_TABS := [["Handling", "handling"], ["Controls", "controls"], ["Sound", "sound"], ["Skin", "skin"]]
## The menu and its pages in the order the shoulder buttons go through them.
const SCENE_ORDER := ["", "handling", "controls", "skin", "sound", "replays", "scoring", "bot", "about", "lan"]
const DRAWER_MAX := 420.0

var app: Node
var current := "play"
var settings_tab := 0
var drawer_tab := 0
var drawer_open := false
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
var _console: Console
var _map_seen := ""
var _drawer: Control
var _drawer_scroll: ScrollContainer
var _drawer_body: VBoxContainer
var _drawer_tabs: HBoxContainer
var _drawer_live: Label
var _bind_buttons := {}
var _diagrams: Array = []
var _legend: Array = []
var _search: SearchBox
var _close_slot: HBoxContainer


func _init(owner_app: Node) -> void:
	app = owner_app
	layer = 10


func _ready() -> void:
	var theme := Style.theme()
	_root = Control.new()
	_root.theme = theme
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(_root)
	_build_drawer(theme)
	_search = SearchBox.new(app)
	_search.theme = theme
	add_child(_search)
	refresh_keys()
	get_viewport().size_changed.connect(_on_resize)
	_on_resize()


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
	if is_open():
		return _console != null and _console.steering()
	return drawer_open


## A direction of a controller, `again` while it is held. Only while `steering()`.
func steer(way: Vector2, again: bool) -> void:
	if search_open():
		_search.steer(int(way.y))
	elif is_open():
		_console.steer(way, again)
	elif again:
		# The engine takes the first press itself. A value that is held goes on by itself too.
		var f := get_viewport().gui_get_focus_owner()
		if f == null or (f is Stepper and way.x != 0.0):
			return
		var side := SIDE_LEFT if way.x < 0.0 else SIDE_RIGHT if way.x > 0.0 else SIDE_TOP if way.y < 0.0 else SIDE_BOTTOM
		var next := f.find_valid_focus_neighbor(side)
		if next != null:
			next.grab_focus()


## The button that shows a shortcut, after it changed.
func refresh_keys() -> void:
	for c in _close_slot.get_children():
		_close_slot.remove_child(c)
		c.queue_free()
	_close_slot.add_child(chip("Close", "" if app.touch_on else app.shortcut_text("settings"), app.close_drawer))


## Goes to the setting marked `spot` on the page or panel that was just opened.
func spotlight(spot: String) -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	if _console:
		if spot == "name":
			_console.focus_name()
		else:
			_console.reveal(spot)
		return
	for c in _drawer_body.find_children("*", "Container", true, false):
		if c.get_meta("find", "") != spot:
			continue
		var glow := ColorRect.new()
		glow.color = Color(Style.YELLOW, 0.5)
		glow.mouse_filter = Control.MOUSE_FILTER_IGNORE
		c.add_child(glow)
		c.move_child(glow, 0)
		var fade := glow.create_tween()
		fade.tween_interval(0.9)
		fade.tween_property(glow, "color:a", 0.0, 0.7)
		fade.tween_callback(glow.queue_free)
		var stops := c.find_children("*", "Control", true, false).filter(func(f: Control) -> bool: return f.focus_mode == Control.FOCUS_ALL)
		var chosen := stops.filter(func(f: Control) -> bool: return f is Button and f.button_pressed)
		if not stops.is_empty():
			(chosen[0] if not chosen.is_empty() else stops[0]).grab_focus()
		_drawer_scroll.ensure_control_visible(c)
		return


static func found(c: Control, spot: String) -> Control:
	c.set_meta("find", spot)
	return c


func _on_resize() -> void:
	_drawer.offset_left = -drawer_width()
	if drawer_open:
		rebuild()


func drawer_width() -> float:
	var vp := get_viewport().get_visible_rect().size.x
	return vp if vp < 720 else minf(DRAWER_MAX, vp * 0.44)


func is_open() -> bool:
	return _root.visible


func open(page := "") -> void:
	close_drawer()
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


func close() -> void:
	capture_action = ""
	_root.visible = false
	if _console:
		_console.get_parent().queue_free()
		_console = null


func show_page(page: String) -> void:
	capture_action = ""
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
	_refresh_binds()


func _stops(scope: Control) -> Array:
	return scope.find_children("*", "Control", true, false).filter(func(c: Control) -> bool:
		return c.focus_mode != Control.FOCUS_NONE and c.is_inside_tree() and not c.is_queued_for_deletion())


func _focus_index(scope: Control) -> int:
	return _stops(scope).find(get_viewport().gui_get_focus_owner())


func _restore_focus(scope: Control, index: int) -> void:
	var stops := _stops(scope)
	if index >= 0 and index < stops.size():
		stops[index].grab_focus()


func rebuild() -> void:
	if drawer_open:
		_build_drawer_body()
	elif _console:
		_console.reload(true)


func _reset_state() -> void:
	_bind_buttons = {}
	_diagrams = []
	_legend = []


func _build_drawer(theme: Theme) -> void:
	_drawer = Control.new()
	_drawer.theme = theme
	_drawer.visible = false
	_drawer.anchor_left = 1.0
	_drawer.anchor_right = 1.0
	_drawer.anchor_bottom = 1.0
	_drawer.offset_right = 0
	add_child(_drawer)
	var bg := Control.new()
	bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	bg.draw.connect(func() -> void:
		Style.paper(bg, Rect2(Vector2.ZERO, bg.size), 24)
		bg.draw_rect(Rect2(0, 0, 4, bg.size.y), Style.YELLOW))
	_drawer.add_child(bg)
	var column := VBoxContainer.new()
	column.set_anchors_preset(Control.PRESET_FULL_RECT)
	column.offset_left = 4
	column.add_theme_constant_override("separation", 0)
	_drawer.add_child(column)
	var head := PanelContainer.new()
	head.add_theme_stylebox_override("panel", Style.box(Style.INK, Style.INK, 0, Vector2(18, 12)))
	var hrow := HBoxContainer.new()
	hrow.add_theme_constant_override("separation", 10)
	head.add_child(hrow)
	var title := Style.label("SETTINGS", 22, Style.ON_INK, Style.DISPLAY, 700, 0.1)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hrow.add_child(title)
	_drawer_live = Style.label("GAME PAUSED", 10, Style.YELLOW, Style.MONO, 500, 0.14)
	_drawer_live.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	hrow.add_child(_drawer_live)
	_close_slot = HBoxContainer.new()
	_close_slot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	hrow.add_child(_close_slot)
	column.add_child(head)
	var tabs_margin := MarginContainer.new()
	for side in ["left", "right"]:
		tabs_margin.add_theme_constant_override("margin_" + side, 18)
	tabs_margin.add_theme_constant_override("margin_top", 14)
	_drawer_tabs = HBoxContainer.new()
	_drawer_tabs.add_theme_constant_override("separation", 0)
	tabs_margin.add_child(_drawer_tabs)
	column.add_child(tabs_margin)
	_drawer_scroll = ScrollContainer.new()
	_drawer_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_drawer_scroll.follow_focus = true
	_drawer_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(_drawer_scroll)
	var m := MarginContainer.new()
	m.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for side in ["left", "right"]:
		m.add_theme_constant_override("margin_" + side, 18)
	m.add_theme_constant_override("margin_top", 18)
	m.add_theme_constant_override("margin_bottom", 30)
	_drawer_scroll.add_child(m)
	_drawer_body = VBoxContainer.new()
	_drawer_body.add_theme_constant_override("separation", 18)
	m.add_child(_drawer_body)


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


func open_drawer() -> void:
	if drawer_open:
		return
	drawer_open = true
	_drawer.offset_left = -drawer_width()
	_drawer.visible = true
	_build_drawer_body()
	_drawer_scroll.scroll_vertical = 0
	focus_drawer()


func close_drawer() -> void:
	if not drawer_open:
		return
	capture_action = ""
	drawer_open = false
	_drawer.visible = false
	var f := get_viewport().gui_get_focus_owner()
	if f and _drawer.is_ancestor_of(f):
		f.release_focus()
	for c in _drawer_body.get_children():
		c.queue_free()
	_reset_state()


func set_drawer_live(paused: bool) -> void:
	_drawer_live.text = "GAME PAUSED" if paused else "LIVE · GAME RUNNING"


func focus_drawer() -> bool:
	if not drawer_open:
		return false
	var f := get_viewport().gui_get_focus_owner()
	if f and _drawer.is_ancestor_of(f):
		return false
	for c in _drawer_tabs.get_children():
		if (c as Button).button_pressed:
			(c as Button).grab_focus()
			return true
	return false


func _drawer_tab_list() -> Array:
	return DRAWER_TABS + [["Room", "room"]] if app.net.get("active", false) else DRAWER_TABS


func cycle_drawer_tab(d: int) -> void:
	var n := _drawer_tab_list().size()
	drawer_tab = (drawer_tab + d + n) % n
	_build_drawer_body()
	_drawer_tabs.get_child(drawer_tab).grab_focus()


func _tab_row(row: HBoxContainer, tabs: Array, selected: int, on_pick: Callable) -> void:
	for c in row.get_children():
		row.remove_child(c)
		c.queue_free()
	var group := ButtonGroup.new()
	for i in tabs.size():
		var b := Button.new()
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = i == selected
		b.focus_mode = Control.FOCUS_ALL
		for st in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
			b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
		var label: String = str(tabs[i][0]).to_upper()
		b.custom_minimum_size = Vector2(Style.text_width(label, 14, Style.DISPLAY, 600, 0.1) + 20.0, 34)
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.draw.connect(func() -> void:
			var on := b.button_pressed
			if on:
				b.draw_rect(Rect2(Vector2.ZERO, b.size), Style.INK)
			var col := Style.YELLOW if on else (Style.INK if b.is_hovered() or b.has_focus() else Style.MUTE)
			var tw := Style.text_width(label, 14, Style.DISPLAY, 600, 0.1)
			var x := (b.size.x - tw) / 2.0
			var y := b.size.y / 2.0 + Style.baseline(14, Style.DISPLAY, 600) + 1
			Style.text(b, Vector2(x, y), label, 14, col, Style.DISPLAY, 600, 0.1)
			if b.has_focus():
				b.draw_rect(Rect2(2, 2, b.size.x - 4, b.size.y - 4), Style.YELLOW if on else Style.INK, false, 1.0))
		b.pressed.connect(func() -> void: on_pick.call(i))
		row.add_child(b)


func _build_drawer_body() -> void:
	var focus := _focus_index(_drawer)
	var scroll := _drawer_scroll.scroll_vertical
	for c in _drawer_body.get_children():
		_drawer_body.remove_child(c)
		c.queue_free()
	_reset_state()
	if not _drawer_tabs.draw.is_connected(_draw_tab_rule):
		_drawer_tabs.draw.connect(_draw_tab_rule)
	var tabs := _drawer_tab_list()
	drawer_tab = mini(drawer_tab, tabs.size() - 1)
	_tab_row(_drawer_tabs, tabs, drawer_tab, func(i: int) -> void:
		drawer_tab = i
		_build_drawer_body()
		_drawer_scroll.scroll_vertical = 0)
	match tabs[drawer_tab][1]:
		"handling": _build_handling(_drawer_body)
		"controls": _build_controls(_drawer_body)
		"sound": _build_sound(_drawer_body)
		"skin": _build_skin(_drawer_body)
		"room": _build_rules(_drawer_body)
	_drawer_scroll.set_deferred("scroll_vertical", scroll)
	_restore_focus.call_deferred(_drawer, focus)


func _draw_tab_rule() -> void:
	_drawer_tabs.draw_rect(Rect2(0, _drawer_tabs.size.y - 2, _drawer_tabs.size.x, 2), Style.INK)


func _stepper(lo: float, hi: float, value: float, step: float, fmt: Callable, on_change: Callable,
		parse: Callable = Stepper.number, cap := INF) -> Stepper:
	var s := Stepper.new()
	s.lo = lo
	s.hi = hi
	s.cap = cap
	s.step = step
	s.fmt = fmt
	s.parse = parse
	s.set_value_no_signal(value)
	s.value_changed.connect(on_change)
	return s


func _build_handling(body: Control) -> void:
	var box := Box.new("Handling")
	var ms := func(v: float) -> String: return "%d ms" % int(v)
	box.body.add_child(found(Kit.row("DAS", _stepper(0, 500, app.cfg.das, 1, ms, func(v: float) -> void: app.set_setting("das", v)),
		"delay before auto-shift"), "das"))
	box.body.add_child(found(Kit.row("ARR", _stepper(0, 100, app.cfg.arr, 1, func(v: float) -> String: return "instant" if v <= 0 else "%d ms" % int(v),
		func(v: float) -> void: app.set_setting("arr", v), Stepper.word_or_number(["instant"], 0.0)), "time per column while shifting"), "arr"))
	var sdf := _stepper(1, app.SDF_INSTANT, app.cfg.sdf, 1, func(v: float) -> String: return "instant" if v >= app.SDF_INSTANT else "%d×" % int(v),
		func(v: float) -> void: app.set_setting("sdf", v), Stepper.word_or_number(["instant", "inf", "∞"], app.SDF_INSTANT), app.SDF_INSTANT)
	sdf.ladder = app.SDF_STEPS
	box.body.add_child(found(Kit.row("SDF", sdf, "soft drop speed"), "sdf"))
	body.add_child(box)
	var order := Box.new("Piece order")
	order.body.add_child(Kit.seg(RANDOMIZERS, int(app.cfg.randomizer), func(i: int) -> void:
		app.set_setting("randomizer", i)
		rebuild()))
	order.body.add_child(Kit.gap(10))
	order.body.add_child(Kit.muted("Applies from the next game."))
	body.add_child(found(order, "order"))


func _build_controls(body: Control) -> void:
	var hud := Box.new("Input display")
	hud.body.add_child(found(Kit.row("Show", Kit.seg(["Off", "On"], 1 if app.cfg.input_hud else 0, func(i: int) -> void:
		app.set_setting("input_hud", i == 1)
		app.queue_redraw()
		rebuild()), "the buttons you press, beside the board in solo play and replays"), "hud"))
	body.add_child(hud)
	var shortcuts := Box.new("Shortcuts")
	var uses := {"search": "jump to any page or setting", "settings": "in a panel beside the board"}
	for id in app.SHORTCUTS:
		var b := _bind_button(id, "chord", "Click, then press the keys together")
		b.custom_minimum_size.x = 150
		shortcuts.body.add_child(found(Kit.row(app.SHORTCUT_LABELS[id], b, uses[id]), "shortcut-" + id))
	body.add_child(shortcuts)
	var keyboard := InputDiagram.new(false)
	var controller := InputDiagram.new(true)
	_diagrams = [keyboard, controller]
	var kb_box := Box.new("Keyboard")
	kb_box.body.add_child(keyboard)
	var pad_box := Box.new("Controller")
	pad_box.body.add_child(controller)
	var legend := HFlowContainer.new()
	legend.add_theme_constant_override("h_separation", 18)
	legend.add_theme_constant_override("v_separation", 6)
	for action in app.ACTION_ORDER:
		var item := HBoxContainer.new()
		item.add_theme_constant_override("separation", 7)
		var sw := ColorRect.new()
		sw.color = InputDiagram.ACTION_COLORS[action]
		sw.custom_minimum_size = Vector2(12, 12)
		sw.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		item.add_child(sw)
		var l := Style.caps(app.ACTION_LABELS[action], 13, Style.INK, 600, 0.08)
		item.add_child(l)
		item.set_meta("action", action)
		item.set_meta("label", l)
		legend.add_child(item)
		_legend.append(item)
	var table := _bindings_table()
	var bindings := Box.new("Bindings")
	bindings.body.add_child(table)
	var reset := Kit.btn("Reset to defaults", func() -> void:
		app.default_bindings()
		app.save_settings()
		_refresh_binds(), "", true)
	var reset_slot := MarginContainer.new()
	reset_slot.add_child(reset)
	bindings.body.add_child(Kit.bar([found(reset_slot, "reset")]))
	for part: Control in [bindings, kb_box, pad_box, legend]:
		body.add_child(part)
	_refresh_binds()


func _bindings_table() -> Control:
	var table := VBoxContainer.new()
	table.add_theme_constant_override("separation", 0)
	var ratios := [0.5, 1.4, 1.0]
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 10)
	var titles := ["Action", "Keyboard", "Controller"]
	for i in ratios.size():
		var l := Style.caps(titles[i], 12, Style.MUTE, 600, 0.14)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		l.size_flags_stretch_ratio = ratios[i]
		head.add_child(l)
	var hm := MarginContainer.new()
	hm.add_theme_constant_override("margin_left", 10)
	hm.add_theme_constant_override("margin_bottom", 6)
	hm.add_child(head)
	hm.draw.connect(func() -> void: hm.draw_rect(Rect2(0, hm.size.y - 1, hm.size.x, 1), Style.INK))
	table.add_child(hm)
	for action in app.ACTION_ORDER:
		var m := MarginContainer.new()
		found(m, "bind-" + action)
		m.add_theme_constant_override("margin_left", 10)
		m.add_theme_constant_override("margin_top", 6)
		m.add_theme_constant_override("margin_bottom", 6)
		m.mouse_filter = Control.MOUSE_FILTER_PASS
		m.tooltip_text = app.ACTION_LABELS[action]
		var last: bool = action == app.ACTION_ORDER[app.ACTION_ORDER.size() - 1]
		m.draw.connect(func() -> void:
			if not last:
				m.draw_rect(Rect2(0, m.size.y - 1, m.size.x, 1), Style.HAIR))
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 10)
		m.add_child(row)
		var name_row := HBoxContainer.new()
		name_row.add_theme_constant_override("separation", 10)
		name_row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name_row.size_flags_stretch_ratio = ratios[0]
		var icon := Control.new()
		icon.custom_minimum_size = Vector2(24, 24)
		icon.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		icon.draw.connect(func() -> void:
			var r := Rect2(Vector2.ZERO, icon.size)
			icon.draw_rect(r, InputDiagram.ACTION_COLORS[action])
			Icons.action(icon, action, r, Style.INK))
		name_row.add_child(icon)
		row.add_child(name_row)
		for k in 2:
			var kind := "key" if k == 0 else "pad"
			var b := _bind_button(action, kind, "Click, then press a %s to add it" % ("key" if kind == "key" else "controller button"))
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			b.size_flags_stretch_ratio = ratios[1 + k]
			for sig in [b.mouse_entered, b.focus_entered]:
				sig.connect(func() -> void: _highlight(action))
			for sig in [b.mouse_exited, b.focus_exited]:
				sig.connect(func() -> void: _highlight(capture_action))
			row.add_child(b)
		m.mouse_entered.connect(func() -> void: _highlight(action))
		m.mouse_exited.connect(func() -> void: _highlight(capture_action))
		table.add_child(m)
	return table


func _bind_button(action: String, kind: String, tip: String) -> Button:
	var b := Button.new()
	b.focus_mode = Control.FOCUS_ALL
	for st in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
		b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
	b.custom_minimum_size.y = 30
	b.tooltip_text = tip
	var caps := HFlowContainer.new()
	caps.add_theme_constant_override("h_separation", 4)
	caps.add_theme_constant_override("v_separation", 4)
	caps.mouse_filter = Control.MOUSE_FILTER_IGNORE
	caps.set_anchors_preset(Control.PRESET_FULL_RECT)
	caps.offset_left = 4
	caps.offset_top = 3
	caps.offset_right = -4
	b.add_child(caps)
	b.set_meta("caps", caps)
	b.draw.connect(func() -> void:
		var listening: bool = capture_action == action and capture_kind == kind
		var r := Rect2(Vector2(0.5, 0.5), b.size - Vector2(1, 1))
		if listening:
			b.draw_rect(r, Style.YELLOW)
			b.draw_rect(r, Style.INK, false, 1.0)
		elif b.is_hovered() or b.has_focus():
			for side in [[r.position, Vector2(r.end.x, r.position.y)], [Vector2(r.position.x, r.end.y), r.end],
					[r.position, Vector2(r.position.x, r.end.y)], [Vector2(r.end.x, r.position.y), r.end]]:
				b.draw_dashed_line(side[0], side[1], Style.INK, 1.0, 3.0))
	b.pressed.connect(func() -> void:
		capture(action, kind))
	_bind_buttons[action + ":" + kind] = b
	return b


func _highlight(action: String) -> void:
	for d in _diagrams:
		if is_instance_valid(d):
			d.set_focus_action(action)
	for item in _legend:
		if is_instance_valid(item):
			var on: bool = action == "" or item.get_meta("action") == action
			(item.get_meta("label") as Label).add_theme_color_override("font_color", Style.INK if on else Style.MUTE)


func _refresh_binds() -> void:
	_highlight("" if capture_kind == "chord" else capture_action)
	for d in _diagrams:
		if is_instance_valid(d):
			d.queue_redraw()
	for key in _bind_buttons:
		var action: String = key.get_slice(":", 0)
		var kind: String = key.get_slice(":", 1)
		var b: Button = _bind_buttons[key]
		var caps: HFlowContainer = b.get_meta("caps")
		for c in caps.get_children():
			caps.remove_child(c)
			c.queue_free()
		if capture_action == action and capture_kind == kind:
			var l := Style.label({"pad": "press a button…", "key": "press a key…", "chord": "press keys…"}[kind], 13, Style.INK, Style.SANS, 600)
			caps.add_child(l)
		else:
			var labels: Array[String] = []
			if kind == "chord":
				labels = app.shortcut_parts(action)
			else:
				for e in InputMap.action_get_events(action):
					if app.is_pad(e) == (kind == "pad"):
						labels.append(app.event_label(e))
			for text in labels:
				caps.add_child(Kit.keycap(text))
			if labels.is_empty():
				caps.add_child(Style.label("—", 14, Style.MUTE))
		b.custom_minimum_size.y = maxf(30, caps.get_combined_minimum_size().y + 6)
		b.queue_redraw()
	if _console:
		_console.reload()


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


func _build_sound(body: Control) -> void:
	var box := Box.new("Sound")
	box.body.add_child(found(Kit.row("Volume", _stepper(0, 100, app.cfg.volume, 5, func(v: float) -> String: return "muted" if v <= 0 else "%d%%" % int(v),
		func(v: float) -> void:
			app.set_setting("volume", v)
			app.play_cue("rotate", 0), Stepper.word_or_number(["muted", "mute", "off"], 0.0), 100.0)), "volume"))
	var voices := Array(RiceltrisGame.sound_voices())
	var pack: String = app.cfg.sound_pack
	var voice_now := -1
	if pack == "":
		voice_now = voices.find("Classic")
	elif pack.begins_with("voice:"):
		voice_now = voices.find(pack.trim_prefix("voice:"))
	box.body.add_child(found(Kit.row("Voice", Kit.seg(voices, voice_now, func(i: int) -> void:
		app.set_setting("sound_pack", "" if voices[i] == "Classic" else "voice:" + voices[i])
		app.load_sound_pack()
		app.play_cue("line_clear", 4)
		rebuild()), "built-in synthesized sounds"), "voice"))
	var packs := ["None"]
	if DirAccess.dir_exists_absolute(app.SOUND_DIR):
		packs.append_array(Array(DirAccess.get_directories_at(app.SOUND_DIR)))
	var pack_now := packs.find(pack) if voice_now < 0 else 0
	box.body.add_child(found(Kit.row("Pack", Kit.seg(packs, pack_now, func(i: int) -> void:
		app.set_setting("sound_pack", "" if i == 0 else packs[i])
		app.load_sound_pack()
		app.play_cue("line_clear", 4)
		rebuild()), "a folder of files named like TETR.IO PLUS packs: harddrop.ogg, clearquad.wav…"), "pack"))
	box.body.add_child(Kit.bar([_folder_button("sounds", app.SOUND_DIR)]))
	body.add_child(box)


func _folder_button(kind: String, dir: String) -> Button:
	if OS.has_feature("web"):
		return Kit.btn("Import %s" % kind, func() -> void: app.web_import(kind), "", true)
	return Kit.btn("Open %s folder" % kind, func() -> void:
		DirAccess.make_dir_recursive_absolute(dir)
		OS.shell_open(ProjectSettings.globalize_path(dir)), "", true)


func _build_skin(body: Control) -> void:
	var fx := Box.new("Effects")
	fx.body.add_child(found(Kit.row("Board shake", Kit.seg(["Off", "On"], 1 if app.cfg.shake else 0, func(i: int) -> void:
		app.set_setting("shake", i == 1)
		rebuild()), "on clears, spins and incoming garbage"), "shake"))
	fx.body.add_child(found(Kit.row("Clear effects", Kit.seg(["Off", "On"], 1 if app.cfg.effects else 0, func(i: int) -> void:
		app.set_setting("effects", i == 1)
		rebuild()), "pixel bursts on clears and spins"), "effects"))
	body.add_child(fx)
	var box := Box.new("Skin")
	var grid := GridContainer.new()
	grid.columns = clampi(int((drawer_width() - 68) / 192.0), 2, 5)
	grid.add_theme_constant_override("h_separation", 12)
	grid.add_theme_constant_override("v_separation", 12)
	for value in app.skin_choices():
		grid.add_child(_skin_card(value, app.skin_data(value), value == app.cfg.skin))
	box.body.add_child(grid)
	var hint := Kit.muted("Jstris (9:1) or TETR.IO legacy (372×30) strips")
	hint.custom_minimum_size.x = 280
	box.body.add_child(Kit.bar([_folder_button("skin" if OS.has_feature("web") else "skins", app.SKIN_DIR), hint]))
	body.add_child(found(box, "skin"))


func _skin_card(value: String, d: Dictionary, selected: bool) -> Button:
	var b := Button.new()
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	b.custom_minimum_size = Vector2(150, 0)
	b.focus_mode = Control.FOCUS_ALL
	for st in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
		b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
	b.tooltip_text = d.get("error", "")
	b.resized.connect(func() -> void:
		var h := roundf(b.size.x * 150.0 / 360.0) + 30
		if absf(b.custom_minimum_size.y - h) > 0.5:
			b.custom_minimum_size.y = h)
	b.pressed.connect(func() -> void:
		app.set_setting("skin", value)
		app.load_skin()
		rebuild())
	b.draw.connect(func() -> void:
		var w := b.size.x
		var ph := b.size.y - 30
		b.draw_rect(Rect2(0, 0, w, ph), Style.INK_2)
		b.draw_rect(Rect2(0.5, 0.5, w - 1, b.size.y - 1), Style.INK_3, false, 1.0)
		if d.has("error"):
			Style.text(b, Vector2(14, 34), "Unreadable", 14, Style.BAD, Style.SANS, 600)
		else:
			var k := w / 360.0
			var cell := 30 * k
			Blocks.piece(b, 6, Vector2(20, 22) * k, cell, d.style, d.colors, false, d.tex, d.src)
			for g in [5, 6]:
				Blocks.draw(b, Rect2(Vector2(20 * k + g * cell, 22 * k + cell), Vector2(cell, cell)), 6, d.style, d.colors, true, false, d.tex, d.src)
			for i in 8:
				Blocks.draw(b, Rect2(Vector2((20 + i * 40) * k, 100 * k), Vector2(36, 36) * k), i + 1, d.style, d.colors, false, false, d.tex, d.src)
		var strip := Rect2(0, ph, w, 30)
		b.draw_rect(strip, Style.YELLOW if selected else Style.PAPER_3)
		b.draw_rect(Rect2(0, ph, w, 1), Style.HAIR)
		Style.text(b, Vector2(10, ph + 15 + Style.baseline(14, Style.DISPLAY, 600)), str(d.get("name", value)).to_upper(), 14, Style.INK,
			Style.DISPLAY, 600, 0.08)
		if selected:
			Style.text(b, Vector2(0, ph + 15 + Style.baseline(11, Style.MONO, 600)), "■ IN USE", 11, Style.INK, Style.MONO, 600, 0.0,
				HORIZONTAL_ALIGNMENT_RIGHT, w - 10)
			b.draw_rect(Rect2(-1.5, -1.5, w + 3, b.size.y + 3), Style.YELLOW, false, 3.0)
		elif b.is_hovered() or b.has_focus():
			b.draw_rect(Rect2(-3, -3, w + 6, b.size.y + 6), Style.INK, false, 2.0))
	return b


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


func _build_rules(body: Control) -> void:
	var r := room_rules()
	var o: Dictionary = RiceltrisGame.net_room_options()
	var bags: Array = o.bags
	var garbage: Array = o.garbage
	var damage: Array = o.damage
	var gravity: Array = o.gravity
	var previews: Array = o.previews
	var maps: Array = o.maps
	var bag_i := bags.find_custom(func(b: Dictionary) -> bool: return b.id == r.randomizer)
	var garbage_i := garbage.find_custom(func(g: Dictionary) -> bool: return g.id == r.garbage)
	var gravity_i := gravity.find_custom(func(g: Dictionary) -> bool: return g.ms == r.gravity_ms)
	var map_i := maps.find_custom(func(m: Dictionary) -> bool: return m.name == r.map_name)
	var live: bool = r.live
	var box := Box.new("Rules · from the next round" if live else "Rules")
	if not r.editable:
		var value := func(t: String) -> Label: return Style.label(t, 15, Style.INK, Style.SANS, 600)
		box.body.add_child(Kit.row("Passthrough", value.call("Zero" if int(app.net.get("passthrough", 0)) == RiceltrisGame.PASSTHROUGH_ZERO else "Full")))
		box.body.add_child(Kit.row("Piece bag", value.call(bags[bag_i].name if bag_i >= 0 else str(r.randomizer))))
		box.body.add_child(Kit.row("Damage", value.call("%d%%" % r.attack_percent)))
		box.body.add_child(Kit.row("Garbage", value.call(garbage[garbage_i].name if garbage_i >= 0 else str(r.garbage))))
		box.body.add_child(Kit.row("Gravity", value.call(r.gravity_name)))
		box.body.add_child(Kit.row("Previews", value.call(str(r.previews))))
		box.body.add_child(Kit.row("Hold", value.call("On" if r.hold else "Off")))
		box.body.add_child(Kit.row("Map", value.call(r.map_name)))
		box.body.add_child(Kit.gap(8))
		box.body.add_child(Kit.muted("Only the host can change these.", 14))
		body.add_child(box)
		return
	box.body.add_child(Kit.row("Piece bag", Kit.seg(bags.map(func(b: Dictionary) -> String: return b.name), bag_i,
		func(i: int) -> void: change_rule("randomizer", bags[i].id))))
	var dmg := _stepper(0, damage.size() - 1, maxi(0, damage.find(int(r.attack_percent))), 1,
		func(v: float) -> String: return "%d%%" % damage[int(v)], func(v: float) -> void: change_rule("attack_percent", damage[int(v)]), Callable())
	box.body.add_child(Kit.row("Damage", dmg, "lines sent per attack"))
	box.body.add_child(Kit.row("Garbage", Kit.seg(garbage.map(func(g: Dictionary) -> String: return g.name), garbage_i,
		func(i: int) -> void: change_rule("garbage", garbage[i].id)), garbage[garbage_i].about if garbage_i >= 0 else ""))
	var fall := _stepper(0, gravity.size() - 1, maxi(0, gravity_i), 1,
		func(v: float) -> String: return str(gravity[int(v)].name), func(v: float) -> void: change_rule("gravity_ms", gravity[int(v)].ms), Callable())
	fall.custom_minimum_size.x = 210
	box.body.add_child(Kit.row("Gravity", fall, r.gravity_about))
	box.body.add_child(Kit.row("Previews", Kit.seg(previews.map(func(n: int) -> String: return str(n)), previews.find(r.previews),
		func(i: int) -> void: change_rule("previews", previews[i])), "pieces everyone can see"))
	box.body.add_child(Kit.row("Hold", Kit.seg(["Off", "On"], 1 if r.hold else 0, func(i: int) -> void: change_rule("hold", i == 1))))
	var map := _stepper(-1 if map_i < 0 else 0, maps.size() - 1, map_i, 1,
		func(v: float) -> String: return "Custom" if v < 0 else str(maps[int(v)].name),
		func(v: float) -> void:
			if v >= 0:
				change_rule("map", maps[int(v)].text), Callable())
	map.custom_minimum_size.x = 210
	box.body.add_child(Kit.row("Map", map, "rows on every board at the start"))
	var painter := Painter.new(app, map_draft)
	painter.custom_minimum_size.y = 400
	var use := Kit.btn("Use this map", func() -> void: change_rule("map", map_draft), Kit.PRIMARY, true)
	var paint := func(text: String) -> void:
		map_draft = text
		painter.load_map(text)
		use.disabled = Painter.has_full_row(text)
	painter.changed.connect(paint)
	use.disabled = Painter.has_full_row(map_draft)
	box.body.add_child(Kit.gap(12))
	box.body.add_child(painter)
	box.body.add_child(Kit.bar([use, Kit.btn("Clear", paint.bind(""), "", true),
		Kit.btn("Copy", func() -> void: DisplayServer.clipboard_set(map_draft), "", true),
		Kit.btn("Paste", func() -> void: paint.call(DisplayServer.clipboard_get().strip_edges()), "", true)], 10))
	if rules_error != "":
		var err := Style.label(rules_error, 14, Style.RED, Style.SANS, 600)
		err.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		box.body.add_child(Kit.gap(8))
		box.body.add_child(err)
	body.add_child(box)
