extends Node2D

const GHOST := 0x40
const SDF_INSTANT := 10000
const LEGACY_SDF_INSTANT := 41.0
const SDF_STEPS := [1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 30, 40, 60, 80, 100, 150, 200, 300, 500, SDF_INSTANT]
const SETTINGS_PATH := "user://settings.cfg"
const REPLAY_DIR := "user://replays"
const REPLAY_KEEP := 100
const SKIN_DIR := "user://skins"
const SOUND_DIR := "user://sounds"
const FLASH_TIME := 0.15
const CALLOUT_TIME := 1.6
const STICK_DEADZONE := 0.5
const TOUCH_SOURCE := 200
const YOU := Color("8fa8ff")
const STAT_ROW := 2.3
const OVERLAY_FLASH := 0.12
const IDLE_REDRAW := 0.1
const MAX_FPS := 60
const OVERLAY_LAYOUT := [["rotate_ccw", "rotate_cw", "rotate_180", "hold"], ["move_left", "soft_drop", "move_right", "hard_drop"]]

const ACTION_IDS := {
	"move_left": 0, "move_right": 1, "soft_drop": 2, "hard_drop": 3,
	"rotate_cw": 4, "rotate_ccw": 5, "rotate_180": 6, "hold": 7, "restart": 8,
}
const ACTION_ORDER := ["move_left", "move_right", "soft_drop", "hard_drop",
	"rotate_ccw", "rotate_cw", "rotate_180", "hold", "restart"]
const ACTION_LABELS := {
	"move_left": "Move left", "move_right": "Move right", "soft_drop": "Soft drop",
	"hard_drop": "Hard drop", "rotate_ccw": "Rotate CCW", "rotate_cw": "Rotate CW",
	"rotate_180": "Rotate 180", "hold": "Hold", "restart": "Retry",
}
const MODES := [
	["40L Sprint", 1, 40], ["Cheese 10", 2, 10], ["Cheese 18", 2, 18],
	["Cheese 100", 2, 100], ["Zen", 0, 0], ["Versus", 3, 0],
]
const URL_MODES := ["sprint", "cheese10", "cheese18", "cheese100", "zen", "versus"]
const BOT_PARAMS := [
	["node_limit", "Search limit", 0, 1000000, 1000, "nodes per move"],
	["exploration", "Exploration", 0, 5, 0.05, "search breadth"],
	["holes", "Holes", -20, 20, 0.1, "penalty"],
	["height", "Height", -20, 20, 0.1, "penalty"],
	["well_depth", "Well depth", -20, 20, 0.1, "reward"],
	["quad", "Quad", -20, 20, 0.1, "reward"],
	["tspin_double", "T-spin double", -20, 20, 0.1, "reward"],
	["combo", "Combo", -20, 20, 0.1, "reward"],
	["back_to_back", "Back-to-back", -20, 20, 0.1, "reward"],
	["all_clear", "All clear", -50, 50, 0.5, "reward"],
]

var game := RiceltrisGame.new()
var cfg := {
	"mode": 5, "randomizer": 0, "das": 100.0, "arr": 0.0, "sdf": float(SDF_INSTANT), "volume": 60.0,
	"skin": "", "sound_pack": "", "name": "", "passthrough": 0, "host_port": 0, "public_ip": "", "bot_turn_based": true, "bot_pps": 1.5, "bot_think": 0.0,
}
var bot_params := {}
var pages: Pages
var played := false

var board := PackedByteArray()
var stats := {}
var history := PackedFloat32Array()
var bot_board := PackedByteArray()
var bot_stats := {}
var bot_history := PackedFloat32Array()
var callout: Array = []
var callout_at := -100.0
var bot_callout: Array = []
var bot_callout_at := -100.0
var finesse_at := -100.0
var go_at := -100.0
var flashes: Array = []
var bot_flashes: Array = []

var source_ids := {}
var input_held := {}
var input_changed := false
var drawn_at := -100.0
var input_at := {}
var stick_held := {}
var touch_on := false
var touch_buttons: Array = []
var touch_held := {}

var worker: JavaScriptObject
var worker_callback: JavaScriptObject
var worker_error_callback: JavaScriptObject

var sfx_cache := {}
var sfx_pack := {}
var sfx_players: Array[AudioStreamPlayer] = []
var sfx_next := 0
var skin_tex: Texture2D
var skin_src: Array = []
var skin_style := "glossy"
var skin_colors: Array = Style.PIECES.duplicate()
var voice := "Classic"
var web_import_kind := ""
var net := {}
var net_code := ""
var net_addresses := ""
var net_lite := false
var net_error := ""
var net_role := ""
var net_relay := false
var net_seen_phase := ""


func _ready() -> void:
	RenderingServer.set_default_clear_color(Style.BG)
	Engine.max_fps = MAX_FPS
	OS.low_processor_usage_mode = true
	OS.low_processor_usage_mode_sleep_usec = 1000
	Input.use_accumulated_input = false
	default_bindings()
	_controller_ui()
	_load_settings()
	load_skin()
	load_sound_pack()
	_apply_handling()
	touch_on = DisplayServer.is_touchscreen_available()
	for i in 12:
		var p := AudioStreamPlayer.new()
		add_child(p)
		sfx_players.append(p)
	_build_hud()
	pages = Pages.new(self)
	add_child(pages)
	if RiceltrisGame.bot_external() and OS.has_feature("web"):
		worker_callback = JavaScriptBridge.create_callback(_on_worker_message)
		worker_error_callback = JavaScriptBridge.create_callback(_on_worker_error)
		_start_worker()
	var url_mode := _url_mode()
	if url_mode >= 0:
		cfg.mode = url_mode
		start_mode(url_mode)
	else:
		_new_game()
		pages.open("play")


func _build_hud() -> void:
	var hud := CanvasLayer.new()
	add_child(hud)
	var b := Button.new()
	b.theme = Style.theme()
	b.text = "Menu"
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_stylebox_override("normal", Style.box(Color(Style.RAISED, 0.85), Style.LINE, 1, Vector2(16, 6)))
	b.add_theme_stylebox_override("hover", Style.box(Style.RAISED.lightened(0.1), Style.LINE, 1, Vector2(16, 6)))
	b.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT, Control.PRESET_MODE_MINSIZE, 14)
	b.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	b.pressed.connect(open_pages)
	hud.add_child(b)


func _url_mode() -> int:
	if not OS.has_feature("web"):
		return -1
	var q = JavaScriptBridge.eval("new URLSearchParams(location.search).get('mode') || ''")
	return URL_MODES.find(str(q).to_lower())


func _start_worker() -> void:
	worker = JavaScriptBridge.create_object("Worker", "cc-worker.js")
	worker.onmessage = worker_callback
	worker.onerror = worker_error_callback


func _on_worker_message(args: Array) -> void:
	game.bot_deliver(str(args[0].data))


func _on_worker_error(_args: Array) -> void:
	push_warning("Cold Clear worker crashed; restarting it")
	worker.terminate()
	_start_worker()
	game.bot_engine_restarted()



