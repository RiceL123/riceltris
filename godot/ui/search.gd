class_name SearchBox
extends Control

## Ctrl+K: every page, mode and setting in one list, over whatever is on screen.

const ROW_H := 38.0
const HEAD_H := 62.0
const PAD := 6.0
const Light := preload("res://ui/light.gd")
const PAGE_WORDS := {"play": "home menu main", "lan": "multiplayer friend room online host join", "replays": "watch history",
	"scoring": "attack table damage", "about": "credits license version"}

static var _token_run: RegEx
var app: Node
var _items: Array = []
var _hits: Array = []
var _at := 0
var _from: Control
var _panel: Control
var _field: LineEdit
var _scroll: ScrollContainer
var _list: Control


func _init(owner_app: Node) -> void:
	app = owner_app
	visible = false
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_STOP


func _ready() -> void:
	_panel = Control.new()
	_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	_panel.draw.connect(_draw_panel)
	add_child(_panel)
	_field = LineEdit.new()
	_field.placeholder_text = "Search pages and settings"
	_field.add_theme_font_override("font", Style.font(Style.DISPLAY, 600, 1))
	_field.add_theme_font_size_override("font_size", 24)
	_field.add_theme_color_override("font_color", Color.WHITE)
	_field.add_theme_color_override("font_placeholder_color", Color("7e818a"))
	_field.add_theme_color_override("caret_color", Style.YELLOW)
	for st in ["normal", "focus"]:
		_field.add_theme_stylebox_override(st, StyleBoxEmpty.new())
	_field.text_changed.connect(func(_t: String) -> void: _refresh())
	_panel.add_child(_field)
	_scroll = ScrollContainer.new()
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_panel.add_child(_scroll)
	_list = Control.new()
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_list.mouse_filter = Control.MOUSE_FILTER_PASS
	_list.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	_list.draw.connect(_draw_list)
	_list.gui_input.connect(_list_input)
	_scroll.add_child(_list)
	resized.connect(_place)


func open() -> void:
	if visible:
		return
	_from = get_viewport().gui_get_focus_owner()
	_items = _all_items()
	visible = true
	_field.text = ""
	_refresh()
	_field.grab_focus()


func close() -> void:
	if not visible:
		return
	visible = false
	if is_instance_valid(_from) and _from.is_visible_in_tree():
		_from.grab_focus()
	else:
		get_viewport().gui_release_focus()


func _choose(i: int) -> void:
	if i < 0 or i >= _hits.size():
		return
	var run: Callable = _hits[i].run
	if _hits[i].get("stay", false):
		# It is done here: the list shows what it did, and stays open.
		run.call()
		var keep := _at
		_items = _all_items()
		_hits = find(_items, _field.text)
		_at = mini(keep, _hits.size() - 1)
		_place()
		return
	_from = null
	app.close_search()
	run.call()


func _item(label: String, path: String, words: String, value: String, run: Callable) -> Dictionary:
	return {"label": label, "path": path, "words": words, "value": value, "run": run}


func _setting(tab: String, spot: String, label: String, words: String, value := "") -> Dictionary:
	var at := Pages.SETTING_TABS.find_custom(func(t: Array) -> bool: return t[1] == tab)
	return _item(label, "Settings › " + Pages.SETTING_TABS[at][0], words, value, func() -> void: app.jump("settings", tab, spot))


