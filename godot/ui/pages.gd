class_name Pages
extends CanvasLayer

const MODE_CARDS := [
	["40L Sprint", "Clear 40 lines as fast as you can", 1],
	["Cheese 10", "Dig through 10 garbage rows", 3],
	["Cheese 18", "Dig through 18 garbage rows", 5],
	["Cheese 100", "A hundred rows of garbage", 2],
	["Zen", "No goal, no clock pressure", 6],
	["Versus", "Battle Cold Clear, garbage and all", 7],
]
const RANDOMIZERS := ["7-bag", "14-bag", "Random"]
const TABS := ["play", "replays", "scoring", "settings", "about"]
const TAB_LABELS := {"play": "Play", "replays": "Replays", "scoring": "Scoring", "settings": "Settings", "about": "About"}
const SETTING_TABS := ["Handling", "Controls", "Cold Clear", "Sound & Skin"]
const NODE_LADDER := [0, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 250000, 500000, 1000000]
const MAX_WIDTH := 980.0

var app: Node
var current := "play"
var settings_tab := 0
var capture_action := ""
var capture_kind := "key"

var _root: Control
var _bar: PanelContainer
var _title: Label
var _nav := {}
var _resume: Button
var _margin: MarginContainer
var _scroll: ScrollContainer
var _page: VBoxContainer
var _bind_buttons := {}
var _diagrams: Array = []
var _lan_input := ""
var _bot_steppers := {}


func _init(owner_app: Node) -> void:
	app = owner_app
	layer = 10


func _ready() -> void:
	_root = Control.new()
	_root.theme = Style.theme()
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(_root)
	var bg := ColorRect.new()
	bg.color = Style.BG
	bg.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.add_child(bg)
	var column := VBoxContainer.new()
	column.set_anchors_preset(Control.PRESET_FULL_RECT)
	column.add_theme_constant_override("separation", 0)
	_root.add_child(column)
	column.add_child(_top_bar())
	_scroll = ScrollContainer.new()
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.follow_focus = true
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(_scroll)
	_margin = MarginContainer.new()
	_margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scroll.add_child(_margin)
	get_viewport().size_changed.connect(_on_resize)
	_on_resize()


func _top_bar() -> Control:
	var bar := PanelContainer.new()
	_bar = bar
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	bar.add_child(row)
	row.add_child(_wordmark())
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(spacer)
	var group := ButtonGroup.new()
	for tab in TABS:
		var b := Button.new()
		b.text = TAB_LABELS[tab]
		b.toggle_mode = true
		b.button_group = group
		b.add_theme_stylebox_override("normal", Style.box(Color(0, 0, 0, 0)))
		b.add_theme_stylebox_override("hover", Style.box(Style.RAISED))
		b.add_theme_stylebox_override("pressed", Style.box(Style.RAISED))
		b.add_theme_color_override("font_color", Style.MUTED)
		b.add_theme_color_override("font_pressed_color", Style.ACCENT)
		b.add_theme_color_override("font_hover_pressed_color", Style.ACCENT)
		b.add_theme_font_override("font", Style.font(600))
		b.pressed.connect(func(): show_page(tab))
		row.add_child(b)
		_nav[tab] = b
	_resume = Button.new()
	_resume.text = "Resume"
	_resume.add_theme_stylebox_override("normal", Style.box(Style.ACCENT))
	_resume.add_theme_stylebox_override("hover", Style.box(Style.ACCENT.lightened(0.15)))
	_resume.add_theme_color_override("font_color", Style.ACCENT_TEXT)
	_resume.add_theme_color_override("font_hover_color", Style.ACCENT_TEXT)
	_resume.add_theme_font_override("font", Style.font(700))
	_resume.pressed.connect(func(): app.resume())
	row.add_child(_resume)
	return bar


func _wordmark() -> Control:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	var mark := Control.new()
	mark.custom_minimum_size = Vector2(26, 26)
	mark.draw.connect(func():
		var s := 8.0
		for c in [[0, 1, 6], [1, 1, 6], [2, 1, 6], [1, 0, 6]]:
			mark.draw_rect(Rect2(c[0] * s + 1, c[1] * s + 5, s - 1, s - 1), Style.ACCENT))
	row.add_child(mark)
	_title = Style.label("riceltris", 22, Style.TEXT, 700)
	row.add_child(_title)
	return row


func _on_resize() -> void:
	var w := get_viewport().get_visible_rect().size.x
	var side := maxf(16.0, (w - MAX_WIDTH) / 2.0)
	_margin.add_theme_constant_override("margin_left", int(side))
	_margin.add_theme_constant_override("margin_right", int(side))
	_margin.add_theme_constant_override("margin_top", 28)
	_margin.add_theme_constant_override("margin_bottom", 40)
	var compact := narrow()
	_title.visible = not compact
	_bar.add_theme_stylebox_override("panel", Style.box(Style.SURFACE, Style.LINE, 0, Vector2(8 if compact else 20, 10)))
	for tab in _nav:
		var b: Button = _nav[tab]
		b.add_theme_font_size_override("font_size", 14 if compact else 16)
		for st in ["normal", "hover", "pressed"]:
			var box: StyleBoxFlat = b.get_theme_stylebox(st).duplicate()
			box.content_margin_left = 8 if compact else 14
			box.content_margin_right = 8 if compact else 14
			b.add_theme_stylebox_override(st, box)
	if visible:
		_build()