func open_pages(page := "play") -> void:
	game.release_all()
	stick_held = {}
	touch_held = {}
	input_held = {}
	pages.open(page)


func resume() -> void:
	pages.visible = false
	get_viewport().gui_release_focus()


func has_game_to_resume() -> bool:
	return played and not stats.is_empty() and stats.state in ["countdown", "playing"]


func resume_summary() -> String:
	return "%s, %s in" % [stats.mode_name, _fmt_time(stats.time_ms)]


func start_mode(i: int) -> void:
	set_setting("mode", i)
	_new_game()
	played = true
	resume()


func set_setting(key: String, value) -> void:
	cfg[key] = value
	_apply_handling()
	save_settings()


func set_bot_param(key: String, value: float) -> void:
	game.set_bot_param(key, value)
	bot_params[key] = value
	save_settings()


func reset_bot_params() -> void:
	game.reset_bot_params()
	bot_params = {}
	save_settings()


func ago(t: int) -> String:
	var d := int(Time.get_unix_time_from_system()) - t
	if d < 60:
		return "just now"
	if d < 3600:
		return "%d min ago" % (d / 60)
	if d < 86400:
		return "%d h ago" % (d / 3600)
	if d < 604800:
		return "%d days ago" % (d / 86400)
	return Time.get_date_string_from_unix_time(t)



func _key(code: Key) -> InputEventKey:
	var e := InputEventKey.new()
	e.physical_keycode = code
	return e


func _btn(b: JoyButton) -> InputEventJoypadButton:
	var e := InputEventJoypadButton.new()
	e.button_index = b
	e.device = -1
	return e


func _axis(a: JoyAxis, v: float) -> InputEventJoypadMotion:
	var e := InputEventJoypadMotion.new()
	e.axis = a
	e.axis_value = v
	e.device = -1
	return e


func _default_events() -> Dictionary:
	return {
		"move_left": [_key(KEY_LEFT), _btn(JOY_BUTTON_DPAD_LEFT), _axis(JOY_AXIS_LEFT_X, -1.0)],
		"move_right": [_key(KEY_RIGHT), _btn(JOY_BUTTON_DPAD_RIGHT), _axis(JOY_AXIS_LEFT_X, 1.0)],
		"soft_drop": [_key(KEY_DOWN), _btn(JOY_BUTTON_DPAD_DOWN), _axis(JOY_AXIS_LEFT_Y, 1.0)],
		"hard_drop": [_key(KEY_SPACE), _btn(JOY_BUTTON_DPAD_UP)],
		"rotate_ccw": [_key(KEY_Z), _btn(JOY_BUTTON_A)],
		"rotate_cw": [_key(KEY_X), _key(KEY_UP), _btn(JOY_BUTTON_B)],
		"rotate_180": [_key(KEY_A), _btn(JOY_BUTTON_Y)],
		"hold": [_key(KEY_C), _key(KEY_SHIFT), _btn(JOY_BUTTON_LEFT_SHOULDER), _btn(JOY_BUTTON_RIGHT_SHOULDER)],
		"restart": [_key(KEY_R), _btn(JOY_BUTTON_BACK)],
	}


func _controller_ui() -> void:
	for pair in [["ui_accept", JOY_BUTTON_A], ["ui_cancel", JOY_BUTTON_B]]:
		var e := _btn(pair[1])
		if not InputMap.action_has_event(pair[0], e):
			InputMap.action_add_event(pair[0], e)


func default_bindings() -> void:
	var defaults := _default_events()
	for action in ACTION_ORDER:
		if InputMap.has_action(action):
			InputMap.action_erase_events(action)
		else:
			InputMap.add_action(action, 0.5)
		for e in defaults[action]:
			InputMap.action_add_event(action, e)
	if not InputMap.has_action("menu"):
		InputMap.add_action("menu")
		InputMap.action_add_event("menu", _key(KEY_ESCAPE))
		InputMap.action_add_event("menu", _btn(JOY_BUTTON_START))


func _load_settings() -> void:
	var f := ConfigFile.new()
	if f.load(SETTINGS_PATH) != OK:
		return
	for k in cfg:
		cfg[k] = f.get_value("handling", k, cfg[k])
	if cfg.sdf == LEGACY_SDF_INSTANT:
		cfg.sdf = float(SDF_INSTANT)
	bot_params = f.get_value("cold_clear", "params", {})
	for key in bot_params:
		game.set_bot_param(key, bot_params[key])
	for action in ACTION_ORDER:
		var events = f.get_value("bindings", action, null)
		if events is Array:
			InputMap.action_erase_events(action)
			for e in events:
				if e is InputEvent:
					InputMap.action_add_event(action, e)


func save_settings() -> void:
	var f := ConfigFile.new()
	for k in cfg:
		f.set_value("handling", k, cfg[k])
	f.set_value("cold_clear", "params", bot_params)
	for action in ACTION_ORDER:
		f.set_value("bindings", action, InputMap.action_get_events(action))
	var err := f.save(SETTINGS_PATH)
	if err != OK:
		push_error("could not save settings: %s" % error_string(err))


func _apply_handling() -> void:
	game.set_handling(cfg.das, cfg.arr, cfg.sdf)
	game.set_bot_speed(cfg.bot_turn_based, cfg.bot_pps)
	game.set_bot_think(cfg.bot_think)


func _new_game() -> void:
	var m: Array = MODES[clampi(int(cfg.mode), 0, MODES.size() - 1)]
	game.set_randomizer(int(cfg.randomizer))
	game.reset(Time.get_ticks_usec(), m[1], m[2])
	callout = []
	bot_callout = []
	flashes = []
	bot_flashes = []


func event_label(e: InputEvent) -> String:
	if e is InputEventKey:
		var code: Key = e.physical_keycode if e.physical_keycode != KEY_NONE else e.keycode
		return OS.get_keycode_string(code)
	if e is InputEventJoypadButton:
		return {
			JOY_BUTTON_A: "A", JOY_BUTTON_B: "B", JOY_BUTTON_X: "X", JOY_BUTTON_Y: "Y",
			JOY_BUTTON_LEFT_SHOULDER: "LB", JOY_BUTTON_RIGHT_SHOULDER: "RB", JOY_BUTTON_BACK: "Back",
			JOY_BUTTON_START: "Start", JOY_BUTTON_DPAD_UP: "D-pad Up", JOY_BUTTON_DPAD_DOWN: "D-pad Down",
			JOY_BUTTON_DPAD_LEFT: "D-pad Left", JOY_BUTTON_DPAD_RIGHT: "D-pad Right",
			JOY_BUTTON_LEFT_STICK: "LS", JOY_BUTTON_RIGHT_STICK: "RS",
		}.get(e.button_index, "Button %d" % e.button_index)
	if e is InputEventJoypadMotion:
		var neg: bool = e.axis_value < 0
		match e.axis:
			JOY_AXIS_LEFT_X: return "Stick Left" if neg else "Stick Right"
			JOY_AXIS_LEFT_Y: return "Stick Up" if neg else "Stick Down"
			JOY_AXIS_RIGHT_X: return "R-Stick Left" if neg else "R-Stick Right"
			JOY_AXIS_RIGHT_Y: return "R-Stick Up" if neg else "R-Stick Down"
			JOY_AXIS_TRIGGER_LEFT: return "LT"
			JOY_AXIS_TRIGGER_RIGHT: return "RT"
	return e.as_text()


