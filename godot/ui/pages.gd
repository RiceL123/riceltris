class_name Pages
extends CanvasLayer

const RANDOMIZERS := ["7-bag", "14-bag", "Random"]
const TABS := ["play", "lan", "replays", "scoring", "settings", "about"]
const TAB_LABELS := {"play": "Play", "lan": "LAN", "replays": "Replays", "scoring": "Scoring", "settings": "Settings", "about": "About"}
const SETTING_TABS := [["Handling", "handling"], ["Controls", "controls"], ["Cold Clear", "bot"], ["Sound", "sound"], ["Skin", "skin"]]
const DRAWER_TABS := [["Handling", "handling"], ["Controls", "controls"], ["Sound", "sound"], ["Skin", "skin"]]
const NODE_LADDER := [0, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 300000, 500000, 1000000]
const MAX_WIDTH := 1104.0
const BAR_H := 56.0
const DRAWER_MAX := 420.0
const SETTINGS_BOARD_W := 360.0

var app: Node
var current := "play"
var settings_tab := 0
var drawer_tab := 0
var drawer_open := false
var capture_action := ""
var capture_kind := "key"

var _root: Control
var _paper: Control
var _bar: Control
var _nav := {}
var _resume: Button
var _margin: MarginContainer
var _scroll: ScrollContainer
var _page: VBoxContainer
var _console: Console
var home_selected := -1
var home_spot := -1
## The page a game was started from, and which of its controls had the focus.
var _left := {}
var _drawer: Control
var _drawer_scroll: ScrollContainer
var _drawer_body: VBoxContainer
var _drawer_tabs: HBoxContainer
var _drawer_live: Label
var _bind_buttons := {}
var _diagrams: Array = []
var _legend: Array = []
var _lan_input := ""
var _rules_error := ""
var _map_draft := ""
var _map_seen := ""
var _bot_steppers := {}
var _search: SearchBox
var _find_slot: HBoxContainer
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
	_paper = Control.new()
	_paper.set_anchors_preset(Control.PRESET_FULL_RECT)
	_paper.draw.connect(func() -> void: Style.paper(_paper, Rect2(Vector2.ZERO, _paper.size), 32))
	_root.add_child(_paper)
	var column := VBoxContainer.new()
	column.set_anchors_preset(Control.PRESET_FULL_RECT)
	column.add_theme_constant_override("separation", 0)
	_paper.add_child(column)
	column.add_child(_top_bar())
	_scroll = ScrollContainer.new()
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.follow_focus = true
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(_scroll)
	_margin = MarginContainer.new()
	_margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scroll.add_child(_margin)
	_build_drawer(theme)
	_search = SearchBox.new(app)
	_search.theme = theme
	add_child(_search)
	refresh_keys()
	get_viewport().size_changed.connect(_on_resize)
	_on_resize()


static func draw_mark(ci: CanvasItem, at: Vector2) -> void:
	ci.draw_rect(Rect2(at, Vector2(37, 28)), Style.YELLOW)
	for c in [[1, 0], [0, 1], [1, 1], [2, 1]]:
		ci.draw_rect(Rect2(at + Vector2(6 + c[0] * 9, 6 + c[1] * 9), Vector2(7, 7)), Style.INK)


func _top_bar() -> Control:
	_bar = Control.new()
	_bar.custom_minimum_size.y = BAR_H
	var version: String = RiceltrisGame.about().version
	_bar.draw.connect(func() -> void:
		_bar.draw_rect(Rect2(Vector2.ZERO, _bar.size), Style.INK)
		draw_mark(_bar, Vector2(20, 14))
		Style.text(_bar, Vector2(69, 36), "RICELTRIS", 22, Style.ON_INK, Style.DISPLAY, 700, 0.14)
		if not narrow():
			var x := 69 + Style.text_width("RICELTRIS", 22, Style.DISPLAY, 700, 0.14) + 12
			Style.text(_bar, Vector2(x, 40), "v" + version, 10, Style.MUTE_ON_INK, Style.MONO, 500, 0.08))
	var row := HBoxContainer.new()
	row.set_anchors_preset(Control.PRESET_FULL_RECT)
	row.alignment = BoxContainer.ALIGNMENT_END
	row.add_theme_constant_override("separation", 0)
	_bar.add_child(row)
	for i in TABS.size():
		var tab: String = TABS[i]
		var b := Button.new()
		b.focus_mode = Control.FOCUS_ALL
		for st in ["normal", "hover", "pressed", "hover_pressed", "focus"]:
			b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
		var label: String = TAB_LABELS[tab].to_upper()
		b.draw.connect(func() -> void:
			var on := current == tab
			var col := Style.YELLOW if on else (Color.WHITE if b.is_hovered() or b.has_focus() else Color("b9bac0"))
			var x := 16.0
			var y := BAR_H / 2.0 + Style.baseline(16, Style.DISPLAY, 600)
			Style.text(b, Vector2(x, y), label, 16, col, Style.DISPLAY, 600, 0.1)
			if on:
				b.draw_rect(Rect2(12, BAR_H - 4, b.size.x - 24, 4), Style.YELLOW)
			if b.has_focus():
				b.draw_rect(Rect2(6, 10, b.size.x - 12, BAR_H - 20), Style.YELLOW, false, 1.0))
		b.pressed.connect(func() -> void: show_page(tab))
		row.add_child(b)
		_nav[tab] = b
	_find_slot = HBoxContainer.new()
	_find_slot.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(_find_slot)
	var gap := Control.new()
	gap.custom_minimum_size.x = 14
	_resume = Kit.btn("Resume", func() -> void: app.resume(), Kit.PRIMARY)
	_resume.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(gap)
	row.add_child(_resume)
	var tail := Control.new()
	tail.custom_minimum_size.x = 14
	row.add_child(tail)
	return _bar


func search_open() -> bool:
	return _search.visible


func open_search() -> void:
	_search.open()


func close_search() -> void:
	_search.close()


## The buttons that show a shortcut, after it changed.
func refresh_keys() -> void:
	for pair in [[_find_slot, "Search", "search", app.open_search], [_close_slot, "Close", "settings", app.close_drawer]]:
		for c in pair[0].get_children():
			pair[0].remove_child(c)
			c.queue_free()
		pair[0].add_child(chip(pair[1], "" if app.touch_on else app.shortcut_text(pair[2]), pair[3]))