func narrow() -> bool:
	return get_viewport().get_visible_rect().size.x < 720


func open(page := "") -> void:
	visible = true
	show_page(page if page != "" else current)


func show_page(page: String) -> void:
	current = page
	(_nav[page if _nav.has(page) else "play"] as Button).button_pressed = true
	_resume.visible = app.has_game_to_resume()
	_build()
	_focus_first.call_deferred()


func cycle_tab(d: int) -> void:
	show_page(TABS[(TABS.find(current) + d + TABS.size()) % TABS.size()])


func back() -> void:
	if capture_action != "":
		capture_action = ""
		_refresh_binds()
	elif current == "lan" and not app.net.get("active", false):
		show_page("play")
	elif current != "play" and current != "lan":
		show_page("play")
	elif app.has_game_to_resume():
		app.resume()


func _focus_first() -> void:
	for c in _page.find_children("*", "Button", true, false):
		if (c as Button).focus_mode != Control.FOCUS_NONE and not (c as Button).disabled and c.is_visible_in_tree():
			(c as Button).grab_focus()
			return


func _build() -> void:
	if _page:
		_margin.remove_child(_page)
		_page.queue_free()
	_bind_buttons = {}
	_diagrams = []
	_bot_steppers = {}
	_page = VBoxContainer.new()
	_page.add_theme_constant_override("separation", 14)
	_margin.add_child(_page)
	match current:
		"play": _build_play()
		"replays": _build_replays()
		"settings": _build_settings()
		"scoring": _build_scoring()
		"lan": _build_lan()
		"about": _build_about()
	_scroll.scroll_vertical = 0


func _heading(text: String, sub := "") -> void:
	_page.add_child(Style.label(text, 34, Style.TEXT, 700))
	if sub != "":
		var l := Style.label(sub, 16, Style.MUTED, 400)
		l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_page.add_child(l)


func _section(text: String, parent: Control = null) -> void:
	var l := Style.label(text.to_upper(), 13, Style.MUTED, 700)
	var gap := Control.new()
	gap.custom_minimum_size.y = 6
	(parent if parent else _page).add_child(gap)
	(parent if parent else _page).add_child(l)


func _segmented(labels: Array, selected: int, on_pick: Callable) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	var group := ButtonGroup.new()
	for i in labels.size():
		var b := Button.new()
		b.text = labels[i]
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = i == selected
		b.custom_minimum_size.x = 96
		b.pressed.connect(func(): on_pick.call(i))
		row.add_child(b)
	return row


func _build_play() -> void:
	_heading("Play")
	if app.has_game_to_resume():
		_page.add_child(_card("Continue", app.resume_summary(), Style.ACCENT, func(): app.resume(), true))
	var grid := GridContainer.new()
	grid.columns = 1 if narrow() else 3
	grid.add_theme_constant_override("h_separation", 12)
	grid.add_theme_constant_override("v_separation", 12)
	_page.add_child(grid)
	for i in MODE_CARDS.size():
		var m: Array = MODE_CARDS[i]
		grid.add_child(_card(m[0], m[1], Style.PIECES[m[2]], func(): app.start_mode(i), int(app.cfg.mode) == i))
	_section("Against a friend")
	var lan := GridContainer.new()
	lan.columns = 1 if narrow() else 3
	_page.add_child(lan)
	var live: bool = app.net.get("active", false)
	lan.add_child(_card("LAN Match", "Back to your match" if live else "Same network, no server: swap two codes", Style.ACCENT, func(): show_page("lan"), live))
	_section("Pieces")
	_page.add_child(_segmented(RANDOMIZERS, int(app.cfg.randomizer), func(i):
		app.set_setting("randomizer", i)))


func refresh(page: String) -> void:
	if visible and current == page:
		_build()


func _code_box(code: String) -> Control:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	var field := LineEdit.new()
	field.text = code
	field.editable = false
	field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	field.add_theme_font_override("font", Style.font(600))
	field.add_theme_stylebox_override("read_only", Style.box(Style.FIELD, Style.ACCENT, 1, Vector2(12, 10)))
	field.add_theme_color_override("font_uneditable_color", Style.ACCENT)
	field.focus_entered.connect(func(): field.select_all())
	row.add_child(field)
	var copy := Button.new()
	copy.text = "Copy"
	copy.pressed.connect(func():
		DisplayServer.clipboard_set(code)
		copy.text = "Copied")
	row.add_child(copy)
	return row