func is_pad(e: InputEvent) -> bool:
	return e is InputEventJoypadButton or e is InputEventJoypadMotion


func bindable(e: InputEvent) -> InputEvent:
	if e is InputEventKey and e.pressed and not e.echo:
		return _key(e.physical_keycode if e.physical_keycode != KEY_NONE else e.keycode)
	if e is InputEventJoypadButton and e.pressed:
		return _btn(e.button_index)
	if e is InputEventJoypadMotion and absf(e.axis_value) > 0.6:
		return _axis(e.axis, signf(e.axis_value))
	return null


func bind(action: String, e: InputEvent) -> void:
	for a in ACTION_ORDER:
		for existing in InputMap.action_get_events(a):
			if event_label(existing) == event_label(e):
				InputMap.action_erase_event(a, existing)
	InputMap.action_add_event(action, e)
	save_settings()



func skin_choices() -> Array:
	var out := []
	for skin in RiceltrisGame.builtin_skins():
		out.append("" if skin.name == "Classic" else "builtin:" + skin.name)
	if DirAccess.dir_exists_absolute(SKIN_DIR):
		for f in DirAccess.get_files_at(SKIN_DIR):
			if f.get_extension().to_lower() in ["png", "jpg", "jpeg", "webp"]:
				out.append(f)
	return out


func skin_data(value: String) -> Dictionary:
	var name := value.trim_prefix("builtin:")
	if value == "" or value.begins_with("builtin:"):
		for skin in RiceltrisGame.builtin_skins():
			if skin.name == name or (name == "" and skin.name == "Classic"):
				return {"name": skin.name, "style": skin.style, "colors": Array(skin.colors), "tex": null, "src": []}
		return {}
	var path: String = SKIN_DIR + "/" + value
	var img := Image.load_from_file(path)
	if img == null:
		return {"name": value.get_basename(), "error": "can't load the image"}
	var opts := {"format": "", "order": ""}
	for line in FileAccess.get_file_as_string(path.get_basename() + ".txt").split("\n"):
		var kv := line.split("=", true, 1)
		if kv.size() == 2 and opts.has(kv[0].strip_edges()):
			opts[kv[0].strip_edges()] = kv[1].strip_edges().trim_prefix("\"").trim_suffix("\"")
	var rects: Array = RiceltrisGame.skin_rects(img.get_width(), img.get_height(), opts.format, opts.order)
	if rects.is_empty():
		return {"name": value.get_basename(), "error": "%dx%d isn't a Jstris or TETR.IO strip" % [img.get_width(), img.get_height()]}
	return {"name": value.get_basename(), "style": "glossy", "colors": Style.PIECES.duplicate(),
		"tex": ImageTexture.create_from_image(img), "src": rects}


func load_skin() -> void:
	var d := skin_data(cfg.skin)
	if d.is_empty() or d.has("error"):
		push_warning("skin %s: %s" % [cfg.skin, d.get("error", "unknown")])
		d = skin_data("")
	skin_style = d.style
	skin_colors = d.colors
	skin_tex = d.tex
	skin_src = d.src
	queue_redraw()


func load_sound_pack() -> void:
	sfx_pack = {}
	sfx_cache = {}
	voice = "Classic"
	if cfg.sound_pack == "" or cfg.sound_pack.begins_with("voice:"):
		voice = cfg.sound_pack.trim_prefix("voice:") if cfg.sound_pack != "" else "Classic"
		return
	var dir: String = SOUND_DIR + "/" + cfg.sound_pack
	if not DirAccess.dir_exists_absolute(dir):
		return
	for f in DirAccess.get_files_at(dir):
		var cue: PackedStringArray = RiceltrisGame.sound_file_cue(f.get_basename())
		if cue.is_empty():
			continue
		var path := dir + "/" + f
		var stream: AudioStream = null
		match f.get_extension().to_lower():
			"ogg": stream = AudioStreamOggVorbis.load_from_file(path)
			"wav": stream = AudioStreamWAV.load_from_file(path)
			"mp3": stream = AudioStreamMP3.load_from_file(path)
		if stream:
			sfx_pack["%s:%s" % [cue[0], cue[1] if cue[1] != "" else "*"]] = stream


func _pack_sound(cue: String, variant: int) -> AudioStream:
	for key in ["%s:%d" % [cue, variant], cue + ":*"]:
		if sfx_pack.has(key):
			return sfx_pack[key]
	for v in range(variant - 1, -1, -1):
		if sfx_pack.has("%s:%d" % [cue, v]):
			return sfx_pack["%s:%d" % [cue, v]]
	return null


func play_cue(cue: String, variant: int) -> void:
	if cfg.volume <= 0:
		return
	var key := "%s:%d" % [cue, variant]
	if not sfx_cache.has(key):
		var s: AudioStream = _pack_sound(cue, variant)
		if s == null:
			var wav := AudioStreamWAV.new()
			wav.format = AudioStreamWAV.FORMAT_16_BITS
			wav.mix_rate = RiceltrisGame.SFX_RATE
			wav.stereo = false
			wav.data = RiceltrisGame.sound_pcm(voice, cue, variant)
			s = wav
		sfx_cache[key] = s
	var p := sfx_players[sfx_next]
	sfx_next = (sfx_next + 1) % sfx_players.size()
	p.stream = sfx_cache[key]
	p.volume_db = linear_to_db(cfg.volume / 100.0)
	p.play()


func web_import(kind: String) -> void:
	web_import_kind = kind
	JavaScriptBridge.eval("""
		window.__rlt_files = null;
		const inp = document.createElement('input');
		inp.type = 'file';
		inp.multiple = %s;
		inp.accept = '%s';
		inp.onchange = async () => {
			const out = [];
			for (const f of inp.files) {
				const b = new Uint8Array(await f.arrayBuffer());
				let s = '';
				for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode.apply(null, b.subarray(i, i + 32768));
				out.push([f.name, btoa(s)]);
			}
			window.__rlt_files = JSON.stringify(out);
		};
		inp.click();
	""" % ["true" if kind == "sounds" else "false", "image/*" if kind == "skin" else "audio/*,.ogg,.wav,.mp3"])