func _all_items() -> Array:
	var c: Dictionary = app.cfg
	var on := func(v: bool) -> String: return "On" if v else "Off"
	var out: Array = []
	if app.has_game_to_resume() and app.pages.is_open():
		out.append(_item("Resume", "Game in progress", "continue back", "", func() -> void: app.resume()))
	for tab in Pages.TABS:
		out.append(_item(Pages.TAB_LABELS[tab], "Page", PAGE_WORDS.get(tab, ""), "", func() -> void: app.jump(tab)))
	for t in Pages.SETTING_TABS:
		out.append(_item(t[0], "Settings", "settings tab", "", func() -> void: app.jump("settings", t[1])))
	for i in app.MODES.size():
		out.append(_item(app.MODES[i].name, "Start a game", "play mode " + app.MODES[i].key, "", func() -> void:
			if app.game.in_replay() or app.game.in_practice():
				app.game.stop_replay()
			app.start_mode(i)))
	out.append_array([
		_setting("handling", "das", "DAS", "delayed auto shift delay before auto-shift", "%d ms" % int(c.das)),
		_setting("handling", "arr", "ARR", "auto repeat rate speed", "%d ms" % int(c.arr) if c.arr > 0 else "instant"),
		_setting("handling", "sdf", "SDF", "soft drop factor speed", "instant" if c.sdf >= app.SDF_INSTANT else "%d×" % int(c.sdf)),
		_setting("handling", "order", "Piece order", "7-bag 14-bag random randomizer", Pages.RANDOMIZERS[int(c.randomizer)]),
		_setting("handling", "share", "Share a code", "export copy settings code backup config transfer send friend"),
		_setting("handling", "use-code", "Use a code", "import paste load settings config restore"),
		_setting("controls", "hud", "Input display", "show pressed keys buttons overlay hud", on.call(c.input_hud)),
	])
	for id in app.SHORTCUTS:
		out.append(_setting("controls", "shortcut-" + id, app.SHORTCUT_LABELS[id] + " shortcut", "key binding hotkey", app.shortcut_text(id)))
	for action in app.ACTION_ORDER:
		var keys: Array[String] = []
		for e in InputMap.action_get_events(action):
			if not app.is_pad(e):
				keys.append(app.event_label(e))
		out.append(_setting("controls", "bind-" + action, app.ACTION_LABELS[action], "key binding keyboard controller button rebind", "  ".join(keys)))
	out.append_array([
		_setting("controls", "reset", "Reset controls", "default bindings keys"),
		_setting("bot", "pace", "Pace", "bot turn-based real-time", "Turn-based" if c.bot_turn_based else "Real-time"),
		_setting("bot", "speed", "Bot speed", "pps pieces per second", "%.1f pps" % c.bot_pps),
		_setting("bot", "think", "Think", "bot pause delay before move", "%d ms" % int(c.bot_think)),
	])
	for p in app.BOT_PARAMS:
		out.append(_setting("bot", "bot-" + p[0], p[1], "bot engine weight " + p[5]))
	var pack := str(c.sound_pack)
	var voiced := pack == "" or pack.begins_with("voice:")
	out.append_array([
		_setting("sound", "volume", "Volume", "audio mute loud quiet", "%d%%" % int(c.volume) if c.volume > 0 else "muted"),
		_setting("sound", "voice", "Voice", "audio synth sounds", "" if not voiced else ("Classic" if pack == "" else pack.trim_prefix("voice:"))),
		_setting("sound", "pack", "Sound pack", "audio import files tetr.io", "None" if voiced else pack),
		_setting("skin", "theme", "Theme", "look style design appearance menu system dark light mode", str(app.THEMES[app.theme_index(app.theme_choice())][1])),
	])
	# Each theme as a result of its own, straight after the setting, that switches to it without leaving the search.
	for t: Array in app.THEMES:
		var id: String = t[0]
		var words := "switch change look appearance mode" + (" auto automatic os device" if id == "system" else "")
		var it := _item("Theme: " + str(t[1]), "Theme", words, "Current" if id == app.theme_choice() else "", func() -> void: app.pick_theme(id))
		it.stay = true
		out.append(it)
	out.append_array([
		_setting("skin", "shake", "Board shake", "screen effects motion", on.call(c.shake)),
		_setting("skin", "effects", "Clear effects", "particles pixel bursts", on.call(c.effects)),
		_setting("skin", "parallax", "Menu parallax", "motion tilt 3d depth turn perspective animation", on.call(c.parallax)),
		_setting("skin", "versus_intro", "Versus intro", "announcement vs versus opponent cold clear bot countdown animation",
			on.call(c.versus_intro)),
		_setting("skin", "skin", "Block skin", "theme colors colours import image tetr.io jstris", str(app.skin_data(c.skin).get("name", c.skin))),
		_item("Player name", "Play", "nickname username", app.player_name(), func() -> void: app.jump("play", "", "name")),
	])
	return out