func _paste_row(placeholder: String, action: String, on_submit: Callable) -> Control:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	var field := LineEdit.new()
	field.placeholder_text = placeholder
	field.text = _lan_input
	field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	field.add_theme_stylebox_override("normal", Style.box(Style.FIELD, Style.LINE, 1, Vector2(12, 10)))
	field.add_theme_stylebox_override("focus", Style.box(Style.FIELD, Style.ACCENT, 1, Vector2(12, 10)))
	field.text_changed.connect(func(t): _lan_input = t)
	row.add_child(field)
	var go := Button.new()
	go.text = action
	go.add_theme_stylebox_override("normal", Style.box(Style.ACCENT))
	go.add_theme_stylebox_override("hover", Style.box(Style.ACCENT.lightened(0.15)))
	go.add_theme_color_override("font_color", Style.ACCENT_TEXT)
	go.add_theme_color_override("font_hover_color", Style.ACCENT_TEXT)
	var submit := func():
		var code := field.text.strip_edges()
		if code != "":
			on_submit.call(code)
			_lan_input = ""
			_build()
	go.pressed.connect(submit)
	field.text_submitted.connect(func(_t): submit.call())
	row.add_child(go)
	return row


func _text_field(value: String, placeholder: String, on_change: Callable) -> LineEdit:
	var field := LineEdit.new()
	field.text = value
	field.placeholder_text = placeholder
	field.custom_minimum_size.x = 200
	field.add_theme_stylebox_override("normal", Style.box(Style.FIELD, Style.LINE, 1, Vector2(12, 8)))
	field.add_theme_stylebox_override("focus", Style.box(Style.FIELD, Style.ACCENT, 1, Vector2(12, 8)))
	field.text_changed.connect(on_change)
	return field


func _step(n: int, text: String) -> Label:
	return Style.label("%d   %s" % [n, text], 16, Style.TEXT, 600)


func _build_lan() -> void:
	_heading("LAN Match", "Play a friend on the same network. Nothing goes through a server: one of you hosts, you swap two codes, done.")
	var st: Dictionary = app.net
	var active: bool = st.get("active", false)
	var panel := PanelContainer.new()
	_page.add_child(panel)
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 12)
	panel.add_child(body)
	if not active and app.net_role == "":
		var g := _grid(body)
		_row(g, "Your name", _text_field(app.cfg.name, "Player", func(t): app.set_setting("name", t)), "shown to your opponent")
		_row(g, "Passthrough", _segmented(["Full", "Zero"], int(app.cfg.passthrough), func(i): app.set_setting("passthrough", i)),
			"Full: attacks fired together both land")
		if RiceltrisGame.net_native():
			_row(g, "Host port", _text_field(str(app.cfg.host_port) if int(app.cfg.host_port) > 0 else "", "random", func(t):
				app.set_setting("host_port", clampi(int(t), 0, 65535) if t.is_valid_int() else 0)), "forward this UDP port to play over the internet")
			_row(g, "Public IP", _text_field(app.cfg.public_ip, "LAN only", func(t): app.set_setting("public_ip", t.strip_edges())),
				"your router's internet address; VPN addresses are added automatically")
		else:
			_row(g, "Your address", _text_field(app.cfg.public_ip, "optional", func(t): app.set_setting("public_ip", t.strip_edges())),
				"your VPN IP (WireGuard, Tailscale) when both players are in browsers")
			var note := Style.label("Over the internet, a desktop or terminal player with a forwarded port has to host; browsers can join them.", 14, Style.MUTED, 400)
			note.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			body.add_child(note)
		var choose := HBoxContainer.new()
		choose.add_theme_constant_override("separation", 12)
		body.add_child(choose)
		choose.add_child(_card("Host", "Get a code to send to your friend", Style.PIECES[1], func():
			app.net_host()
			_build()))
		choose.add_child(_card("Join", "Paste the code your friend sent", Style.PIECES[3], func():
			app.net_role = "join"
			app.net_code = ""
			_build()))
	elif app.net_role == "host" and st.get("phase", "connecting") == "connecting" or app.net_role == "host" and not active:
		if RiceltrisGame.net_native():
			body.add_child(_step(1, "Send this code to your friend; they paste it and are in"))
			body.add_child(_code_box(app.net_code) if app.net_code != "" else Style.label("Preparing a code…", 15, Style.MUTED, 500))
			if app.net_addresses != "":
				var by_address := Style.label("Desktop and terminal players can also type an address: %s" % app.net_addresses, 14, Style.MUTED, 400)
				by_address.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
				body.add_child(by_address)
			body.add_child(Style.label("Waiting for your friend to join…", 15, Style.MUTED, 500))
		else:
			body.add_child(_step(1, "Send this code to your friend"))
			body.add_child(_code_box(app.net_code) if app.net_code != "" else Style.label("Preparing a code…", 15, Style.MUTED, 500))
			body.add_child(_step(2, "Paste the code they send back"))
			body.add_child(_paste_row("RT1-…", "Connect", func(c): app.net_accept(c)))
	elif app.net_role == "join" and not active and app.net_code == "" and not app.net_lite:
		body.add_child(_step(1, "Paste the code from the host"))
		body.add_child(_paste_row("RT1-… or IP:port" if RiceltrisGame.net_native() else "RT1-…", "Join", func(c): app.net_join(c)))
	elif app.net_role == "join" and app.net_lite and st.get("phase", "connecting") == "connecting":
		body.add_child(Style.label("Connecting to the host…", 15, Style.MUTED, 500))
	elif app.net_role == "join" and st.get("phase", "connecting") == "connecting":
		body.add_child(_step(2, "Send this code back to the host"))
		body.add_child(_code_box(app.net_code) if app.net_code != "" else Style.label("Preparing a code…", 15, Style.MUTED, 500))
		body.add_child(Style.label("Waiting for the host to connect…", 15, Style.MUTED, 500))
	else:
		var phase: String = st.get("phase", "")
		var text: String = {"waiting": "Connected to %s. Starting…" % st.get("peer_name", ""), "playing": "Playing %s" % st.get("peer_name", ""),
			"round_over": "Round over: %s. Press Retry for a rematch." % st.get("outcome", ""), "closed": "Disconnected: %s" % st.get("reason", "")}.get(phase, phase)
		body.add_child(Style.label(text, 17, Style.TEXT, 600))
		if active:
			body.add_child(Style.label("Round %d   you %d - %d %s" % [st.round, st.score_you, st.score_them, st.peer_name], 15, Style.MUTED, 500))
	if app.net_error != "":
		var err := Style.label(app.net_error, 15, Style.BAD, 500)
		err.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		body.add_child(err)
	if active or app.net_role != "":
		var leave := Button.new()
		leave.text = "Leave match" if active else "Cancel"
		leave.add_theme_color_override("font_color", Style.BAD)
		leave.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		leave.pressed.connect(func():
			app.net_leave()
			_lan_input = ""
			_build())
		body.add_child(leave)