func _poll_web_import() -> void:
	if web_import_kind == "":
		return
	var json = JavaScriptBridge.eval("window.__rlt_files")
	if json == null or str(json) in ["", "null"]:
		return
	JavaScriptBridge.eval("window.__rlt_files = null")
	var files = JSON.parse_string(str(json))
	var kind := web_import_kind
	web_import_kind = ""
	if not (files is Array) or files.is_empty():
		return
	var dir := SKIN_DIR if kind == "skin" else SOUND_DIR + "/imported"
	DirAccess.make_dir_recursive_absolute(dir)
	for f in files:
		var fa := FileAccess.open(dir + "/" + str(f[0]).get_file(), FileAccess.WRITE)
		if fa == null:
			push_error("import: %s" % error_string(FileAccess.get_open_error()))
			return
		fa.store_buffer(Marshalls.base64_to_raw(f[1]))
		fa.close()
	if kind == "skin":
		set_setting("skin", str(files[0][0]).get_file())
		load_skin()
	else:
		set_setting("sound_pack", "imported")
		load_sound_pack()
		play_cue("hard_drop", 0)
	if pages.visible:
		pages.show_page(pages.current)



func player_name() -> String:
	return cfg.name if str(cfg.name).strip_edges() != "" else "Player"


func _rtc() -> JavaScriptObject:
	return JavaScriptBridge.get_interface("riceltrisRtc")


func net_host() -> void:
	net_error = ""
	net_code = ""
	net_role = "host"
	if RiceltrisGame.net_native():
		var d: Dictionary = game.net_host(player_name(), int(cfg.passthrough), int(cfg.host_port), str(cfg.public_ip))
		net_code = d.get("code", "")
		net_addresses = d.get("addresses", "")
		net_error = d.get("error", "")
	else:
		net_relay = false
		_rtc().host()


func net_join(code: String) -> void:
	net_error = ""
	net_code = ""
	net_role = "join"
	if RiceltrisGame.net_native():
		var d: Dictionary = game.net_join(player_name(), code)
		net_code = d.get("code", "")
		net_lite = d.get("lite", false)
		net_error = d.get("error", "")
		return
	var sdp: Dictionary = RiceltrisGame.net_code_to_sdp(code)
	if sdp.has("error"):
		net_error = sdp.error
		return
	net_lite = sdp.get("lite", false)
	net_relay = false
	_rtc().join(sdp.sdp)


func net_accept(code: String) -> void:
	net_error = ""
	var sdp: Dictionary = RiceltrisGame.net_code_to_sdp(code)
	if sdp.has("error"):
		net_error = sdp.error
		return
	_rtc().accept(sdp.sdp)


func net_leave() -> void:
	game.net_leave()
	if not RiceltrisGame.net_native():
		_rtc().close()
	net_role = ""
	net_code = ""
	net_addresses = ""
	net_lite = false
	net_error = ""
	net_relay = false
	net_seen_phase = ""
	_new_game()


func _net_web_receive() -> void:
	if net_role == "" or RiceltrisGame.net_native():
		return
	var rtc := _rtc()
	if net_code == "" and not net_lite and str(rtc.localSdp) != "":
		var d: Dictionary = RiceltrisGame.net_sdp_to_code(str(rtc.localSdp))
		if d.has("code") and str(cfg.public_ip).strip_edges() != "":
			d = RiceltrisGame.net_code_add_address(d.code, str(cfg.public_ip))
		net_code = d.get("code", "")
		net_error = d.get("error", "")
		pages.refresh("lan")
	var state := str(rtc.state)
	if not net_relay and state == "open":
		game.net_relay_start(player_name(), net_role == "host", int(cfg.passthrough))
		net_relay = true
	if net_relay:
		while true:
			var m = rtc.poll()
			if m == null:
				break
			game.net_deliver(str(m))
	if state == "closed":
		if net_relay:
			game.net_disconnected(str(rtc.error))
			net_relay = false
		elif net_error == "" and str(rtc.error) != "":
			net_error = str(rtc.error)
			pages.refresh("lan")


func _net_web_send() -> void:
	if not net_relay:
		return
	var rtc := _rtc()
	for msg in game.net_take_outgoing():
		rtc.send(msg)


func _net_follow() -> void:
	net = game.net_status()
	var phase: String = net.get("phase", "")
	if phase == net_seen_phase:
		return
	net_seen_phase = phase
	if phase == "playing" and pages.visible:
		played = true
		callout = []
		bot_callout = []
		resume()
	elif pages.visible:
		pages.refresh("lan")


func _replay_files() -> PackedStringArray:
	var out := PackedStringArray()
	if not DirAccess.dir_exists_absolute(REPLAY_DIR):
		return out
	for f in DirAccess.get_files_at(REPLAY_DIR):
		if f.ends_with(".rrp"):
			out.append(f)
	out.sort()
	out.reverse()
	return out


func _save_replay() -> void:
	DirAccess.make_dir_recursive_absolute(REPLAY_DIR)
	var now := int(Time.get_unix_time_from_system())
	var slug: String = URL_MODES[clampi(int(cfg.mode), 0, URL_MODES.size() - 1)]
	var f := FileAccess.open("%s/%d-%s.rrp" % [REPLAY_DIR, now, slug], FileAccess.WRITE)
	if f == null:
		push_error("could not save replay: %s" % error_string(FileAccess.get_open_error()))
		return
	f.store_string(game.replay_text(now))
	f.close()
	var files := _replay_files()
	for i in range(REPLAY_KEEP, files.size()):
		DirAccess.remove_absolute(REPLAY_DIR + "/" + files[i])


func replay_entries() -> Array:
	var out := []
	for file in _replay_files():
		var text := FileAccess.get_file_as_string(REPLAY_DIR + "/" + file)
		var info: Dictionary = RiceltrisGame.replay_summary(text)
		if not info.has("error"):
			out.append({"file": file, "text": text, "info": info})
	return out


func watch_replay(text: String) -> void:
	var err: String = game.start_replay(text)
	if err != "":
		push_error(err)
		return
	callout = []
	bot_callout = []
	flashes = []
	bot_flashes = []
	resume()


func download_replay(file: String, text: String) -> void:
	JavaScriptBridge.download_buffer(text.to_utf8_buffer(), file, "text/plain")


func delete_replay(file: String) -> void:
	DirAccess.remove_absolute(REPLAY_DIR + "/" + file)


func _replay_input(event: InputEvent) -> void:
	if event.is_action_pressed("menu") or event.is_action_pressed("ui_cancel"):
		game.stop_replay()
		open_pages("replays")
		get_viewport().set_input_as_handled()
		return
	for pair in [["move_left", "back"], ["ui_left", "back"], ["move_right", "forward"], ["ui_right", "forward"],
			["hard_drop", "pause"], ["ui_accept", "pause"], ["rotate_cw", "faster"], ["ui_up", "faster"],
			["rotate_ccw", "slower"], ["ui_down", "slower"], ["restart", "restart"]]:
		if event.is_action_pressed(pair[0]):
			game.replay_control(pair[1])
			callout = []
			flashes = []
			bot_flashes = []
			get_viewport().set_input_as_handled()
			return



func _input(event: InputEvent) -> void:
	if event is InputEventScreenTouch or event is InputEventScreenDrag:
		_touch_input(event)