static func _rank(item: Dictionary, word: String, near := {}) -> int:
	var label := " " + str(item.label).to_lower()
	var rest := (" %s %s" % [item.path, item.words]).to_lower()
	if label.begins_with(" " + word):
		return 0
	if label.contains(" " + word):
		return 1
	if label.contains(word):
		return 2
	if rest.contains(" " + word):
		return 3
	if rest.contains(word):
		return 4
	# A word that matches nowhere may be a typo of one of the item's words: in its label first, then the rest.
	var allowed := _typos_allowed(word)
	if allowed == 0:
		return -1
	if not item.has("tokens"):
		item.tokens = [_tokens(str(item.label)), _tokens("%s %s" % [item.path, item.words])]
	if not near.has(word):
		near[word] = {}
	var seen: Dictionary = near[word]
	for t: String in item.tokens[0]:
		if _near(word, t, allowed, seen):
			return 5
	for t: String in item.tokens[1]:
		if _near(word, t, allowed, seen):
			return 6
	return -1


## How many slips a word may have and still count: none under four letters, one up to seven, two from eight.
static func _typos_allowed(word: String) -> int:
	if word.length() < 4:
		return 0
	return 1 if word.length() < 8 else 2


## The runs of letters and digits in a text, lowercased, which a typo is weighed against.
static func _tokens(text: String) -> PackedStringArray:
	if _token_run == null:
		_token_run = RegEx.create_from_string("[\\p{L}\\p{N}]+")
	var out := PackedStringArray()
	for m in _token_run.search_all(text.to_lower()):
		out.append(m.get_string())
	return out


## A word is near a token when it is a few slips from the whole token or from its start, so "skuff" finds Scuffed.
## The same words turn up in many items, so each answer is kept in seen, by token, for the rest of the search.
static func _near(word: String, token: String, allowed: int, seen: Dictionary) -> bool:
	if seen.has(token):
		return seen[token]
	var w := word.to_utf32_buffer().to_int32_array()
	var t := token.to_utf32_buffer().to_int32_array()
	var yes := t.size() > w.size() and _distance(w, t.slice(0, w.size()), allowed) <= allowed
	yes = yes or _distance(w, t, allowed) <= allowed
	seen[token] = yes
	return yes


## Edits between two words, a swap of two letters side by side counting as one, and more than enough once past the limit.
static func _distance(a: PackedInt32Array, b: PackedInt32Array, limit: int) -> int:
	var n := a.size()
	var m := b.size()
	if absi(n - m) > limit:
		return limit + 1
	var w := m + 1
	var d := PackedInt32Array()
	d.resize((n + 1) * w)
	for j in m + 1:
		d[j] = j
	for i in range(1, n + 1):
		d[i * w] = i
		var low := i
		for j in range(1, m + 1):
			var cost := 0 if a[i - 1] == b[j - 1] else 1
			var v := mini(mini(d[(i - 1) * w + j] + 1, d[i * w + j - 1] + 1), d[(i - 1) * w + j - 1] + cost)
			if i > 1 and j > 1 and a[i - 1] == b[j - 2] and a[i - 2] == b[j - 1]:
				v = mini(v, d[(i - 2) * w + j - 2] + 1)
			d[i * w + j] = v
			low = mini(low, v)
		if low > limit:
			return limit + 1
	return d[n * w + m]


## Best matches first. When nothing matches outright, letters in order will do: "mvl" still finds Move left.
static func find(items: Array, query: String) -> Array:
	var words := query.to_lower().split(" ", false)
	if words.is_empty():
		return items
	var scored: Array = []
	var near := {}
	for i in items.size():
		var total := 0
		for w in words:
			var r := _rank(items[i], w, near)
			if r < 0:
				total = -1
				break
			total += r
		if total >= 0:
			scored.append([total, i])
	scored.sort()
	if not scored.is_empty():
		return scored.map(func(s: Array) -> Dictionary: return items[s[1]])
	var letters := "".join(words)
	return items.filter(func(item: Dictionary) -> bool: return letters.is_subsequence_of(str(item.label).to_lower()))


func _refresh() -> void:
	_hits = find(_items, _field.text)
	_at = 0
	_scroll.scroll_vertical = 0
	_place()