func _card(title: String, sub: String, tint: Color, on_press: Callable, highlight := false) -> Button:
	var b := Button.new()
	b.custom_minimum_size = Vector2(0, 96)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var normal := Style.box(Style.RAISED, tint, 0, Vector2(20, 16))
	normal.border_width_left = 6
	if highlight:
		normal.border_width_top = 1
		normal.border_width_right = 1
		normal.border_width_bottom = 1
	var hover := normal.duplicate()
	hover.bg_color = Style.RAISED.lightened(0.07)
	b.add_theme_stylebox_override("normal", normal)
	b.add_theme_stylebox_override("hover", hover)
	b.add_theme_stylebox_override("pressed", hover)
	b.add_theme_stylebox_override("focus", Style.box(Color(0, 0, 0, 0), Style.ACCENT, 2))
	b.pressed.connect(on_press)
	var vb := VBoxContainer.new()
	vb.set_anchors_preset(Control.PRESET_FULL_RECT)
	vb.offset_left = 24
	vb.offset_top = 16
	vb.offset_right = -16
	vb.add_theme_constant_override("separation", 4)
	vb.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var t := Style.label(title, 22, Style.TEXT, 700)
	var s := Style.label(sub, 14, Style.MUTED, 400)
	s.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	for l in [t, s]:
		l.mouse_filter = Control.MOUSE_FILTER_IGNORE
		vb.add_child(l)
	b.add_child(vb)
	return b


func _build_replays() -> void:
	_heading("Replays", "Every finished round is kept here.")
	var entries: Array = app.replay_entries()
	if entries.is_empty():
		var p := PanelContainer.new()
		p.add_child(Style.label("Nothing yet. Finish a round and it shows up here.", 16, Style.MUTED, 400))
		_page.add_child(p)
		return
	for e in entries:
		var row := PanelContainer.new()
		row.add_theme_stylebox_override("panel", Style.box(Style.RAISED, Style.LINE, 0, Vector2(18, 12)))
		var h := HBoxContainer.new()
		h.add_theme_constant_override("separation", 10)
		row.add_child(h)
		var text := VBoxContainer.new()
		text.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		text.add_theme_constant_override("separation", 2)
		text.add_child(Style.label(e.info.mode, 18, Style.TEXT, 700))
		var detail := Style.label("%s   %s" % [e.info.result, app.ago(e.info.date)], 14, Style.MUTED, 400)
		detail.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		text.add_child(detail)
		h.add_child(text)
		var watch := Button.new()
		watch.text = "Watch"
		watch.add_theme_stylebox_override("normal", Style.box(Style.ACCENT))
		watch.add_theme_stylebox_override("hover", Style.box(Style.ACCENT.lightened(0.15)))
		watch.add_theme_color_override("font_color", Style.ACCENT_TEXT)
		watch.add_theme_color_override("font_hover_color", Style.ACCENT_TEXT)
		watch.pressed.connect(func(): app.watch_replay(e.text))
		h.add_child(watch)
		if OS.has_feature("web"):
			var dl := Button.new()
			dl.text = "Download"
			dl.pressed.connect(func(): app.download_replay(e.file, e.text))
			h.add_child(dl)
		var del := Button.new()
		del.text = "Delete"
		del.add_theme_color_override("font_color", Style.BAD)
		del.pressed.connect(func():
			app.delete_replay(e.file)
			_build())
		h.add_child(del)
		_page.add_child(row)