func _unhandled_input(event: InputEvent) -> void:
	if pages.visible:
		if event.is_action_pressed("menu") or event.is_action_pressed("ui_cancel"):
			pages.back()
			get_viewport().set_input_as_handled()
		elif event is InputEventJoypadButton and event.pressed and event.button_index in [JOY_BUTTON_LEFT_SHOULDER, JOY_BUTTON_RIGHT_SHOULDER]:
			pages.cycle_tab(-1 if event.button_index == JOY_BUTTON_LEFT_SHOULDER else 1)
			get_viewport().set_input_as_handled()
		return
	if game.in_replay():
		_replay_input(event)
		return
	if event.is_action_pressed("menu"):
		open_pages()
		get_viewport().set_input_as_handled()
		return
	if event is InputEventKey and event.echo:
		return
	if event is InputEventJoypadMotion:
		_stick_input(event)
		return
	for action in ACTION_ORDER:
		var pressed := event.is_action_pressed(action)
		if pressed or event.is_action_released(action):
			_push(action, pressed, _source_id(_source_key(event, action)))


func _push(action: String, pressed: bool, source: int) -> void:
	game.push_input(ACTION_IDS[action], pressed, source)
	input_held[action] = pressed
	input_changed = true
	if pressed:
		input_at[action] = Time.get_ticks_msec() / 1000.0


func _source_key(event: InputEvent, action: String) -> String:
	if event is InputEventKey:
		return "k%d" % event.physical_keycode
	if event is InputEventJoypadButton:
		return "b%d_%d" % [event.device, event.button_index]
	if event is InputEventJoypadMotion:
		return "a%d_%d_%s" % [event.device, event.axis, action]
	return event.as_text()


func _source_id(key: String) -> int:
	if not source_ids.has(key):
		source_ids[key] = source_ids.size() % TOUCH_SOURCE
	return source_ids[key]


func _stick_input(event: InputEventJoypadMotion) -> void:
	for action in ACTION_ORDER:
		for bound in InputMap.action_get_events(action):
			if not (bound is InputEventJoypadMotion) or bound.axis != event.axis:
				continue
			var key := "%d:%d:%s:%d" % [event.device, event.axis, action, signi(int(signf(bound.axis_value)))]
			var want: bool = signf(event.axis_value) == signf(bound.axis_value) and absf(event.axis_value) >= STICK_DEADZONE
			if want != stick_held.get(key, false):
				stick_held[key] = want
				_push(action, want, _source_id(key))


func _touch_layout(vp: Vector2) -> Rect2:
	touch_buttons = []
	if not touch_on:
		return Rect2(Vector2.ZERO, vp)
	var b := clampf(minf(vp.x, vp.y) * 0.14, 44.0, 96.0)
	var g := b * 0.12
	var bottom := vp.y - g * 2
	var lx := g * 2
	touch_buttons.append(["hard_drop", Rect2(lx + b + g, bottom - 2 * b - g, b, b), "hard"])
	touch_buttons.append(["move_left", Rect2(lx, bottom - b, b, b), "left"])
	touch_buttons.append(["soft_drop", Rect2(lx + b + g, bottom - b, b, b), "down"])
	touch_buttons.append(["move_right", Rect2(lx + 2 * (b + g), bottom - b, b, b), "right"])
	var rx := vp.x - g * 2 - 2 * b - g
	touch_buttons.append(["hold", Rect2(rx, bottom - 2 * b - g, b, b), "HOLD"])
	touch_buttons.append(["rotate_180", Rect2(rx + b + g, bottom - 2 * b - g, b, b), "180"])
	touch_buttons.append(["rotate_ccw", Rect2(rx, bottom - b, b, b), "CCW"])
	touch_buttons.append(["rotate_cw", Rect2(rx + b + g, bottom - b, b, b), "CW"])
	if vp.x > vp.y * 1.2:
		var left_w := 3 * b + 5 * g
		var right_w := 2 * b + 4 * g
		return Rect2(left_w, 0, vp.x - left_w - right_w, vp.y)
	return Rect2(0, 0, vp.x, bottom - 2 * b - g * 3)


func _touch_button_at(p: Vector2) -> String:
	for tb in touch_buttons:
		if (tb[1] as Rect2).grow((tb[1] as Rect2).size.x * 0.06).has_point(p):
			return tb[0]
	return ""


func _touch_input(event: InputEvent) -> void:
	if not touch_on:
		touch_on = true
		queue_redraw()
	if pages.visible:
		return
	var idx: int = event.index
	var action := _touch_button_at(event.position)
	var down: bool = event is InputEventScreenTouch and event.pressed
	if game.in_replay():
		var cmds := {"move_left": "back", "move_right": "forward", "hard_drop": "pause", "soft_drop": "pause",
			"rotate_cw": "faster", "rotate_ccw": "slower"}
		if down and cmds.has(action):
			game.replay_control(cmds[action])
		get_viewport().set_input_as_handled()
		return
	if down:
		if action != "":
			touch_held[idx] = action
			_push(action, true, TOUCH_SOURCE + idx)
		elif stats.get("state", "") in ["finished", "top_out"]:
			_push("restart", true, TOUCH_SOURCE + idx)
			_push("restart", false, TOUCH_SOURCE + idx)
	elif event is InputEventScreenTouch:
		if touch_held.has(idx):
			_push(touch_held[idx], false, TOUCH_SOURCE + idx)
			touch_held.erase(idx)
	elif touch_held.has(idx) and action != touch_held[idx]:
		_push(touch_held[idx], false, TOUCH_SOURCE + idx)
		touch_held.erase(idx)
		if action != "":
			touch_held[idx] = action
			_push(action, true, TOUCH_SOURCE + idx)
	get_viewport().set_input_as_handled()



func _process(delta: float) -> void:
	_net_web_receive()
	if net_role == "host" and RiceltrisGame.net_native() and game.net_poll_host():
		pages.refresh("lan")
	if not pages.visible or net.get("active", false):
		game.tick(delta)
	_net_web_send()
	_net_follow()
	_poll_web_import()
	var now := Time.get_ticks_msec() / 1000.0
	var heard := {}
	for ev in game.pop_events():
		if ev.has("cue") and not heard.has(ev.cue + str(ev.variant)):
			heard[ev.cue + str(ev.variant)] = true
			play_cue(ev.cue, ev.variant)
		match ev.type:
			"clear":
				callout = _callout_for(ev)
				callout_at = now
			"finesse_fault":
				finesse_at = now
			"lines_cleared":
				flashes.append([ev.rows, now])
			"started":
				callout = []
				go_at = now
			"finished", "top_out":
				if not game.in_replay():
					_save_replay()
	if worker:
		for msg in game.bot_take_messages():
			worker.postMessage(msg)
	for ev in game.pop_bot_events():
		match ev.type:
			"clear":
				bot_callout = _callout_for(ev)
				bot_callout_at = now
			"lines_cleared":
				bot_flashes.append([ev.rows, now])
	if pages.visible:
		return
	var new_board := game.get_board_bytes()
	var new_bot := game.get_bot_board_bytes() if stats.get("versus", false) else PackedByteArray()
	var changed := new_board != board or new_bot != bot_board or input_changed
	board = new_board
	bot_board = new_bot
	input_changed = false
	stats = game.get_stats()
	if stats.versus:
		bot_stats = game.get_bot_stats()
	var animating: bool = not flashes.is_empty() or not bot_flashes.is_empty() or now - callout_at < CALLOUT_TIME \
		or now - bot_callout_at < CALLOUT_TIME or now - go_at < 0.6 or now - finesse_at < CALLOUT_TIME \
		or stats.state == "countdown" or not touch_held.is_empty() or game.in_replay()
	if changed or animating or now - drawn_at >= IDLE_REDRAW:
		history = game.get_history()
		bot_history = game.get_bot_history() if stats.versus else PackedFloat32Array()
		drawn_at = now
		queue_redraw()