## Scroll to the setting marked `spot` on the page or panel that was just opened, focus it and light it up.
func spotlight(spot: String) -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	if spot == "name":
		if _console:
			_console.focus_name()
		return
	var scope := _surface()
	if scope == null:
		return
	for c in scope.find_children("*", "Container", true, false):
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
		var picked := stops.filter(func(f: Control) -> bool: return f is Button and f.button_pressed)
		if not stops.is_empty():
			(picked[0] if not picked.is_empty() else stops[0]).grab_focus()
		(_drawer_scroll if scope == _drawer_body else _scroll).ensure_control_visible(c)
		return


static func found(c: Control, spot: String) -> Control:
	c.set_meta("find", spot)
	return c


func _nav_sizes() -> void:
	_find_slot.visible = get_viewport().get_visible_rect().size.x >= 1040
	for tab in _nav:
		var b: Button = _nav[tab]
		var w := Style.text_width(TAB_LABELS[tab].to_upper(), 16, Style.DISPLAY, 600, 0.1) + 32
		b.custom_minimum_size = Vector2(w, BAR_H)
		b.queue_redraw()


func _on_resize() -> void:
	var vp := get_viewport().get_visible_rect().size
	var side := maxf(16.0 if narrow() else 28.0, (vp.x - MAX_WIDTH) / 2.0)
	_margin.add_theme_constant_override("margin_left", int(side))
	_margin.add_theme_constant_override("margin_right", int(side))
	_margin.add_theme_constant_override("margin_top", 36)
	_margin.add_theme_constant_override("margin_bottom", 80)
	_nav_sizes()
	_drawer.offset_left = -drawer_width()
	if is_open() or drawer_open:
		rebuild()


func narrow() -> bool:
	return get_viewport().get_visible_rect().size.x < 900


func content_width() -> float:
	var vp := get_viewport().get_visible_rect().size.x
	return minf(MAX_WIDTH, vp - 2 * (16.0 if narrow() else 28.0))


func settings_width() -> float:
	return content_width() - (0.0 if narrow() else SETTINGS_BOARD_W + 32.0)


func drawer_width() -> float:
	var vp := get_viewport().get_visible_rect().size.x
	return vp if vp < 720 else minf(DRAWER_MAX, vp * 0.44)


func is_open() -> bool:
	return _root.visible


func open(page := "") -> void:
	close_drawer()
	_root.visible = true
	show_page(page if page != "" else current)
	if _page and _left.get("page", "") == current:
		_restore_left.call_deferred(_left)
	_left = {}


func _restore_left(left: Dictionary) -> void:
	if _page and _stops(_page).size() == left.count:
		_restore_focus(_page, left.index)


func close() -> void:
	if _page:
		_left = {"page": current, "index": _focus_index(_page), "count": _stops(_page).size()}
	_root.visible = false
	if _console:
		_console.get_parent().queue_free()
		_console = null
	if _page:
		_page.queue_free()
		_page = null


func show_page(page: String) -> void:
	current = page
	for tab in _nav:
		(_nav[tab] as Button).queue_redraw()
	_resume.visible = app.has_game_to_resume()
	_build_page()
	_scroll.scroll_vertical = 0
	_focus_first.call_deferred()


func cycle_tab(d: int) -> void:
	show_page(TABS[(TABS.find(current) + d + TABS.size()) % TABS.size()])


func back() -> void:
	if capture_action != "":
		capture_action = ""
		_refresh_binds()
	elif current != "play":
		show_page("play")
	elif app.has_game_to_resume():
		app.resume()


func refresh(page: String) -> void:
	if is_open() and current == page:
		rebuild()


func handle_console_key(e: InputEventKey) -> bool:
	return _console != null and is_open() and current == "play" and _console.handle_key(e)


func _focus_first() -> void:
	if _console:
		_console.focus_spot()
		return
	if not _page:
		return
	for c in _page.find_children("*", "Button", true, false):
		var b := c as Button
		if b.focus_mode != Control.FOCUS_NONE and not b.disabled and b.is_visible_in_tree():
			b.grab_focus()
			return


func _surface() -> Control:
	return _drawer_body if drawer_open and not is_open() else _page


func _stops(scope: Control) -> Array:
	return scope.find_children("*", "Control", true, false).filter(func(c: Control) -> bool:
		return c.focus_mode != Control.FOCUS_NONE and c.is_inside_tree() and not c.is_queued_for_deletion())


func _focus_index(scope: Control) -> int:
	return _stops(scope).find(get_viewport().gui_get_focus_owner()) if scope else -1


func _restore_focus(scope: Control, index: int) -> void:
	var stops := _stops(scope)
	if index >= 0 and index < stops.size():
		stops[index].grab_focus()


func rebuild() -> void:
	if drawer_open and not is_open():
		_build_drawer_body()
	elif is_open():
		var scroll := _scroll.scroll_vertical
		_build_page()
		_scroll.set_deferred("scroll_vertical", scroll)


func _reset_state() -> void:
	_bind_buttons = {}
	_diagrams = []
	_legend = []
	_bot_steppers = {}


func _build_page() -> void:
	var focus := _focus_index(_page)
	if _page:
		_page.get_parent().remove_child(_page)
		_page.queue_free()
		_page = null
	if _console:
		var wrap := _console.get_parent()
		_root.remove_child(wrap)
		wrap.queue_free()
		_console = null
	_reset_state()
	_paper.visible = current != "play"
	if current == "play":
		var wrap := ScrollContainer.new()
		wrap.set_anchors_preset(Control.PRESET_FULL_RECT)
		wrap.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
		wrap.follow_focus = true
		_console = Console.new(app, self)
		_console.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_console.size_flags_vertical = Control.SIZE_EXPAND_FILL
		wrap.add_child(_console)
		_root.add_child(wrap)
		return
	_page = VBoxContainer.new()
	_page.add_theme_constant_override("separation", 22)
	_margin.add_child(_page)
	match current:
		"replays": _build_replays()
		"settings": _build_settings()
		"scoring": _build_scoring()
		"lan": _build_lan()
		"about": _build_about()
	_restore_focus.call_deferred(_page, focus)