func _build_settings() -> void:
	_heading("Settings")
	_page.add_child(_segmented(SETTING_TABS, settings_tab, func(i):
		settings_tab = i
		_build()
		_focus_first.call_deferred()))
	var panel := PanelContainer.new()
	_page.add_child(panel)
	var body := VBoxContainer.new()
	body.add_theme_constant_override("separation", 10)
	panel.add_child(body)
	match settings_tab:
		0: _build_handling(body)
		1: _build_controls(body)
		2: _build_bot(body)
		3: _build_sound_skin(body)


func _grid(parent: Control) -> GridContainer:
	var g := GridContainer.new()
	g.columns = 2 if narrow() else 3
	g.add_theme_constant_override("h_separation", 18)
	g.add_theme_constant_override("v_separation", 10)
	parent.add_child(g)
	return g


func _row(g: GridContainer, label: String, control: Control, hint := "") -> void:
	var l := Style.label(label, 16, Style.TEXT, 600)
	l.custom_minimum_size.x = 120
	g.add_child(l)
	g.add_child(control)
	if g.columns == 3:
		g.add_child(Style.label(hint, 14, Style.MUTED, 400))


func _stepper(lo: float, hi: float, value: float, step: float, on_change: Callable) -> Stepper:
	var s := Stepper.new()
	s.lo = lo
	s.hi = hi
	s.step = step
	var decimals := 0 if step >= 1.0 else (1 if step >= 0.1 else 2)
	s.fmt = func(v: float) -> String: return ("%." + str(decimals) + "f") % v
	s.set_value_no_signal(value)
	s.value_changed.connect(on_change)
	return s


func _build_handling(body: Control) -> void:
	var g := _grid(body)
	_row(g, "DAS", _stepper(0, 500, app.cfg.das, 1, func(v): app.set_setting("das", v)), "ms before auto-shift")
	_row(g, "ARR", _stepper(0, 100, app.cfg.arr, 1, func(v): app.set_setting("arr", v)), "ms per column, 0 is instant")
	var sdf := _stepper(1, app.SDF_INSTANT, app.cfg.sdf, 1, func(v): app.set_setting("sdf", v))
	sdf.ladder = app.SDF_STEPS
	sdf.fmt = func(v: float) -> String: return "∞" if v >= app.SDF_INSTANT else "%d×" % int(v)
	sdf.set_value_no_signal(app.cfg.sdf)
	_row(g, "SDF", sdf, "soft drop speed")
	_section("Pieces", body)
	body.add_child(_segmented(RANDOMIZERS, int(app.cfg.randomizer), func(i): app.set_setting("randomizer", i)))


func _build_controls(body: Control) -> void:
	var diagrams := BoxContainer.new()
	diagrams.vertical = narrow()
	diagrams.add_theme_constant_override("separation", 18)
	body.add_child(diagrams)
	var keyboard := InputDiagram.new(false)
	var controller := InputDiagram.new(true)
	keyboard.size_flags_stretch_ratio = 1.6
	diagrams.add_child(keyboard)
	diagrams.add_child(controller)
	_diagrams = [keyboard, controller]
	var g := GridContainer.new()
	g.columns = 4
	g.add_theme_constant_override("h_separation", 8)
	g.add_theme_constant_override("v_separation", 8)
	body.add_child(g)
	for h in ["", "Keyboard", "Controller", ""]:
		g.add_child(Style.label(h, 13, Style.MUTED, 700))
	for action in app.ACTION_ORDER:
		var name_row := HBoxContainer.new()
		name_row.add_theme_constant_override("separation", 10)
		var icon := Control.new()
		icon.custom_minimum_size = Vector2(28, 28)
		icon.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		icon.draw.connect(func():
			var r := Rect2(Vector2.ZERO, icon.size)
			var col: Color = InputDiagram.ACTION_COLORS[action]
			icon.draw_rect(r, Color(col, 0.18))
			icon.draw_rect(r, col, false, 1.0)
			Icons.action(icon, action, r, col))
		name_row.add_child(icon)
		var l := Style.label(app.ACTION_LABELS[action], 16, Style.TEXT, 600)
		l.custom_minimum_size.x = 110
		name_row.add_child(l)
		g.add_child(name_row)
		for kind in ["key", "pad"]:
			var b := Button.new()
			b.custom_minimum_size.x = 120 if narrow() else 200
			b.alignment = HORIZONTAL_ALIGNMENT_LEFT
			b.clip_text = true
			b.pressed.connect(func():
				capture_action = action
				capture_kind = kind
				_refresh_binds())
			for sig in [b.mouse_entered, b.focus_entered]:
				sig.connect(func(): _highlight(action))
			for sig in [b.mouse_exited, b.focus_exited]:
				sig.connect(func(): _highlight(capture_action))
			g.add_child(b)
			_bind_buttons[action + ":" + kind] = b
		var c := Button.new()
		c.text = "Clear"
		c.add_theme_color_override("font_color", Style.MUTED)
		c.pressed.connect(func():
			InputMap.action_erase_events(action)
			app.save_settings()
			_refresh_binds())
		g.add_child(c)
	var reset := Button.new()
	reset.text = "Reset to defaults"
	reset.size_flags_horizontal = Control.SIZE_SHRINK_END
	reset.pressed.connect(func():
		app.default_bindings()
		app.save_settings()
		_refresh_binds())
	body.add_child(reset)
	_refresh_binds()