func _callout_for(ev: Dictionary) -> Array:
	var out := []
	if ev.b2b_bonus:
		out.append(["B2B ×%d" % ev.b2b, Style.ACCENT])
	var color := Style.TEXT
	if ev.spin != "none":
		color = Style.PIECES[ev.piece]
	elif ev.lines >= 4:
		color = Style.PIECES[1]
	if ev.title != "":
		out.append([ev.title, color])
	if ev.combo >= 1:
		out.append(["%d COMBO" % ev.combo, Style.PIECES[3]])
	if ev.all_clear:
		out.append(["ALL CLEAR", Style.PIECES[6]])
	if ev.attack > 0:
		out.append(["+%d" % ev.attack, Style.BAD])
	return out


func _fmt_time(ms: float) -> String:
	var t := int(ms)
	return "%d:%02d.%03d" % [t / 60000, (t / 1000) % 60, t % 1000]



func _text(pos: Vector2, text: String, size: int, color: Color, weight := 500, width := -1.0,
		align := HORIZONTAL_ALIGNMENT_LEFT) -> void:
	draw_string(Style.font(weight), pos, text, align, width, size, color)


func _block(r: Rect2, k: int, ghost := false, dim := false) -> void:
	Blocks.draw(self, r, k, skin_style, skin_colors, ghost, dim, skin_tex, skin_src)


func _mini(kind: int, origin: Vector2, mini: float, dim := false) -> void:
	Blocks.piece(self, kind, origin, mini, skin_style, skin_colors, dim, skin_tex, skin_src)


func _board(bytes: PackedByteArray, pos: Vector2, cell: float, fl: Array) -> Rect2:
	var w := RiceltrisGame.BOARD_WIDTH
	var h := RiceltrisGame.BOARD_HEIGHT
	var above := RiceltrisGame.SHOWN_ABOVE
	var field := Rect2(pos + Vector2(0, above * cell), Vector2(w, h - above) * cell)
	draw_style_box(Style.cached_box(Style.FIELD, Style.LINE, 2, Vector2.ZERO), field.grow(4))
	var dot := maxf(1.0, roundf(cell * 0.08))
	var dots := PackedVector2Array()
	for gy in range(above + 1, h):
		for gx in range(1, w):
			if bytes[gy * w + gx] or bytes[gy * w + gx - 1] or bytes[(gy - 1) * w + gx] or bytes[(gy - 1) * w + gx - 1]:
				continue
			var p := pos + Vector2(gx, gy) * cell
			dots.append(p - Vector2(dot * 0.5, 0))
			dots.append(p + Vector2(dot * 0.5, 0))
	if not dots.is_empty():
		draw_multiline(dots, Style.GRID, dot)
	for i in bytes.size():
		var c := bytes[i]
		if c != 0:
			_block(Rect2(pos + Vector2(i % w, i / w) * cell, Vector2(cell, cell)), c & 0x0f, c & GHOST != 0)
	var now := Time.get_ticks_msec() / 1000.0
	for f in fl:
		var t: float = now - f[1]
		if t < FLASH_TIME:
			var k: float = 1.0 - t / FLASH_TIME
			for r in f[0]:
				draw_rect(Rect2(pos + Vector2(0, r * cell), Vector2(w * cell, cell)), Color(1, 1, 1, k * k))
	return field


func _meter(field: Rect2, pending: int, cell: float) -> void:
	if pending > 0:
		var hgt := minf(pending * cell, field.size.y)
		draw_rect(Rect2(field.position.x - cell * 0.45, field.end.y - hgt, cell * 0.25, hgt), Style.BAD)


func _center(field: Rect2, text: String, size: int, color: Color, dy := 0.0, weight := 700) -> void:
	_text(Vector2(field.position.x, field.get_center().y + dy), text, size, color, weight, field.size.x, HORIZONTAL_ALIGNMENT_CENTER)


func _callout(entries: Array, at: float, x: float, y: float, width: float, fs: int) -> float:
	var age := Time.get_ticks_msec() / 1000.0 - at
	if age >= CALLOUT_TIME:
		return y
	var alpha := clampf(CALLOUT_TIME - age, 0.0, 1.0)
	for entry in entries:
		_text(Vector2(x, y), entry[0], int(fs * 1.2), Color(entry[1], alpha), 700, width, HORIZONTAL_ALIGNMENT_CENTER)
		y += fs * 1.55
	return y


func _graph(r: Rect2, name: String, idx: int, decimals: int, min_top: float, fs: int) -> void:
	var series := [[history, YOU]]
	if bot_history.size() > 0:
		series.append([bot_history, Style.ACCENT])
	var max_t := 10000.0
	var max_v := min_top
	for sr in series:
		var hist: PackedFloat32Array = sr[0]
		for i in range(0, hist.size(), 3):
			max_t = maxf(max_t, hist[i])
			max_v = maxf(max_v, hist[i + idx])
	max_v = ceilf(max_v * 1.15)
	var header := fs * 1.4
	var plot := Rect2(r.position + Vector2(0, header), r.size - Vector2(0, header))
	draw_style_box(Style.cached_box(Style.SURFACE, Style.LINE, 1, Vector2.ZERO), plot)
	var x := r.position.x
	var tsize := int(fs * 0.8)
	_text(Vector2(x, r.position.y + fs), name, tsize, Style.MUTED, 700)
	x += Style.font(700).get_string_size(name + "  ", HORIZONTAL_ALIGNMENT_LEFT, -1, tsize).x
	for sr in series:
		var hist: PackedFloat32Array = sr[0]
		var cur := hist[hist.size() - 3 + idx] if hist.size() >= 3 else 0.0
		var txt := ("%." + str(decimals) + "f") % cur
		_text(Vector2(x, r.position.y + fs), txt, tsize, sr[1], 700)
		x += Style.font(700).get_string_size(txt + "  ", HORIZONTAL_ALIGNMENT_LEFT, -1, tsize).x
	for sr in series:
		var hist: PackedFloat32Array = sr[0]
		var pts := PackedVector2Array()
		for i in range(0, hist.size(), 3):
			pts.append(plot.position + Vector2(hist[i] / max_t * plot.size.x, plot.size.y * (1.0 - hist[i + idx] / max_v)))
		if pts.size() >= 2:
			draw_polyline(pts, sr[1], maxf(1.5, fs * 0.12), true)