func _head(section: String, title: String, lede: String) -> void:
	_page.add_child(Kit.head(section, title, lede, content_width()))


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
	var w := 10 + Style.text_width(label, 13, Style.DISPLAY, 600, 0.1) + (8 + Style.text_width(key.to_upper(), 10, Style.MONO, 600) + 8 if key != "" else 0.0) + 8
	b.custom_minimum_size = Vector2(w, 27)
	b.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	b.draw.connect(func() -> void:
		var hot := lit or b.is_hovered() or b.has_focus()
		var r := Rect2(Vector2.ZERO, b.size)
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


func _tab_row(row: HBoxContainer, tabs: Array, selected: int, large: bool, on_pick: Callable) -> void:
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
		var size := 16 if large else 14
		var w := Style.text_width(label, size, Style.DISPLAY, 600, 0.1) + (36.0 if large else 20.0)
		b.custom_minimum_size = Vector2(w, 40 if large else 34)
		if not large:
			b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.draw.connect(func() -> void:
			var on := b.button_pressed
			if on:
				b.draw_rect(Rect2(Vector2.ZERO, b.size), Style.INK)
			var col := Style.YELLOW if on else (Style.INK if b.is_hovered() or b.has_focus() else Style.MUTE)
			var tw := Style.text_width(label, size, Style.DISPLAY, 600, 0.1)
			var x := (b.size.x - tw) / 2.0
			var y := b.size.y / 2.0 + Style.baseline(size, Style.DISPLAY, 600) + 1
			Style.text(b, Vector2(x, y), label, size, col, Style.DISPLAY, 600, 0.1)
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
	_tab_row(_drawer_tabs, tabs, drawer_tab, false, func(i: int) -> void:
		drawer_tab = i
		_build_drawer_body()
		_drawer_scroll.scroll_vertical = 0)
	match tabs[drawer_tab][1]:
		"handling": _build_handling(_drawer_body, true)
		"controls": _build_controls(_drawer_body, true)
		"sound": _build_sound(_drawer_body, true)
		"skin": _build_skin(_drawer_body, true)
		"room": _build_rules(_drawer_body, true)
	_drawer_scroll.set_deferred("scroll_vertical", scroll)
	_restore_focus.call_deferred(_drawer, focus)


func _draw_tab_rule() -> void:
	_drawer_tabs.draw_rect(Rect2(0, _drawer_tabs.size.y - 2, _drawer_tabs.size.x, 2), Style.INK)


func _build_settings() -> void:
	var keys: String = "+".join(app.shortcut_parts("settings"))
	_head("Configuration", "Settings", "Saved on this computer. Everything except Cold Clear can also be changed mid-game%s, in a panel beside the board."
		% (" with " + keys if keys != "" else ""))
	var strip := HBoxContainer.new()
	strip.add_theme_constant_override("separation", 0)
	strip.draw.connect(func() -> void: strip.draw_rect(Rect2(0, strip.size.y - 2, strip.size.x, 2), Style.INK))
	_tab_row(strip, SETTING_TABS, settings_tab, true, func(i: int) -> void:
		settings_tab = i
		_build_page())
	_page.add_child(strip)
	var tab: String = SETTING_TABS[settings_tab][1]
	var split: BoxContainer = VBoxContainer.new() if narrow() else HBoxContainer.new()
	split.add_theme_constant_override("separation", 22 if narrow() else 32)
	var board := LiveBoard.new(app, "bot" if tab == "bot" else "zen")
	board.custom_minimum_size = Vector2(0, 500) if narrow() else Vector2(SETTINGS_BOARD_W, 560)
	board.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	split.add_child(board)
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 22)
	body.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	split.add_child(body)
	_page.add_child(split)
	match tab:
		"handling": _build_handling(body, false)
		"controls": _build_controls(body, false)
		"bot": _build_bot(body)
		"sound": _build_sound(body, false)
		"skin": _build_skin(body, false)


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


func _build_handling(body: Control, compact: bool) -> void:
	var box := Box.new("Handling", false, compact)
	var ms := func(v: float) -> String: return "%d ms" % int(v)
	box.body.add_child(found(Kit.row("DAS", _stepper(0, 500, app.cfg.das, 1, ms, func(v: float) -> void: app.set_setting("das", v)),
		"delay before auto-shift", compact), "das"))
	box.body.add_child(found(Kit.row("ARR", _stepper(0, 100, app.cfg.arr, 1, func(v: float) -> String: return "instant" if v <= 0 else "%d ms" % int(v),
		func(v: float) -> void: app.set_setting("arr", v), _word_or_number(["instant"], 0.0)), "time per column while shifting", compact), "arr"))
	var sdf := _stepper(1, app.SDF_INSTANT, app.cfg.sdf, 1, func(v: float) -> String: return "instant" if v >= app.SDF_INSTANT else "%d×" % int(v),
		func(v: float) -> void: app.set_setting("sdf", v), _word_or_number(["instant", "inf", "∞"], app.SDF_INSTANT), app.SDF_INSTANT)
	sdf.ladder = app.SDF_STEPS
	box.body.add_child(found(Kit.row("SDF", sdf, "soft drop speed", compact), "sdf"))
	body.add_child(box)
	var order := Box.new("Piece order", false, compact)
	order.body.add_child(Kit.seg(RANDOMIZERS, int(app.cfg.randomizer), func(i: int) -> void:
		app.set_setting("randomizer", i)
		rebuild()))
	order.body.add_child(Kit.gap(10))
	order.body.add_child(Kit.muted("Applies from the next game."))
	body.add_child(found(order, "order"))


func _build_controls(body: Control, compact: bool) -> void:
	var hud := Box.new("Input display", false, compact)
	hud.body.add_child(found(Kit.row("Show", Kit.seg(["Off", "On"], 1 if app.cfg.input_hud else 0, func(i: int) -> void:
		app.set_setting("input_hud", i == 1)
		app.queue_redraw()
		rebuild()), "the buttons you press, beside the board in solo play and replays", compact), "hud"))
	body.add_child(hud)
	var shortcuts := Box.new("Shortcuts", false, compact)
	var uses := {"search": "jump to any page or setting", "settings": "in a panel beside the board"}
	for id in app.SHORTCUTS:
		var b := _bind_button(id, "chord", "Click, then press the keys together")
		b.custom_minimum_size.x = 150
		shortcuts.body.add_child(found(Kit.row(app.SHORTCUT_LABELS[id], b, uses[id], compact), "shortcut-" + id))
	body.add_child(shortcuts)
	var keyboard := InputDiagram.new(false)
	var controller := InputDiagram.new(true)
	_diagrams = [keyboard, controller]
	var kb_box := Box.new("Keyboard", false, compact)
	kb_box.body.add_child(keyboard)
	var pad_box := Box.new("Controller", false, compact)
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
	var table := _bindings_table(compact)
	var bindings := Box.new("Bindings", false, compact)
	bindings.body.add_child(table)
	var reset := Kit.btn("Reset to defaults", func() -> void:
		app.default_bindings()
		app.save_settings()
		_refresh_binds(), "", true)
	var reset_slot := MarginContainer.new()
	reset_slot.add_child(reset)
	var bar_items: Array = [found(reset_slot, "reset")]
	if not compact:
		bar_items.append(Kit.muted("Click a binding and press a key or button to add it; up to four each."))
	bindings.body.add_child(Kit.bar(bar_items))
	if compact:
		body.add_child(bindings)
		body.add_child(kb_box)
		body.add_child(pad_box)
		body.add_child(legend)
	else:
		body.add_child(kb_box)
		body.add_child(pad_box)
		body.add_child(legend)
		body.add_child(bindings)
	_refresh_binds()


func _bindings_table(compact: bool) -> Control:
	var table := VBoxContainer.new()
	table.add_theme_constant_override("separation", 0)
	var ratios := [0.5, 1.4, 1.0] if compact else [1.1, 1.4, 1.0, 0.4]
	var head := HBoxContainer.new()
	head.add_theme_constant_override("separation", 10)
	var titles := ["Action", "Keyboard", "Controller", ""]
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
		if not compact:
			var l := Style.label(app.ACTION_LABELS[action], 15, Style.INK)
			l.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			name_row.add_child(l)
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
		if not compact:
			var clear := Kit.btn("Clear", func() -> void:
				InputMap.action_erase_events(action)
				app.save_settings()
				_refresh_binds(), Kit.GHOST, true)
			clear.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			clear.size_flags_stretch_ratio = ratios[3]
			clear.alignment = HORIZONTAL_ALIGNMENT_RIGHT
			row.add_child(clear)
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
		capture_action = action
		capture_kind = kind
		_refresh_binds())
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