func _highlight(action: String) -> void:
	for d in _diagrams:
		if is_instance_valid(d):
			d.set_focus_action(action)


func _refresh_binds() -> void:
	_highlight(capture_action)
	for action in app.ACTION_ORDER:
		for kind in ["key", "pad"]:
			var key: String = action + ":" + kind
			if not _bind_buttons.has(key):
				return
			var parts: Array[String] = []
			for e in InputMap.action_get_events(action):
				if app.is_pad(e) == (kind == "pad"):
					parts.append(app.event_label(e))
			var b: Button = _bind_buttons[key]
			if capture_action == action and capture_kind == kind:
				b.text = "Press a %s" % ("button" if kind == "pad" else "key")
				b.add_theme_color_override("font_color", Style.ACCENT)
			else:
				b.text = "   ".join(parts) if parts.size() > 0 else "—"
				b.remove_theme_color_override("font_color")


func _input(event: InputEvent) -> void:
	if not visible or capture_action == "":
		return
	if event.is_action_pressed("menu"):
		capture_action = ""
		_refresh_binds()
		get_viewport().set_input_as_handled()
		return
	var b: InputEvent = app.bindable(event)
	if b == null or app.is_pad(b) != (capture_kind == "pad"):
		return
	app.bind(capture_action, b)
	capture_action = ""
	_refresh_binds()
	get_viewport().set_input_as_handled()


func _build_bot(body: Control) -> void:
	var g := _grid(body)
	var turn := CheckButton.new()
	turn.text = "Turn-based"
	turn.button_pressed = app.cfg.bot_turn_based
	var pps := _stepper(0.2, 10, app.cfg.bot_pps, 0.1, func(v): app.set_setting("bot_pps", v))
	pps.disabled = app.cfg.bot_turn_based
	turn.toggled.connect(func(on):
		app.set_setting("bot_turn_based", on)
		pps.disabled = on)
	_row(g, "Pace", turn, "one piece for each of yours")
	_row(g, "Speed", pps, "pieces per second when not turn-based")
	_row(g, "Think", _stepper(0, 5000, app.cfg.bot_think, 50, func(v): app.set_setting("bot_think", v)), "ms pause before each move")
	_section("Engine", body)
	var g2 := _grid(body)
	var current: Dictionary = app.game.get_bot_params()
	for p in app.BOT_PARAMS:
		var key: String = p[0]
		var s := _stepper(p[2], p[3], current[key], p[4], func(v): app.set_bot_param(key, v))
		if key == "node_limit":
			s.ladder = NODE_LADDER
			var cap := "1M" if RiceltrisGame.bot_external() else "3M"
			s.fmt = func(v: float) -> String: return cap + " (max)" if v <= 0 else ("%dk" % int(v / 1000))
			s.set_value_no_signal(current[key])
		_bot_steppers[key] = s
		_row(g2, p[1], s, p[5])
	var reset := Button.new()
	reset.text = "Reset engine"
	reset.size_flags_horizontal = Control.SIZE_SHRINK_END
	reset.pressed.connect(func():
		app.reset_bot_params()
		var defaults: Dictionary = app.game.get_bot_params()
		for key in _bot_steppers:
			_bot_steppers[key].set_value_no_signal(defaults[key]))
	body.add_child(reset)


func _build_sound_skin(body: Control) -> void:
	var g := _grid(body)
	_row(g, "Volume", _stepper(0, 100, app.cfg.volume, 5, func(v):
		app.set_setting("volume", v)
		app.play_cue("rotate", 0)), "0 mutes")
	var voices := []
	for v in RiceltrisGame.sound_voices():
		voices.append([v, "" if v == "Classic" else "voice:" + v])
	_row(g, "Sounds", _choice(voices, app.SOUND_DIR, true, "sound_pack", func():
		app.load_sound_pack()
		app.play_cue("line_clear", 4)), "or your own pack: harddrop.ogg, ...")
	_skin_grid(body)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 8)
	body.add_child(row)
	for pair in [["skin", app.SKIN_DIR], ["sounds", app.SOUND_DIR]]:
		var b := Button.new()
		if OS.has_feature("web"):
			b.text = "Import %s" % pair[0]
			b.pressed.connect(func(): app.web_import(pair[0]))
		else:
			b.text = "Open %s folder" % pair[0]
			b.pressed.connect(func():
				DirAccess.make_dir_recursive_absolute(pair[1])
				OS.shell_open(ProjectSettings.globalize_path(pair[1])))
		row.add_child(b)


func _skin_grid(body: Control) -> void:
	_section("Skin", body)
	var grid := GridContainer.new()
	grid.columns = 2 if narrow() else 4
	grid.add_theme_constant_override("h_separation", 10)
	grid.add_theme_constant_override("v_separation", 10)
	body.add_child(grid)
	for value in app.skin_choices():
		grid.add_child(_skin_card(value, app.skin_data(value), value == app.cfg.skin))