func _stat_block(x: float, y: float, label: String, value: String, fs: int, color := Style.TEXT) -> float:
	_text(Vector2(x, y), label.to_upper(), int(fs * 0.62), Style.MUTED, 700)
	_text(Vector2(x, y + fs * 1.15), value, int(fs * 1.05), color, 700)
	return y + STAT_ROW * fs


func _input_overlay(x: float, bottom: float, width: float, cell: float, now: float) -> void:
	var gap := maxf(2.0, cell * 0.12)
	var k := floorf(minf((width - 3 * gap) / 4.0, cell * 1.25))
	var top := bottom - 2 * k - gap
	for row in OVERLAY_LAYOUT.size():
		for i in OVERLAY_LAYOUT[row].size():
			var action: String = OVERLAY_LAYOUT[row][i]
			var r := Rect2(x + i * (k + gap), top + row * (k + gap), k, k)
			var lit: bool = input_held.get(action, false) or now - input_at.get(action, -10.0) < OVERLAY_FLASH
			var col: Color = InputDiagram.ACTION_COLORS[action]
			draw_rect(r, col if lit else Style.SURFACE)
			draw_rect(r, col if lit else Style.LINE, false, 1.0)
			Icons.action(self, action, r, Style.BG if lit else Style.MUTED)


func _draw_touch() -> void:
	var held := touch_held.values()
	for tb in touch_buttons:
		var r: Rect2 = tb[1]
		var on: bool = tb[0] in held
		draw_style_box(Style.cached_box(Color(Style.ACCENT, 0.3) if on else Color(Style.RAISED, 0.7),
			Style.ACCENT if on else Style.LINE, 2, Vector2.ZERO), r)
		var c := r.get_center()
		var a := r.size.x * 0.2
		var col := Style.TEXT
		match tb[2]:
			"left":
				draw_colored_polygon(PackedVector2Array([c + Vector2(-a, 0), c + Vector2(a * 0.7, -a), c + Vector2(a * 0.7, a)]), col)
			"right":
				draw_colored_polygon(PackedVector2Array([c + Vector2(a, 0), c + Vector2(-a * 0.7, -a), c + Vector2(-a * 0.7, a)]), col)
			"down":
				draw_colored_polygon(PackedVector2Array([c + Vector2(0, a), c + Vector2(-a, -a * 0.7), c + Vector2(a, -a * 0.7)]), col)
			"hard":
				draw_colored_polygon(PackedVector2Array([c + Vector2(0, a * 0.6), c + Vector2(-a, -a), c + Vector2(a, -a)]), col)
				draw_rect(Rect2(c + Vector2(-a, a * 0.8), Vector2(2 * a, a * 0.3)), col)
			_:
				var fs := int(r.size.x * 0.22)
				_text(Vector2(r.position.x, c.y + fs * 0.35), tb[2], fs, col, 700, r.size.x, HORIZONTAL_ALIGNMENT_CENTER)


func _draw_replay_bar(vp: Vector2, fs: int) -> void:
	var info: Dictionary = game.replay_info()
	if info.is_empty():
		return
	var state := "Paused" if info.paused else ("Finished" if info.finished else "Replay")
	var w := minf(vp.x - 24, fs * 30.0)
	var r := Rect2((vp.x - w) / 2, 12, w, fs * 2.8)
	draw_style_box(Style.cached_box(Color(Style.SURFACE, 0.94), Style.LINE, 1, Vector2.ZERO), r)
	var k: float = info.position_ms / maxf(1.0, info.duration_ms)
	draw_rect(Rect2(r.position.x + 12, r.end.y - 8, (r.size.x - 24) * k, 3), Style.ACCENT)
	draw_rect(Rect2(r.position.x + 12 + (r.size.x - 24) * k, r.end.y - 8, (r.size.x - 24) * (1.0 - k), 3), Style.LINE)
	var head := "%s   %s / %s   %s×" % [state, _fmt_time(info.position_ms), _fmt_time(info.duration_ms), str(info.speed)]
	_text(Vector2(r.position.x, r.position.y + fs * 1.15), head, fs, Style.ACCENT, 700, w, HORIZONTAL_ALIGNMENT_CENTER)
	var hint := "◀ ▶ seek   drop pause   CW / CCW speed   Menu exits" if touch_on else "Space pause   ← → seek   ↑ ↓ speed   R restart   Esc exit"
	_text(Vector2(r.position.x, r.position.y + fs * 2.05), hint, int(fs * 0.7), Style.MUTED, 500, w, HORIZONTAL_ALIGNMENT_CENTER)