func _input(event: InputEvent) -> void:
	if capture_action == "":
		return
	if event is InputEventKey and event.pressed and event.physical_keycode == KEY_ESCAPE:
		capture_action = ""
		_refresh_binds()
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
	capture_action = ""
	_refresh_binds()
	get_viewport().set_input_as_handled()


func _build_bot(body: Control) -> void:
	var pace := Box.new("Pace")
	pace.body.add_child(found(Kit.row("Pace", Kit.seg(["Turn-based", "Real-time"], 0 if app.cfg.bot_turn_based else 1, func(i: int) -> void:
		app.set_setting("bot_turn_based", i == 0)
		rebuild()), "turn-based: one piece for each of yours"), "pace"))
	pace.body.add_child(found(Kit.row("Speed", _stepper(0.2, 10, app.cfg.bot_pps, 0.1, func(v: float) -> String: return "%.1f pps" % v,
		func(v: float) -> void: app.set_setting("bot_pps", v)), "when real-time"), "speed"))
	pace.body.add_child(found(Kit.row("Think", _stepper(0, 5000, app.cfg.bot_think, 50, func(v: float) -> String: return "%d ms" % int(v),
		func(v: float) -> void: app.set_setting("bot_think", v)), "pause before each move"), "think"))
	body.add_child(pace)
	var engine := Box.new("Engine weights")
	var current_params: Dictionary = app.game.get_bot_params()
	for p in app.BOT_PARAMS:
		var key: String = p[0]
		var step: float = p[4]
		var decimals := 0 if step >= 1.0 else (1 if step >= 0.1 else 2)
		var fmt := func(v: float) -> String: return ("%." + str(decimals) + "f") % v
		if key == "node_limit":
			var cap := "1M" if RiceltrisGame.bot_external() else "3M"
			fmt = func(v: float) -> String: return cap + " (max)" if v <= 0 else ("%dk" % int(v / 1000))
		var parse: Callable = Stepper.number
		var cap := INF
		if key == "node_limit":
			parse = _word_or_number(["max"], 0.0)
			cap = 1000000.0 if RiceltrisGame.bot_external() else 3000000.0
		var s := _stepper(p[2], p[3], current_params[key], step, fmt, func(v: float) -> void: app.set_bot_param(key, v), parse, cap)
		if key == "node_limit":
			s.ladder = NODE_LADDER
		_bot_steppers[key] = s
		engine.body.add_child(found(Kit.row(p[1], s, p[5]), "bot-" + key))
	engine.body.add_child(Kit.bar([Kit.btn("Reset engine", func() -> void:
		app.reset_bot_params()
		var defaults: Dictionary = app.game.get_bot_params()
		for key in _bot_steppers:
			_bot_steppers[key].set_value_no_signal(defaults[key]), "", true)]))
	body.add_child(engine)


func _build_sound(body: Control, compact: bool) -> void:
	var box := Box.new("Sound", false, compact)
	box.body.add_child(found(Kit.row("Volume", _stepper(0, 100, app.cfg.volume, 5, func(v: float) -> String: return "muted" if v <= 0 else "%d%%" % int(v),
		func(v: float) -> void:
			app.set_setting("volume", v)
			app.play_cue("rotate", 0), _word_or_number(["muted", "mute", "off"], 0.0), 100.0), "", compact), "volume"))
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
		rebuild()), "built-in synthesized sounds", compact), "voice"))
	var packs := ["None"]
	if DirAccess.dir_exists_absolute(app.SOUND_DIR):
		packs.append_array(Array(DirAccess.get_directories_at(app.SOUND_DIR)))
	var pack_now := packs.find(pack) if voice_now < 0 else 0
	box.body.add_child(found(Kit.row("Pack", Kit.seg(packs, pack_now, func(i: int) -> void:
		app.set_setting("sound_pack", "" if i == 0 else packs[i])
		app.load_sound_pack()
		app.play_cue("line_clear", 4)
		rebuild()), "a folder of files named like TETR.IO PLUS packs: harddrop.ogg, clearquad.wav…", compact), "pack"))
	box.body.add_child(Kit.bar([_folder_button("sounds", app.SOUND_DIR)]))
	body.add_child(box)


func _folder_button(kind: String, dir: String) -> Button:
	if OS.has_feature("web"):
		return Kit.btn("Import %s" % kind, func() -> void: app.web_import(kind), "", true)
	return Kit.btn("Open %s folder" % kind, func() -> void:
		DirAccess.make_dir_recursive_absolute(dir)
		OS.shell_open(ProjectSettings.globalize_path(dir)), "", true)