func _skin_card(value: String, d: Dictionary, selected: bool) -> Button:
	var b := Button.new()
	b.custom_minimum_size = Vector2(0, 128)
	b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var normal := Style.box(Style.RAISED, Style.ACCENT if selected else Style.LINE, 2 if selected else 1)
	var hover := Style.box(Style.RAISED.lightened(0.06), Style.ACCENT if selected else Style.MUTED, 2 if selected else 1)
	b.add_theme_stylebox_override("normal", normal)
	b.add_theme_stylebox_override("hover", hover)
	b.add_theme_stylebox_override("pressed", hover)
	b.add_theme_stylebox_override("focus", Style.box(Color(0, 0, 0, 0), Style.TEXT, 2))
	b.tooltip_text = d.get("error", "")
	b.pressed.connect(func():
		app.set_setting("skin", value)
		app.load_skin()
		var scroll := _scroll.scroll_vertical
		_build()
		_scroll.set_deferred("scroll_vertical", scroll))
	var preview := Control.new()
	preview.set_anchors_preset(Control.PRESET_FULL_RECT)
	preview.mouse_filter = Control.MOUSE_FILTER_IGNORE
	preview.draw.connect(func():
		if d.has("error"):
			preview.draw_string(Style.font(500), Vector2(14, 40), "Unreadable", HORIZONTAL_ALIGNMENT_LEFT, -1, 14, Style.BAD)
		else:
			var cell := floorf(minf(22.0, (preview.size.x - 28) / 9.0))
			Blocks.piece(preview, 6, Vector2(14, 14), cell, d.style, d.colors, false, d.tex, d.src)
			Blocks.draw(preview, Rect2(Vector2(14 + 5 * cell, 14 + cell), Vector2(cell, cell)), 6, d.style, d.colors, true, false, d.tex, d.src)
			for i in 8:
				var k := i + 1 if i < 7 else 8
				Blocks.draw(preview, Rect2(Vector2(14 + i * cell, 22 + 2 * cell), Vector2(cell, cell)) , k, d.style, d.colors, false, false, d.tex, d.src)
		preview.draw_string(Style.font(700), Vector2(14, preview.size.y - 14), d.get("name", value), HORIZONTAL_ALIGNMENT_LEFT, -1, 15, Style.TEXT)
		if selected:
			preview.draw_string(Style.font(700), Vector2(0, preview.size.y - 14), "IN USE", HORIZONTAL_ALIGNMENT_RIGHT, preview.size.x - 14, 12, Style.ACCENT))
	b.add_child(preview)
	return b


func _choice(builtins: Array, dir: String, dirs: bool, key: String, on_change: Callable) -> OptionButton:
	var o := OptionButton.new()
	o.custom_minimum_size.x = 150
	var values: Array = []
	var refresh := func():
		o.clear()
		values.clear()
		for b in builtins:
			o.add_item(b[0])
			values.append(b[1])
			if b[1] == app.cfg[key]:
				o.select(o.item_count - 1)
		var names := PackedStringArray()
		if DirAccess.dir_exists_absolute(dir):
			names = DirAccess.get_directories_at(dir) if dirs else DirAccess.get_files_at(dir)
		for n in names:
			if dirs or n.get_extension().to_lower() in ["png", "jpg", "jpeg", "webp"]:
				o.add_item(n)
				values.append(n)
				if n == app.cfg[key]:
					o.select(o.item_count - 1)
	refresh.call()
	o.pressed.connect(refresh)
	o.item_selected.connect(func(i):
		app.set_setting(key, values[i])
		on_change.call())
	return o