func _draw() -> void:
	if stats.is_empty():
		return
	var w := RiceltrisGame.BOARD_WIDTH
	var h := RiceltrisGame.BOARD_HEIGHT
	var above := RiceltrisGame.SHOWN_ABOVE
	var versus: bool = stats.versus and not bot_stats.is_empty() and bot_board.size() == board.size()
	var play := _touch_layout(get_viewport_rect().size)
	if touch_on:
		_draw_touch()
	var vp := play.size
	var compact := not versus and vp.x < vp.y
	var total := 39.0 if versus else (19.4 if compact else 24.0)
	var cell := floorf(minf(vp.y * 0.94 / h, vp.x / (total + 1.0)))
	if cell < 6:
		return
	var mini := floorf(cell * (0.5 if compact else 0.62))
	var side := cell * (4.7 if compact else 7.0)
	var x0 := play.position.x + floorf((vp.x - (total - (0.0 if versus or compact else 2.0)) * cell) / 2.0)
	var board_pos := Vector2(x0 + side, play.position.y + floorf((vp.y - h * cell) / 2.0))
	var left_x := x0
	var right_x := board_pos.x + w * cell + cell * (0.6 if compact else 0.9)
	var fs := int(cell * 0.6)
	var now := Time.get_ticks_msec() / 1000.0
	flashes = flashes.filter(func(f): return now - f[1] < FLASH_TIME)
	bot_flashes = bot_flashes.filter(func(f): return now - f[1] < FLASH_TIME)

	var field := _board(board, board_pos, cell, flashes)
	_meter(field, stats.pending, cell)
	var top := board_pos.y + above * cell
	var pw := side - cell
	_text(Vector2(left_x, top + fs), "HOLD", int(fs * 0.75), Style.MUTED, 700, pw, HORIZONTAL_ALIGNMENT_CENTER)
	if stats.hold > 0:
		_mini(stats.hold, Vector2(left_x + (pw - 4 * mini) / 2.0, top + fs * 1.7), mini, stats.hold_used)
	_text(Vector2(right_x, top + fs), "NEXT", int(fs * 0.75), Style.MUTED, 700, 4 * mini, HORIZONTAL_ALIGNMENT_CENTER)
	var nxt: PackedByteArray = stats.next
	for i in nxt.size():
		_mini(nxt[i], Vector2(right_x, top + fs * 1.7 + i * 3 * mini), mini)

	var gx := right_x - cell * 0.2
	var gw := (3.6 if versus else 5.6) * cell
	var g_top := top + fs * 1.7 + 15 * mini + cell * 0.6
	var g_h := (field.end.y - g_top - cell * 0.5) / 2.0
	if g_h > cell * 2.5 and not compact:
		_graph(Rect2(gx, g_top, gw, g_h - cell * 0.3), "PPS", 1, 2, 1.0, fs)
		_graph(Rect2(gx, g_top + g_h + cell * 0.2, gw, g_h - cell * 0.3), "APM", 2, 0, 10.0, fs)

	var y := _callout(callout, callout_at, left_x, top + fs * 2.4 + 3 * mini, pw, fs)
	if now - finesse_at < CALLOUT_TIME:
		_text(Vector2(left_x, y), "finesse", int(fs * 0.8), Style.BAD, 700, pw, HORIZONTAL_ALIGNMENT_CENTER)

	var primary := ["Lines", str(stats.lines)]
	if stats.goal > 0:
		primary = ["Progress", "%d / %d" % [stats.progress, stats.goal]]
	var cheese: bool = stats.mode_name.begins_with("Cheese")
	var blocks := [
		primary, ["Time", _fmt_time(stats.time_ms)], ["Blocks" if cheese else "Pieces", str(stats.pieces)],
		["PPS", "%.2f" % stats.pps], ["APM", "%.1f" % stats.apm], ["KPP", "%.2f" % stats.kpp], ["Finesse", str(stats.finesse)],
	]
	if cheese:
		blocks.remove_at(5)
	var cols := 1 if compact else 2
	var half := pw / cols
	var rows := ceili(blocks.size() / float(cols))
	y = field.end.y - rows * STAT_ROW * fs - fs * 1.6
	var mode_name: String = "LAN Match" if net.get("active", false) else stats.mode_name
	_text(Vector2(left_x, y), mode_name, int(fs * 0.9), Style.ACCENT, 700)
	y += fs * 1.0
	for i in blocks.size():
		var bx := left_x + (i % cols) * half
		var by := y + int(i / cols) * STAT_ROW * fs
		_stat_block(bx, by, blocks[i][0], blocks[i][1], fs, Style.BAD if blocks[i][0] == "Finesse" and stats.finesse > 0 else Style.TEXT)
	if not versus and not game.in_replay():
		_input_overlay(left_x, y - fs * 2.6, pw, cell, now)

	var bot_field := Rect2()
	if versus:
		var bot_pos := Vector2(board_pos.x + w * cell + 5.0 * cell, board_pos.y)
		bot_field = _board(bot_board, bot_pos, cell, bot_flashes)
		_meter(bot_field, bot_stats.pending, cell)
		var px := bot_pos.x + w * cell + cell * 0.7
		_text(Vector2(px, top + fs), str(bot_stats.get("name", "Cold Clear")).to_upper(), int(fs * 0.9), Style.ACCENT, 700, pw * 1.8)
		if net.get("active", false):
			var line := "Round %d   %d - %d" % [net.round, net.score_you, net.score_them]
			if net.rematch_them and not net.rematch_you:
				line += "   rematch?"
			_text(Vector2(px, top + fs * 1.8), line, int(fs * 0.7), Style.MUTED, 600, pw * 1.8)
		var qy := top + fs * (3.4 if net.get("active", false) else 2.4)
		var qx := px + pw - 4 * mini
		_text(Vector2(px, qy), "HOLD", int(fs * 0.7), Style.MUTED, 700, 4 * mini, HORIZONTAL_ALIGNMENT_CENTER)
		_text(Vector2(qx, qy), "NEXT", int(fs * 0.7), Style.MUTED, 700, 4 * mini, HORIZONTAL_ALIGNMENT_CENTER)
		if bot_stats.hold > 0:
			_mini(bot_stats.hold, Vector2(px, qy + fs * 0.6), mini, bot_stats.hold_used)
		var bot_next: PackedByteArray = bot_stats.next
		for i in bot_next.size():
			_mini(bot_next[i], Vector2(qx, qy + fs * 0.6 + i * 3 * mini), mini)
		y = qy + fs * 0.6 + 15 * mini + fs * 0.4
		var n: int = bot_stats.nodes
		var bot_blocks := [
			["APM", "%.1f" % bot_stats.apm], ["PPS", "%.2f" % bot_stats.pps],
			["Attack", str(bot_stats.attack)], ["Lines", str(bot_stats.lines)],
		]
		if not bot_stats.replay and not bot_stats.get("online", false):
			bot_blocks.append(["Search", ("%.1fM" % (n / 1e6)) if n >= 1000000 else ("%dk" % (n / 1000))])
			bot_blocks.append(["Pace", "turns" if bot_stats.turn_based else "%.1f/s" % bot_stats.bot_pps])
		for i in bot_blocks.size():
			_stat_block(px + (i % 2) * half, y + int(i / 2) * STAT_ROW * fs, bot_blocks[i][0], bot_blocks[i][1], fs)
		y += ceili(bot_blocks.size() / 2.0) * STAT_ROW * fs
		_callout(bot_callout, bot_callout_at, px, y + fs, pw, fs)

	_draw_replay_bar(get_viewport_rect().size, fs)

	var retry := "Tap to retry" if touch_on else "R to retry"
	match stats.state:
		"countdown":
			_center(field, str(stats.countdown), int(cell * 5), Style.TEXT, cell * 1.5)
			if versus:
				_center(bot_field, str(stats.countdown), int(cell * 5), Style.TEXT, cell * 1.5)
		"playing":
			if now - go_at < 0.5:
				_center(field, "GO", int(cell * 4), Style.ACCENT, cell * 1.2)
				if versus:
					_center(bot_field, "GO", int(cell * 4), Style.ACCENT, cell * 1.2)
		"finished":
			if versus:
				_center(field, "YOU WIN", int(fs * 1.9), Style.ACCENT)
				_center(field, retry.replace("retry", "rematch"), int(fs * 0.8), Style.MUTED, fs * 1.6, 500)
			else:
				_center(field, "CLEAR", int(fs * 1.6), Style.GOOD, -fs)
				_center(field, _fmt_time(stats.time_ms), int(fs * 1.5), Style.TEXT, fs * 0.8)
				if cheese:
					_center(field, "%d blocks" % stats.pieces, int(fs * 1.0), Style.ACCENT, fs * 2.2)
				_center(field, retry, int(fs * 0.8), Style.MUTED, fs * (3.6 if cheese else 2.4), 500)
		"top_out":
			_center(field, "K.O." if versus else "TOP OUT", int(fs * 1.7), Style.BAD)
			_center(field, retry.replace("retry", "rematch") if versus else retry, int(fs * 0.8), Style.MUTED, fs * 1.6, 500)
	if net.get("phase", "") == "closed":
		_center(field, "DISCONNECTED", int(fs * 1.4), Style.BAD, -fs)
		_center(field, str(net.reason), int(fs * 0.75), Style.MUTED, fs * 0.6, 500)
		_center(field, "Esc for the menu", int(fs * 0.75), Style.MUTED, fs * 1.8, 500)
	if versus and bot_stats.state == "top_out":
		_center(bot_field, "K.O.", int(fs * 1.7), Style.BAD)