func _build_skin(body: Control, compact: bool) -> void:
	var fx := Box.new("Effects", false, compact)
	fx.body.add_child(found(Kit.row("Board shake", Kit.seg(["Off", "On"], 1 if app.cfg.shake else 0, func(i: int) -> void:
		app.set_setting("shake", i == 1)
		rebuild()), "on clears, spins and incoming garbage", compact), "shake"))
	fx.body.add_child(found(Kit.row("Clear effects", Kit.seg(["Off", "On"], 1 if app.cfg.effects else 0, func(i: int) -> void:
		app.set_setting("effects", i == 1)
		rebuild()), "pixel bursts on clears and spins", compact), "effects"))
	body.add_child(fx)
	var box := Box.new("Skin", false, compact)
	var grid := GridContainer.new()
	var w := drawer_width() - 80 if compact else settings_width() - 44
	grid.columns = clampi(int((w + 12) / 192.0), 2, 5)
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


func _build_replays() -> void:
	_head("Archive", "Replays", "Every finished round is kept on this computer, the latest %d. Watch with ← → to seek, ↑ ↓ for speed, Space to pause." % app.REPLAY_KEEP)
	var box := Box.new("Saved rounds")
	var entries: Array = app.replay_entries()
	if entries.is_empty():
		box.body.add_child(Kit.muted("Nothing yet. Finish a round and it is saved here.", 15))
	else:
		var head := HBoxContainer.new()
		head.add_theme_constant_override("separation", 12)
		for t in [["Mode", 1.2], ["Result", 1.4], ["When", 1.0], ["", 1.4]]:
			var l := Style.caps(t[0], 12, Style.MUTE, 600, 0.14)
			l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			l.size_flags_stretch_ratio = t[1]
			head.add_child(l)
		var hm := MarginContainer.new()
		hm.add_theme_constant_override("margin_left", 10)
		hm.add_theme_constant_override("margin_bottom", 6)
		hm.add_child(head)
		hm.draw.connect(func() -> void: hm.draw_rect(Rect2(0, hm.size.y - 1, hm.size.x, 1), Style.INK))
		box.body.add_child(hm)
		for i in entries.size():
			var e: Dictionary = entries[i]
			var m := MarginContainer.new()
			m.add_theme_constant_override("margin_left", 10)
			m.add_theme_constant_override("margin_top", 6)
			m.add_theme_constant_override("margin_bottom", 6)
			var last := i == entries.size() - 1
			m.draw.connect(func() -> void:
				if not last:
					m.draw_rect(Rect2(0, m.size.y - 1, m.size.x, 1), Style.HAIR))
			var row := HBoxContainer.new()
			row.add_theme_constant_override("separation", 12)
			m.add_child(row)
			var cells: Array[Label] = [Style.caps(e.info.mode, 16, Style.INK, 600, 0.06), Style.label(e.info.result, 14, Style.INK, Style.MONO, 600),
				Style.label(app.ago(e.info.date), 14, Style.MUTE)]
			var ratios := [1.2, 1.4, 1.0]
			for k in 3:
				cells[k].size_flags_horizontal = Control.SIZE_EXPAND_FILL
				cells[k].size_flags_stretch_ratio = ratios[k]
				cells[k].size_flags_vertical = Control.SIZE_SHRINK_CENTER
				cells[k].clip_text = true
				row.add_child(cells[k])
			var actions := HBoxContainer.new()
			actions.alignment = BoxContainer.ALIGNMENT_END
			actions.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			actions.size_flags_stretch_ratio = 1.4
			actions.add_theme_constant_override("separation", 6)
			actions.add_child(Kit.btn("Watch", func() -> void: app.watch_replay(e.text), "", true))
			if OS.has_feature("web"):
				actions.add_child(Kit.btn("Save", func() -> void: app.download_replay(e.file, e.text), Kit.GHOST, true))
			actions.add_child(Kit.btn("Delete", func() -> void:
				app.delete_replay(e.file)
				rebuild(), Kit.DANGER, true))
			row.add_child(actions)
			box.body.add_child(m)
	if not OS.has_feature("web"):
		box.body.add_child(Kit.bar([_folder_button("replays", app.REPLAY_DIR)]))
	_page.add_child(box)


func _build_scoring() -> void:
	var sc: Dictionary = RiceltrisGame.scoring()
	_head("Reference", "Scoring", "Lines sent to your opponent. Attacks cancel garbage waiting on your own board first; whatever is left is sent.")
	var cols := BoxContainer.new()
	cols.vertical = narrow()
	cols.add_theme_constant_override("separation", 16)
	_page.add_child(cols)
	var clears := Box.new("Clears")
	clears.body.add_child(_score_head())
	for i in sc.rows.size():
		var row: Array = sc.rows[i]
		var name: String = row[0]
		var tint: Color = Style.INK
		if name.begins_with("T-Spin"):
			tint = app.skin_colors[6]
		elif name == "Quad":
			tint = app.skin_colors[1]
		elif name.begins_with("Other"):
			tint = app.skin_colors[5]
		clears.body.add_child(_score_row(name, "", int(row[1]), tint, i == sc.rows.size() - 1))
	cols.add_child(clears)
	var right := VBoxContainer.new()
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_theme_constant_override("separation", 16)
	cols.add_child(right)
	var bonus := Box.new("Bonuses")
	bonus.body.add_child(_score_row("Back-to-back", "quads or spins in a row", int(sc.b2b), Color(0, 0, 0, 0), false, "+"))
	bonus.body.add_child(_score_row("All clear", "empty the board", int(sc.all_clear), Color(0, 0, 0, 0), true, "+"))
	right.add_child(bonus)
	var combo := Box.new("Combo bonus")
	var table: PackedInt32Array = sc.combo
	var top := 1
	for v in table:
		top = maxi(top, v)
	var chart := Control.new()
	chart.custom_minimum_size.y = 160
	chart.draw.connect(func() -> void:
		var n := table.size()
		var gap := 4.0
		var w := (chart.size.x - gap * (n - 1)) / n
		for i in n:
			var v: int = table[i]
			var x := i * (w + gap)
			var h := 110.0 * v / top
			var bottom := chart.size.y - 18
			var hot := v >= top
			if v > 0:
				chart.draw_rect(Rect2(x, bottom - h, w, h), Style.YELLOW if hot else Style.INK)
				if hot:
					chart.draw_rect(Rect2(x + 0.5, bottom - h + 0.5, w - 1, h - 1), Style.INK, false, 1.0)
				Style.text(chart, Vector2(x, bottom - h - 5), "+%d" % v, 12, Style.INK, Style.MONO, 700, 0.0, HORIZONTAL_ALIGNMENT_CENTER, w)
			Style.text(chart, Vector2(x, chart.size.y - 2), str(i) + ("+" if i == n - 1 else ""), 11, Style.MUTE, Style.MONO, 600, 0.0,
				HORIZONTAL_ALIGNMENT_CENTER, w))
	combo.body.add_child(chart)
	combo.body.add_child(Kit.gap(10))
	combo.body.add_child(Kit.muted("Extra lines by combo count: consecutive pieces that each clear at least one line."))
	right.add_child(combo)