func _place() -> void:
	if not _panel:
		return
	var w := minf(660.0, size.x - 24.0)
	var body := _hits.size() * ROW_H if not _hits.is_empty() else ROW_H
	var list_h := minf(body, floorf(minf(size.y * 0.56, 480.0)))
	_panel.position = Vector2((size.x - w) / 2.0, size.y * 0.11).floor()
	_panel.size = Vector2(w, HEAD_H + list_h + PAD * 2)
	_field.position = Vector2(54, 4)
	_field.size = Vector2(w - 54 - 58, HEAD_H - 4)
	_scroll.position = Vector2(PAD, HEAD_H + PAD)
	_scroll.size = Vector2(w - PAD * 2, list_h)
	_list.custom_minimum_size.y = _hits.size() * ROW_H
	_panel.queue_redraw()
	_list.queue_redraw()
	queue_redraw()


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color(0.04, 0.043, 0.051, 0.62))
	var ink := Color.BLACK if Style.light else Color.WHITE
	if _field.get_theme_color("font_color") != ink:
		_field.add_theme_color_override("font_color", ink)
		_field.add_theme_color_override("caret_color", Style.INK if Style.light else Style.YELLOW)
		_field.add_theme_color_override("font_placeholder_color", Light.OFF if Style.light else Color("7e818a"))


func _draw_panel() -> void:
	var r := Rect2(Vector2.ZERO, _panel.size)
	if Style.light:
		_draw_light_panel(r)
		return
	_panel.draw_rect(r, Style.INK)
	_panel.draw_rect(Rect2(0.5, 0.5, r.size.x - 1, r.size.y - 1), Style.INK_LINE, false, 1.0)
	_panel.draw_rect(Rect2(0, 0, r.size.x, 4), Style.YELLOW)
	_panel.draw_rect(Rect2(1, HEAD_H, r.size.x - 2, 1), Style.INK_3)
	var mid := (HEAD_H + 4) / 2.0
	Icons.line(_panel, "search", Rect2(18, mid - 13, 26, 26), Style.YELLOW, 2.0)
	var key := Rect2(r.size.x - 18 - 34, mid - 11, 34, 22)
	_panel.draw_rect(key, Style.INK_3)
	Style.text(_panel, Vector2(key.position.x, mid + Style.baseline(11, Style.MONO, 600)), "Esc", 11, Color("d9d8d2"), Style.MONO, 600, 0.0,
		HORIZONTAL_ALIGNMENT_CENTER, key.size.x)
	if _hits.is_empty():
		Style.text(_panel, Vector2(18, HEAD_H + PAD + ROW_H / 2.0 + Style.baseline(14)), "Nothing matches “%s”." % _field.text.strip_edges(), 14,
			Style.MUTE_ON_INK, Style.SANS, 500, 0.0, HORIZONTAL_ALIGNMENT_LEFT, r.size.x - 36)


## The light theme's box: paper, the list on it in black, the one selected on an accent pill.
func _draw_light_panel(r: Rect2) -> void:
	Light.paper(_panel, Light.rounded(r, 22))
	_panel.draw_rect(Rect2(18, HEAD_H, r.size.x - 36, 1), Light.RULE)
	var mid := HEAD_H / 2.0 + 2.0
	Light.disc(_panel, Vector2(31, mid), 18, Light.INK)
	Icons.line(_panel, "search", Rect2(21, mid - 10, 20, 20), Color.WHITE, 2.4)
	var kw := Light.chip_width("Esc", 11, 9)
	Light.chip(_panel, Rect2(r.size.x - 18 - kw, mid - 12, kw, 24), "Esc", 11, Light.INK, Color(0, 0, 0, 0), Light.INK)
	if _hits.is_empty():
		Style.text(_panel, Vector2(18, HEAD_H + PAD + ROW_H / 2.0 + Style.baseline(14)), "Nothing matches “%s”." % _field.text.strip_edges(), 14,
			Light.GRAPH, Style.SANS, 500, 0.0, HORIZONTAL_ALIGNMENT_LEFT, r.size.x - 36)