func _build_scoring() -> void:
	var sc: Dictionary = RiceltrisGame.scoring()
	_heading("Scoring", "Lines sent to your opponent. Attacks first cancel garbage waiting on your own board; the rest is sent.")
	var cols := BoxContainer.new()
	cols.vertical = narrow()
	cols.add_theme_constant_override("separation", 16)
	_page.add_child(cols)
	var clears := PanelContainer.new()
	clears.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	cols.add_child(clears)
	var cv := VBoxContainer.new()
	cv.add_theme_constant_override("separation", 6)
	clears.add_child(cv)
	cv.add_child(Style.label("CLEARS", 13, Style.MUTED, 700))
	for row in sc.rows:
		var name: String = row[0]
		var tint := Style.PIECES[6] if name.begins_with("T-Spin") else (Style.PIECES[1] if name == "Quad" else (Style.PIECES[5] if name.begins_with("Other") else Style.TEXT))
		cv.add_child(_score_row(name, int(row[1]), tint))
	var right := VBoxContainer.new()
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_theme_constant_override("separation", 16)
	cols.add_child(right)
	var bonus := PanelContainer.new()
	right.add_child(bonus)
	var bv := VBoxContainer.new()
	bv.add_theme_constant_override("separation", 6)
	bonus.add_child(bv)
	bv.add_child(Style.label("BONUSES", 13, Style.MUTED, 700))
	bv.add_child(_score_row("Back-to-back (quad or spin in a row)", int(sc.b2b), Style.ACCENT, "+"))
	bv.add_child(_score_row("All clear", int(sc.all_clear), Style.PIECES[6], "+"))
	var combo := PanelContainer.new()
	right.add_child(combo)
	var kv := VBoxContainer.new()
	kv.add_theme_constant_override("separation", 6)
	combo.add_child(kv)
	kv.add_child(Style.label("COMBO BONUS", 13, Style.MUTED, 700))
	var table: PackedInt32Array = sc.combo
	var bars := HBoxContainer.new()
	bars.add_theme_constant_override("separation", 4)
	kv.add_child(bars)
	var top := 1
	for v in table:
		top = maxi(top, v)
	for i in table.size():
		var col := VBoxContainer.new()
		col.add_theme_constant_override("separation", 4)
		col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var bar := Control.new()
		bar.custom_minimum_size = Vector2(18, 70)
		var v: int = table[i]
		bar.draw.connect(func():
			var h := bar.size.y * float(v) / top
			bar.draw_rect(Rect2(0, bar.size.y - h, bar.size.x, h), Style.PIECES[3])
			bar.draw_string(Style.font(700), Vector2(0, bar.size.y - h - 4), "+%d" % v, HORIZONTAL_ALIGNMENT_CENTER, bar.size.x, 12, Style.TEXT))
		col.add_child(bar)
		var l := Style.label(str(i) + ("+" if i == table.size() - 1 else ""), 12, Style.MUTED, 600)
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		col.add_child(l)
		bars.add_child(col)
	kv.add_child(Style.label("combo count: clears in a row, counted from 0", 13, Style.MUTED, 400))


func _score_row(name: String, lines: int, tint: Color, prefix := "") -> Control:
	var row := HBoxContainer.new()
	var swatch := ColorRect.new()
	swatch.color = tint
	swatch.custom_minimum_size = Vector2(4, 22)
	row.add_child(swatch)
	var gap := Control.new()
	gap.custom_minimum_size.x = 8
	row.add_child(gap)
	var l := Style.label(name, 16, Style.TEXT, 500)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(l)
	var v := Style.label("%s%d" % [prefix, lines], 18, Style.ACCENT if lines > 0 else Style.MUTED, 700)
	v.custom_minimum_size.x = 40
	v.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	row.add_child(v)
	return row


func _build_about() -> void:
	var a: Dictionary = RiceltrisGame.about()
	_heading("About", "%s %s is a competitive falling-block puzzle game for the browser, the desktop and the terminal." % [a.name, a.version])
	_section("Opponent")
	_page.add_child(_credit_card(a.bot, true))
	_section("Built with")
	var grid := GridContainer.new()
	grid.columns = 1 if narrow() else 2
	grid.add_theme_constant_override("h_separation", 12)
	grid.add_theme_constant_override("v_separation", 12)
	_page.add_child(grid)
	for c in a.libraries:
		grid.add_child(_credit_card(c, false))
	_section("Languages")
	var langs := HBoxContainer.new()
	langs.add_theme_constant_override("separation", 8)
	for l in a.languages:
		var chip := PanelContainer.new()
		chip.add_theme_stylebox_override("panel", Style.box(Style.RAISED, Style.LINE, 1, Vector2(14, 6)))
		chip.add_child(Style.label(l, 15, Style.TEXT, 600))
		langs.add_child(chip)
	_page.add_child(langs)
	_section("License")
	var lic := LinkButton.new()
	lic.text = "%s licensed, source on GitHub" % a.license
	lic.add_theme_font_override("font", Style.font(500))
	lic.pressed.connect(func(): OS.shell_open(a.repository))
	_page.add_child(lic)


func _credit_card(c: Dictionary, big: bool) -> Control:
	var p := PanelContainer.new()
	p.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	p.add_theme_stylebox_override("panel", Style.box(Style.RAISED, Style.ACCENT if big else Style.LINE, 1, Vector2(18, 14)))
	var vb := VBoxContainer.new()
	vb.add_theme_constant_override("separation", 4)
	p.add_child(vb)
	var top := HBoxContainer.new()
	var name := LinkButton.new()
	name.text = c.name
	name.underline = LinkButton.UNDERLINE_MODE_ON_HOVER
	name.add_theme_font_override("font", Style.font(700))
	name.add_theme_font_size_override("font_size", 22 if big else 17)
	name.add_theme_color_override("font_color", Style.TEXT)
	name.add_theme_color_override("font_hover_color", Style.ACCENT)
	name.pressed.connect(func(): OS.shell_open(c.url))
	top.add_child(name)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top.add_child(spacer)
	top.add_child(Style.label(c.license, 13, Style.ACCENT, 600))
	vb.add_child(top)
	vb.add_child(Style.label("by " + c.author, 14, Style.MUTED, 500))
	var role := Style.label(c.role, 15, Style.TEXT, 400)
	role.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	vb.add_child(role)
	return p