func _score_head() -> Control:
	var row := HBoxContainer.new()
	var a := Style.caps("Clear", 12, Style.MUTE, 600, 0.14)
	a.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(a)
	row.add_child(Style.caps("Lines", 12, Style.MUTE, 600, 0.14))
	var m := MarginContainer.new()
	m.add_theme_constant_override("margin_left", 10)
	m.add_theme_constant_override("margin_right", 10)
	m.add_theme_constant_override("margin_bottom", 6)
	m.add_child(row)
	m.draw.connect(func() -> void: m.draw_rect(Rect2(0, m.size.y - 1, m.size.x, 1), Style.INK))
	return m


func _score_row(name: String, sub: String, lines: int, tint: Color, last: bool, prefix := "") -> Control:
	var m := MarginContainer.new()
	m.add_theme_constant_override("margin_left", 10)
	m.add_theme_constant_override("margin_right", 10)
	m.add_theme_constant_override("margin_top", 7)
	m.add_theme_constant_override("margin_bottom", 7)
	m.draw.connect(func() -> void:
		if not last:
			m.draw_rect(Rect2(0, m.size.y - 1, m.size.x, 1), Style.HAIR))
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	m.add_child(row)
	if tint.a > 0:
		var sw := ColorRect.new()
		sw.color = tint
		sw.custom_minimum_size = Vector2(10, 10)
		sw.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(sw)
	var text := VBoxContainer.new()
	text.add_theme_constant_override("separation", 0)
	text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	text.add_child(Style.label(name, 15))
	if sub != "":
		text.add_child(Style.label(sub, 13, Style.MUTE))
	row.add_child(text)
	var v := Style.label("%s%d" % [prefix, lines], 15, Style.INK if lines > 0 else Style.HAIR, Style.MONO, 700)
	v.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(v)
	return m


func _build_about() -> void:
	var a: Dictionary = RiceltrisGame.about()
	_head("Credits", "About", "A falling-block puzzle game for the desktop, the browser and the terminal. Rules, replays and netcode live in one Rust core; this window is a Godot shell around it, with no server behind it.")
	var opp := Box.new("Opponent", true)
	var line := HFlowContainer.new()
	line.add_theme_constant_override("h_separation", 24)
	var bot := LinkButton.new()
	bot.text = str(a.bot.name).to_upper()
	bot.underline = LinkButton.UNDERLINE_MODE_NEVER
	bot.add_theme_font_override("font", Style.font(Style.DISPLAY, 700))
	bot.add_theme_font_size_override("font_size", 44)
	bot.add_theme_color_override("font_color", Color.WHITE)
	bot.add_theme_color_override("font_hover_color", Style.YELLOW)
	bot.add_theme_color_override("font_focus_color", Color.WHITE)
	bot.pressed.connect(func() -> void: OS.shell_open(a.bot.url))
	line.add_child(bot)
	var info := Style.label("%s · by %s · %s" % [a.bot.role, a.bot.author, a.bot.license], 15, Color("a9abb2"))
	info.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	info.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(info)
	opp.body.add_child(line)
	_page.add_child(opp)
	_page.add_child(Kit.h2("Built with"))
	var frame := PanelContainer.new()
	frame.add_theme_stylebox_override("panel", Style.box(Style.HAIR, Style.HAIR, 0, Vector2(1, 1)))
	var grid := GridContainer.new()
	grid.columns = clampi(int(content_width() / 250.0), 1, 4)
	grid.add_theme_constant_override("h_separation", 1)
	grid.add_theme_constant_override("v_separation", 1)
	frame.add_child(grid)
	for c in a.libraries:
		grid.add_child(_credit(c))
	_page.add_child(frame)
	_page.add_child(Kit.h2("Languages"))
	var langs := HFlowContainer.new()
	langs.add_theme_constant_override("h_separation", 10)
	for l in a.languages:
		langs.add_child(Kit.tag(l, 14))
	_page.add_child(langs)
	_page.add_child(Kit.h2("License"))
	var lic := HFlowContainer.new()
	lic.add_child(Style.label("%s. Source: " % a.license, 15))
	var link := LinkButton.new()
	link.text = a.repository
	link.underline = LinkButton.UNDERLINE_MODE_ALWAYS
	link.pressed.connect(func() -> void: OS.shell_open(a.repository))
	lic.add_child(link)
	lic.add_child(Style.label(" · v%s" % a.version, 15))
	_page.add_child(lic)


func _credit(c: Dictionary) -> Control:
	var p := PanelContainer.new()
	p.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	p.add_theme_stylebox_override("panel", Style.box(Style.PAPER_3, Style.PAPER_3, 0, Vector2(14, 12)))
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 2)
	p.add_child(v)
	var name := LinkButton.new()
	name.text = str(c.name).to_upper()
	name.underline = LinkButton.UNDERLINE_MODE_ON_HOVER
	name.add_theme_font_override("font", Style.font(Style.DISPLAY, 700, Style.em(18, 0.04)))
	name.add_theme_font_size_override("font_size", 18)
	name.pressed.connect(func() -> void: OS.shell_open(c.url))
	v.add_child(name)
	var role := Style.label("%s · by %s" % [c.role, c.author], 13, Style.MUTE)
	role.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	role.custom_minimum_size.x = 200
	v.add_child(role)
	v.add_child(Style.label(c.license, 11, Style.MUTE, Style.MONO, 500))
	return p


func _code_row(code: String) -> Control:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	var c := Kit.code(code)
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(c)
	var copy: Button
	copy = Kit.btn("Copy", func() -> void:
		DisplayServer.clipboard_set(code)
		copy.text = "COPIED")
	row.add_child(copy)
	return row