func _draw_list() -> void:
	var w := _list.size.x
	if Style.light:
		for i in _hits.size():
			var hit: Dictionary = _hits[i]
			var y := i * ROW_H
			if i == _at:
				Light.fill(_list, Light.pill_shape(Rect2(0, y + 2, w, ROW_H - 4)), Light.ACCENT)
			var mid := y + ROW_H / 2.0
			var label: String = str(hit.label).to_upper()
			Style.text(_list, Vector2(16, mid + Style.baseline(17, Style.DISPLAY, 700)), label, 17, Light.INK, Style.DISPLAY, 700)
			var small := mid + Style.baseline(12) + 1
			var x := 28 + Style.text_width(label, 17, Style.DISPLAY, 700)
			var vw := minf(180.0, Style.text_width(hit.value, 12))
			if vw > 0:
				Style.text(_list, Vector2(w - 16 - vw, small), hit.value, 12, Light.INK, Style.SANS, 500, 0.0, HORIZONTAL_ALIGNMENT_LEFT, vw + 1)
			var room := w - 30 - vw - x
			if room > 20:
				Style.text(_list, Vector2(x, small), hit.path, 12, Light.GRAPH, Style.SANS, 500, 0.0, HORIZONTAL_ALIGNMENT_LEFT, room)
		return
	for i in _hits.size():
		var hit: Dictionary = _hits[i]
		var y := i * ROW_H
		var on := i == _at
		if on:
			_list.draw_rect(Rect2(0, y, w, ROW_H), Style.YELLOW)
		var mid := y + ROW_H / 2.0
		var label: String = str(hit.label).to_upper()
		Style.text(_list, Vector2(12, mid + Style.baseline(18, Style.DISPLAY, 700)), label, 18, Style.INK if on else Style.TEXT, Style.DISPLAY, 700, 0.08)
		var small := mid + Style.baseline(12, Style.MONO) + 1
		var x := 26 + Style.text_width(label, 18, Style.DISPLAY, 700, 0.08)
		var vw := minf(180.0, Style.text_width(hit.value, 12, Style.MONO))
		if vw > 0:
			Style.text(_list, Vector2(w - 14 - vw, small), hit.value, 12, Style.INK if on else Color("d9d8d2"), Style.MONO, 500, 0.0,
				HORIZONTAL_ALIGNMENT_LEFT, vw + 1)
		var room := w - 28 - vw - x
		if room > 20:
			Style.text(_list, Vector2(x, small), hit.path, 12, Style.INK if on else Style.MUTE_ON_INK, Style.MONO, 500, 0.0,
				HORIZONTAL_ALIGNMENT_LEFT, room)


func _set_at(i: int) -> void:
	if i != _at:
		_at = i
		_list.queue_redraw()


func _move(d: int) -> void:
	if _hits.is_empty():
		return
	_set_at((_at + d + _hits.size()) % _hits.size())
	var top := int(_at * ROW_H)
	_scroll.scroll_vertical = clampi(_scroll.scroll_vertical, top + int(ROW_H - _scroll.size.y), top)


func _list_input(e: InputEvent) -> void:
	if not e is InputEventMouse:
		return
	var i := int(e.position.y / ROW_H)
	if i < 0 or i >= _hits.size():
		return
	if e is InputEventMouseMotion:
		_set_at(i)
	elif e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT and not e.pressed:
		_choose(i)


func _gui_input(e: InputEvent) -> void:
	if e is InputEventMouseButton and e.pressed and e.button_index == MOUSE_BUTTON_LEFT:
		app.close_search()
		accept_event()


func _input(e: InputEvent) -> void:
	if not visible:
		return
	if app.is_pad(e):
		get_viewport().set_input_as_handled()
		_pad(e)
		return
	if not (e is InputEventKey and e.pressed):
		return
	match e.physical_keycode if e.physical_keycode != KEY_NONE else e.keycode:
		KEY_UP: _move(-1)
		KEY_DOWN: _move(1)
		KEY_ENTER, KEY_KP_ENTER:
			if e.echo:
				return
			_choose(_at)
		KEY_ESCAPE: app.close_search()
		KEY_TAB: pass
		_: return
	get_viewport().set_input_as_handled()


func steer(d: int) -> void:
	if d != 0:
		_move(d)


func _pad(e: InputEvent) -> void:
	if e is InputEventJoypadButton and e.pressed:
		match e.button_index:
			JOY_BUTTON_A: _choose(_at)
			JOY_BUTTON_B, JOY_BUTTON_START: app.close_search()