func _paste(placeholder: String, action: String, on_submit: Callable) -> Control:
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 0)
	var field := LineEdit.new()
	field.placeholder_text = placeholder
	field.text = _lan_input
	field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	field.text_changed.connect(func(t: String) -> void: _lan_input = t)
	v.add_child(field)
	var submit := func() -> void:
		var code := field.text.strip_edges()
		if code != "":
			on_submit.call(code)
			_lan_input = ""
			rebuild()
	field.text_submitted.connect(func(_t: String) -> void: submit.call())
	v.add_child(Kit.bar([Kit.btn(action, submit, Kit.PRIMARY)]))
	return v


func _text_field(value: String, placeholder: String, on_change: Callable) -> LineEdit:
	var field := LineEdit.new()
	field.text = value
	field.placeholder_text = placeholder
	field.custom_minimum_size.x = 224
	field.text_changed.connect(on_change)
	return field


func _step(n: int, text: String) -> Control:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	var badge := PanelContainer.new()
	badge.add_theme_stylebox_override("panel", Style.box(Style.INK, Style.INK, 0, Vector2(7, 1)))
	badge.add_child(Style.label(str(n), 12, Style.YELLOW, Style.MONO, 700))
	badge.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(badge)
	row.add_child(Style.label(text, 15, Style.INK, Style.SANS, 600))
	return row


func _build_rules(body: Control, compact: bool) -> void:
	var r: Dictionary = app.game.net_rules()
	var o: Dictionary = app.game.net_room_options()
	var bags: Array = o.bags
	var garbage: Array = o.garbage
	var damage: Array = o.damage
	var maps: Array = o.maps
	var bag_i := bags.find_custom(func(b: Dictionary) -> bool: return b.id == r.randomizer)
	var garbage_i := garbage.find_custom(func(g: Dictionary) -> bool: return g.id == r.garbage)
	var map_i := maps.find_custom(func(m: Dictionary) -> bool: return m.name == r.map_name)
	var live: bool = r.live
	var box := Box.new("Rules · from the next round" if live else "Rules", false, compact)
	if not r.editable:
		var value := func(t: String) -> Label: return Style.label(t, 15, Style.INK, Style.SANS, 600)
		box.body.add_child(Kit.row("Passthrough", value.call("Zero" if int(app.net.get("passthrough", 0)) == RiceltrisGame.PASSTHROUGH_ZERO else "Full"), "", compact))
		box.body.add_child(Kit.row("Piece bag", value.call(bags[bag_i].name if bag_i >= 0 else str(r.randomizer)), "", compact))
		box.body.add_child(Kit.row("Damage", value.call("%d%%" % r.attack_percent), "", compact))
		box.body.add_child(Kit.row("Garbage", value.call(garbage[garbage_i].name if garbage_i >= 0 else str(r.garbage)), "", compact))
		box.body.add_child(Kit.row("Map", value.call(r.map_name), "", compact))
		box.body.add_child(Kit.gap(8))
		box.body.add_child(Kit.muted("Only the host can change these.", 14))
		body.add_child(box)
		return
	var change := func(key: String, v: Variant) -> void:
		var next := {"randomizer": r.randomizer, "attack_percent": r.attack_percent, "garbage": r.garbage, "map": r.map}
		next[key] = v
		_rules_error = app.game.net_set_rules(next.randomizer, next.attack_percent, next.garbage, next.map)
		rebuild()
	if r.map != _map_seen:
		_map_seen = r.map
		_map_draft = r.map
	box.body.add_child(Kit.row("Piece bag", Kit.seg(bags.map(func(b: Dictionary) -> String: return b.name), bag_i,
		func(i: int) -> void: change.call("randomizer", bags[i].id)), "", compact))
	var dmg := _stepper(0, damage.size() - 1, maxi(0, damage.find(int(r.attack_percent))), 1,
		func(v: float) -> String: return "%d%%" % damage[int(v)], func(v: float) -> void: change.call("attack_percent", damage[int(v)]), Callable())
	box.body.add_child(Kit.row("Damage", dmg, "lines sent per attack", compact))
	box.body.add_child(Kit.row("Garbage", Kit.seg(garbage.map(func(g: Dictionary) -> String: return g.name), garbage_i,
		func(i: int) -> void: change.call("garbage", garbage[i].id)), garbage[garbage_i].about if garbage_i >= 0 else "", compact))
	var map := _stepper(-1 if map_i < 0 else 0, maps.size() - 1, map_i, 1,
		func(v: float) -> String: return "Custom" if v < 0 else str(maps[int(v)].name),
		func(v: float) -> void:
			if v >= 0:
				_map_draft = maps[int(v)].text
				change.call("map", maps[int(v)].text), Callable())
	map.custom_minimum_size.x = 210
	box.body.add_child(Kit.row("Map", map, "rows on every board at the start", compact))
	var edit := TextEdit.new()
	edit.text = _map_draft
	edit.placeholder_text = "one row per line, bottom row last\n. empty   # garbage   IJLOSTZ coloured\n#########.\n####.#####"
	edit.custom_minimum_size = Vector2(0, 132)
	edit.add_theme_font_override("font", Style.font(Style.MONO, 500))
	edit.add_theme_font_size_override("font_size", 13)
	edit.add_theme_stylebox_override("normal", Style.box(Style.PAPER, Style.INK, 1, Vector2(10, 8)))
	edit.add_theme_stylebox_override("focus", Style.box(Style.PAPER, Style.INK, 2, Vector2(10, 8)))
	edit.add_theme_color_override("font_color", Style.INK)
	edit.add_theme_color_override("font_placeholder_color", Style.MUTE)
	edit.add_theme_color_override("caret_color", Style.INK)
	edit.text_changed.connect(func() -> void: _map_draft = edit.text)
	box.body.add_child(Kit.gap(10))
	box.body.add_child(edit)
	box.body.add_child(Kit.bar([Kit.btn("Use this map", func() -> void: change.call("map", _map_draft), Kit.PRIMARY, compact),
		Kit.btn("Copy", func() -> void: DisplayServer.clipboard_set(r.map), "", compact)], 10))
	if _rules_error != "":
		var err := Style.label(_rules_error, 14, Style.RED, Style.SANS, 600)
		err.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		box.body.add_child(Kit.gap(8))
		box.body.add_child(err)
	body.add_child(box)


func _build_lan() -> void:
	_head("Local network", "LAN", "Play a friend on the same network, a VPN (WireGuard, Tailscale) or through a forwarded port. No server: the host shows one room code, paste it and you're in.")
	var st: Dictionary = app.net
	var active: bool = st.get("active", false)
	var err := Style.label(app.net_error, 15, Style.RED, Style.SANS, 600)
	err.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	if not active and app.net_role in ["", "join"] and app.net_code == "" and not app.net_lite:
		var you := Box.new("You")
		you.body.add_child(Kit.row("Name", _text_field(app.cfg.name, "Player", func(t: String) -> void: app.set_setting("name", t.strip_edges())), "shown to your opponent"))
		you.body.add_child(Kit.row("Passthrough", Kit.seg(["Full", "Zero"], int(app.cfg.passthrough), func(i: int) -> void:
			app.set_setting("passthrough", i)
			rebuild()), "Full: attacks fired together both land"))
		if RiceltrisGame.net_native():
			you.body.add_child(Kit.row("Host port", _text_field(str(app.cfg.host_port) if int(app.cfg.host_port) > 0 else "", "random", func(t: String) -> void:
				app.set_setting("host_port", clampi(int(t), 0, 65535) if t.is_valid_int() else 0)), "forward this UDP port to play over the internet"))
			you.body.add_child(Kit.row("Public IP", _text_field(app.cfg.public_ip, "LAN only", func(t: String) -> void: app.set_setting("public_ip", t.strip_edges())),
				"your router's internet address; VPN addresses are added automatically"))
		else:
			you.body.add_child(Kit.row("Your address", _text_field(app.cfg.public_ip, "optional", func(t: String) -> void: app.set_setting("public_ip", t.strip_edges())),
				"your VPN IP (WireGuard, Tailscale) when both players are in browsers"))
		_page.add_child(you)
		var cols := BoxContainer.new()
		cols.vertical = narrow()
		cols.add_theme_constant_override("separation", 16)
		var host := Box.new("Host")
		host.body.add_child(Kit.muted("Open a room and send your friend the code it shows.", 15))
		host.body.add_child(Kit.bar([Kit.btn("Host a room", func() -> void:
			app.net_host()
			rebuild(), Kit.PRIMARY)], 12))
		cols.add_child(host)
		var join := Box.new("Join")
		join.body.add_child(Kit.muted("Paste the room code the host sent you." + (" Desktop and terminal hosts also accept IP:port." if RiceltrisGame.net_native() else ""), 15))
		join.body.add_child(Kit.gap(10))
		join.body.add_child(_paste("RT1-… or IP:port" if RiceltrisGame.net_native() else "RT1-…", "Join", func(c: String) -> void: app.net_join(c)))
		if app.net_error != "":
			join.body.add_child(Kit.gap(8))
			join.body.add_child(err)
		cols.add_child(join)
		_page.add_child(cols)
		if not RiceltrisGame.net_native():
			_page.add_child(Kit.muted("Over the internet, a desktop or terminal player with a forwarded port has to host; browsers can join them.", 14))
		return
	var box := Box.new("Room")
	if app.net_role == "host" and (not active or st.get("phase", "connecting") == "connecting"):
		box.title = "Hosting"
		if RiceltrisGame.net_native():
			box.body.add_child(_step(1, "Send this code to your friend; they paste it and are in"))
			box.body.add_child(Kit.gap(10))
			box.body.add_child(_code_row(app.net_code) if app.net_code != "" else Kit.muted("Preparing a code…", 15))
			if app.net_addresses != "":
				box.body.add_child(Kit.gap(10))
				box.body.add_child(Kit.muted("Desktop and terminal players can also type an address: %s" % app.net_addresses, 14))
			box.body.add_child(Kit.gap(12))
			box.body.add_child(Kit.muted("Waiting for your friend to join…", 15))
		else:
			box.body.add_child(_step(1, "Send this code to your friend"))
			box.body.add_child(Kit.gap(10))
			box.body.add_child(_code_row(app.net_code) if app.net_code != "" else Kit.muted("Preparing a code…", 15))
			box.body.add_child(Kit.gap(16))
			box.body.add_child(_step(2, "Paste the code they send back"))
			box.body.add_child(Kit.gap(10))
			box.body.add_child(_paste("RT1-…", "Connect", func(c: String) -> void: app.net_accept(c)))
	elif app.net_role == "join" and app.net_lite and st.get("phase", "connecting") == "connecting":
		box.title = "Joining"
		box.body.add_child(Kit.muted("Connecting to the host…", 15))
	elif app.net_role == "join" and st.get("phase", "connecting") == "connecting":
		box.title = "Joining"
		box.body.add_child(_step(2, "Send this code back to the host"))
		box.body.add_child(Kit.gap(10))
		box.body.add_child(_code_row(app.net_code) if app.net_code != "" else Kit.muted("Preparing a code…", 15))
		box.body.add_child(Kit.gap(12))
		box.body.add_child(Kit.muted("Waiting for the host to connect…", 15))
	else:
		var phase: String = st.get("phase", "")
		box.title = "Match · %s" % phase.replace("_", " ")
		var text: String = {"waiting": "Connected to %s. Starting…" % st.get("peer_name", ""), "playing": "Playing %s" % st.get("peer_name", ""),
			"round_over": "Round over: %s. Press Retry for a rematch." % st.get("outcome", ""), "closed": "Disconnected: %s" % st.get("reason", "")}.get(phase, phase)
		box.body.add_child(Style.label(text, 18, Style.INK, Style.SANS, 600))
		if active:
			box.body.add_child(Kit.gap(6))
			box.body.add_child(Style.label("Round %d   you %d - %d %s" % [st.round, st.score_you, st.score_them, st.peer_name], 14, Style.MUTE, Style.MONO, 500))
	if app.net_error != "":
		box.body.add_child(Kit.gap(10))
		box.body.add_child(err)
	var buttons: Array = []
	if active and st.get("phase", "") == "playing" and app.has_game_to_resume():
		buttons.append(Kit.btn("Back to the game", func() -> void: app.resume(), Kit.PRIMARY))
	buttons.append(Kit.btn("Leave match" if active else "Cancel", func() -> void:
		app.net_leave()
		_lan_input = ""
		rebuild(), Kit.DANGER))
	box.body.add_child(Kit.bar(buttons))
	_page.add_child(box)
	if app.net_role == "host" or st.get("phase", "connecting") != "connecting":
		_build_rules(_page, false)


func _word_or_number(words: Array, word_value: float) -> Callable:
	return func(text: String) -> float:
		if text.to_lower().strip_edges() in words:
			return word_value
		return Stepper.number(text)
