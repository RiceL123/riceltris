extends Node2D

## Emitted when Style.light changes, for everything drawn in the theme to be drawn again.
signal theme_changed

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
const CALLOUT_TIME := 1.3
const CALLOUT_UNDER := 2.0
const STICK_DEADZONE := 0.5
const TOUCH_SOURCE := 200
const OVERLAY_FLASH := 0.12
const IDLE_REDRAW := 0.1
## How long a garbage meter flashes white when an attack lands on it, in ms.
const LAND_MS := 180.0
const MAX_FPS := 60
const OVERLAY_LAYOUT := [["rotate_ccw", "rotate_cw", "rotate_180", "hold"], ["move_left", "soft_drop", "move_right", "hard_drop"]]
const SIDE := 12
const BOARD_COL := SIDE + 1
const NEXT_COL := BOARD_COL + 23
const PANEL := NEXT_COL + SIDE
const GAP := 0
const PIECE := 0.8
const STATS_ROW := 15
const REPLAY_ROWS := 2
## A player's frame: how far down the grid it starts, and its height. See _panel_frame.
const FRAME_TOP := 0.74
const FRAME_ROWS := 22.65
## The light theme's panels, in columns: the bezel's corners, how far in from its edges the wells in its corners stand
## (and the wells from each other), and so the wells' own corners, which keep the curve of the bezel's around them. Its
## boxes reach this many rows higher than the dark theme's, for the tab with their name to clear the first piece.
const BEZEL_R := 1.8
const BEZEL_PAD := 0.6
const WELL_R := BEZEL_R - BEZEL_PAD
const BOX_LIFT := 0.35
## Least room over and under the frames: in pixels for the buttons along the edges of the window, and in rows for
## a piece entering over the frame and the score of a LAN match under it.
const EDGE := 46.0
const MARGIN := 1.2
const BRUSHES := [8, 1, 2, 3, 4, 5, 6, 7, 0]
const BRUSH_CELL := 34.0
## The themes, in the order of the light/dark/system switch the theme button steps through: the system's choice of
## light or dark, the light one, the dark one. Each with its name and its icon.
const THEMES := [["system", "System", "system"], ["light", "Light", "sun"], ["dark", "Dark", "moon"]]
## How often, in seconds, the system's choice of light or dark is looked at again while the theme follows it.
const THEME_CHECK := 1.0

const ACTION_IDS := {
	"move_left": 0, "move_right": 1, "soft_drop": 2, "hard_drop": 3,
	"rotate_cw": 4, "rotate_ccw": 5, "rotate_180": 6, "hold": 7, "restart": 8,
}
const ACTION_ORDER := InputDiagram.ACTION_ORDER
const ACTION_LABELS := InputDiagram.ACTION_LABELS
## Key combinations that work anywhere, in or out of a game.
const SHORTCUTS := ["search", "settings"]
const SHORTCUT_LABELS := {"search": "Search", "settings": "In-game settings"}
const MODIFIER_KEYS := [KEY_NONE, KEY_CTRL, KEY_SHIFT, KEY_ALT, KEY_META]
const MODES := [
	{"name": "40L Sprint", "short": "Sprint", "sub": "Clear 40 lines as fast as you can.", "mode": RiceltrisGame.MODE_SPRINT, "goal": 40, "tint": 1,
		"art": "sprint", "icon": "sprint", "key": "sprint"},
	{"name": "Blitz", "sub": "Two minutes. Score as much as you can; it speeds up every 10 lines.", "mode": RiceltrisGame.MODE_BLITZ, "goal": 120, "tint": 3,
		"art": "blitz", "icon": "blitz", "key": "blitz"},
	{"name": "Cheese 100", "short": "Cheese", "sub": "A hundred rows of garbage to dig through.", "mode": RiceltrisGame.MODE_CHEESE, "goal": 100, "tint": 2,
		"art": "cheese", "icon": "cheese", "key": "cheese100"},
	{"name": "Zen", "sub": "No goal, no clock pressure. Just stack.", "mode": RiceltrisGame.MODE_ZEN, "goal": 0, "tint": 6, "art": "zen", "icon": "zen", "key": "zen"},
	{"name": "Versus", "sub": "Battle Cold Clear 2 head to head: garbage, spins, combos and all.", "mode": RiceltrisGame.MODE_VERSUS, "goal": 0, "tint": 7,
		"art": "versus", "icon": "versus", "key": "versus"},
]
const LEGACY_MODES := ["sprint", "cheese100", "cheese100", "cheese100", "zen", "versus"]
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
	"mode": "versus", "randomizer": 0, "das": 120.0, "arr": 5.0, "sdf": 300.0, "volume": 40.0,
	"skin": "", "sound_pack": "", "name": "", "passthrough": 0, "host_port": 0, "public_ip": "", "bot_turn_based": true, "bot_pps": 1.5, "bot_think": 0.0,
	"input_hud": true, "shake": true, "effects": true, "parallax": true, "versus_intro": true, "theme": "system",
	# What the volume goes back to from mute; 0 while that isn't known.
	"volume_unmuted": 0.0,
}
## What a settings file that lacks one of these means by it: the defaults from before they were made easier for new
## players, so that nobody's handling or volume changes under them.
const BEFORE := {"das": 100.0, "arr": 0.0, "sdf": float(SDF_INSTANT), "volume": 60.0}
## The least and most of the numbers in a settings file.
const RANGES := {"das": [0.0, 5000.0], "arr": [0.0, 5000.0], "sdf": [1.0, float(SDF_INSTANT)], "volume": [0.0, 100.0], "randomizer": [0, 2]}
var bot_params := {}
## Shortcut id to its key, or null when it has none.
var shortcuts := {}
var pages: Pages
## Updates the desktop app from the project's releases (ui/updater.gd).
var updater := Updater.new()
var volume := preload("res://ui/volume.gd").new(self)
var played := false
var reduced_motion := false
## The theme chosen for this visit from the address (?theme=), shown in place of the setting until one is picked.
var _visit_theme := ""
var _theme_checked := 0.0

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
var callout_row := 0.0
var bot_callout_row := 0.0
var callout_under := 0.0
var bot_callout_under := 0.0
var callout_col := 0.0
var bot_callout_col := 0.0
var finesse_at := -100.0
var go_at := -100.0
var flashes: Array = []
var bot_flashes: Array = []

var source_ids := {}
var input_held := {}
var input_changed := false
var drawn_at := -100.0
## What the last drawing showed besides moving things, and whether something moved since.
var _shown := []
var _moved := false
var input_at := {}
var stick_held := {}
var _steers := {}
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

var _hud: CanvasLayer
var _chips: HBoxContainer
var _finish: HBoxContainer
var _vod: HBoxContainer
var _replay_bar: ReplayBar
var last_replay := ""
var _danger := false
var brush := 8
var _painting := -1
var _field := {}
var _bot_field := {}
## While an attack is in flight the receiver's meter keeps showing what it showed before: at most `value`
## until `until` (fx clock, ms), then it flashes as the shot lands.
var meter_hold := {"value": 0, "until": -1e9}
var bot_meter_hold := {"value": 0, "until": -1e9}
## The PPS and APM chart tops both players share.
var _peaks := [1.1, 11.0]
var _fx: Array[FxLayer] = []
var _fx_now := 0.0
var _over := RID()
## The announcement of who plays who over a versus game's countdown, and how much of the countdown was left last frame.
var _intro := VersusIntro.new()
var _intro_left := -1.0
## The game's picture, in the order it is painted: each part is only painted again when it changes.
var _table := Node2D.new()
var _brush_layer := DrawLayer.under(_table)
var _seats: Array[Seat] = [Seat.new(_table), Seat.new(_table)]
var _keys_layer := DrawLayer.under(_table)
var _notes_layer := DrawLayer.under(_table)
var _brush_rects: Array = []
var _u := 10.0
var _c := 20.0
var _ox := 0.0
var _oy := 0.0


## One player's side of the table. `shaken` carries what moves when the board shakes.
class Seat:
	var panel: DrawLayer
	var shaken := Node2D.new()
	var hold: DrawLayer
	var board: DrawLayer
	var next: DrawLayer
	var graphs: DrawLayer
	var lines: Array[DrawLayer] = []
	var _root := Node2D.new()

	func _init(table: Node2D) -> void:
		table.add_child(_root)
		panel = DrawLayer.under(_root)
		_root.add_child(shaken)
		hold = DrawLayer.under(shaken)
		board = DrawLayer.under(shaken)
		next = DrawLayer.under(shaken)
		graphs = DrawLayer.under(_root)

	func line(i: int) -> DrawLayer:
		while lines.size() <= i:
			lines.append(DrawLayer.under(_root))
		return lines[i]

	func settle() -> void:
		for l: DrawLayer in [panel, hold, board, next, graphs] + lines:
			l.settle()


func _ready() -> void:
	RenderingServer.set_default_clear_color(Style.bg())
	Engine.max_fps = MAX_FPS
	OS.low_processor_usage_mode = true
	OS.low_processor_usage_mode_sleep_usec = 1000
	Input.use_accumulated_input = false
	reduced_motion = _detect_reduced_motion()
	default_bindings()
	_controller_ui()
	_load_settings()
	_visit_theme = _url_theme()
	_apply_theme(false)
	load_skin()
	load_sound_pack()
	_apply_handling()
	touch_on = DisplayServer.is_touchscreen_available()
	for i in 12:
		var p := AudioStreamPlayer.new()
		add_child(p)
		sfx_players.append(p)
	add_child(_table)
	game.fx_init(FxLayer.capacity())
	for who in 2:
		var layer := FxLayer.new(who, game.fx_capacity())
		add_child(layer)
		_fx.append(layer)
	add_child(_intro)
	_over = RenderingServer.canvas_item_create()
	RenderingServer.canvas_item_set_parent(_over, get_canvas_item())
	RenderingServer.canvas_item_set_draw_index(_over, 1 << 20)
	_fx_sync()
	add_child(updater)
	pages = Pages.new(self)
	add_child(pages)
	add_child(volume)
	_build_hud()
	get_viewport().size_changed.connect(_place_chips)
	theme_changed.connect(_restyle_game)
	if RiceltrisGame.bot_external() and OS.has_feature("web"):
		worker_callback = JavaScriptBridge.create_callback(_on_worker_message)
		worker_error_callback = JavaScriptBridge.create_callback(_on_worker_error)
		_start_worker()
	var url_mode := _url_mode()
	if url_mode >= 0:
		cfg.mode = MODES[url_mode].key
		start_mode(url_mode)
	else:
		_new_game()
		open_pages("play")


func _detect_reduced_motion() -> bool:
	if OS.has_feature("web"):
		return bool(JavaScriptBridge.eval("matchMedia('(prefers-reduced-motion: reduce)').matches"))
	var out := []
	match OS.get_name():
		"macOS":
			if OS.execute("defaults", ["read", "com.apple.universalaccess", "reduceMotion"], out) == 0:
				return str(out[0]).strip_edges() == "1"
		"Windows":
			if OS.execute("reg", ["query", "HKCU\\Control Panel\\Desktop\\WindowMetrics", "/v", "MinAnimate"], out) == 0:
				return str(out[0]).strip_edges().ends_with("0")
		"Linux", "FreeBSD", "NetBSD", "OpenBSD", "BSD":
			var home := OS.get_environment("XDG_CONFIG_HOME")
			if home == "":
				home = OS.get_environment("HOME") + "/.config"
			var section := ""
			for line in FileAccess.get_file_as_string(home + "/kdeglobals").split("\n"):
				var l := line.strip_edges()
				if l.begins_with("["):
					section = l
				elif section == "[KDE]" and l.begins_with("AnimationDurationFactor="):
					return float(l.get_slice("=", 1)) == 0.0
			if OS.execute("gsettings", ["get", "org.gnome.desktop.interface", "enable-animations"], out) == 0:
				return str(out[0]).strip_edges() == "false"
	return false


func _build_hud() -> void:
	_hud = CanvasLayer.new()
	add_child(_hud)
	_chips = HBoxContainer.new()
	_chips.add_theme_constant_override("separation", 6)
	_hud.add_child(_chips)
	_finish = HBoxContainer.new()
	_finish.add_theme_constant_override("separation", 8)
	_finish.visible = false
	for b in [Pages.chip("Watch replay", "W", watch_last, true), Pages.chip("Retry", "R", retry)]:
		b.focus_mode = Control.FOCUS_NONE
		_finish.add_child(b)
	_hud.add_child(_finish)
	_vod = HBoxContainer.new()
	_vod.add_theme_constant_override("separation", 8)
	_vod.visible = false
	var back := Pages.chip("Back to replay", "Esc", back_to_replay, true)
	back.focus_mode = Control.FOCUS_NONE
	_vod.add_child(back)
	_hud.add_child(_vod)
	_replay_bar = ReplayBar.new(self)
	_replay_bar.visible = false
	_hud.add_child(_replay_bar)
	_refresh_chips()


func _refresh_chips() -> void:
	for c in _chips.get_children():
		c.queue_free()
	var settings := Pages.chip("Settings", "" if touch_on else shortcut_text("settings"), func() -> void: open_settings())
	var menu := Pages.chip("Menu", "" if touch_on else "Esc", func() -> void: _leave_game())
	for b in [settings, menu]:
		b.focus_mode = Control.FOCUS_NONE
		_chips.add_child(b)
	_place_chips.call_deferred()


func _place_chips() -> void:
	if not _chips:
		return
	var vp := get_viewport_rect().size
	var w := _chips.get_combined_minimum_size()
	_chips.size = w
	_chips.position = Vector2(vp.x - 12 - w.x, 10)
	_hud.visible = not pages.is_open()
	var fw := _finish.get_combined_minimum_size()
	_finish.size = fw
	_finish.position = Vector2((vp.x - fw.x) / 2.0, vp.y - 10 - fw.y)
	var vw := _vod.get_combined_minimum_size()
	_vod.size = vw
	_vod.position = Vector2(vp.x - 12 - vw.x, vp.y - 10 - vw.y)
	# In the middle of the edge under the frames, between the buttons on a touch screen.
	var play := _touch_layout(vp)
	_replay_bar.size = _replay_bar.get_combined_minimum_size()
	_replay_bar.position = Vector2(clampf(play.get_center().x - _replay_bar.size.x / 2.0, 0.0, maxf(0.0, vp.x - _replay_bar.size.x)),
		play.end.y - 6 - _replay_bar.size.y).floor()


## Draws the game again in the theme now chosen: the kept drawings of the table and the chips over it.
func _restyle_game() -> void:
	RenderingServer.set_default_clear_color(Style.bg())
	var todo: Array[Node] = [_table]
	while not todo.is_empty():
		var n: Node = todo.pop_back()
		if n is CanvasItem:
			(n as CanvasItem).queue_redraw()
		todo.append_array(n.get_children())
	_replay_bar.restyle()
	for row: Control in [_chips, _finish, _vod]:
		for b in row.get_children():
			if b.has_meta("fit"):
				(b.get_meta("fit") as Callable).call()
			(b as CanvasItem).queue_redraw()
	_place_chips.call_deferred()
	queue_redraw()


func can_watch_last() -> bool:
	return last_replay != "" and not net.get("active", false) and not game.in_replay() and not game.in_practice() \
		and stats.get("state", "") in ["finished", "top_out"]


func watch_last() -> void:
	if can_watch_last():
		watch_replay(last_replay)


func retry() -> void:
	_push("restart", true, 0)
	_push("restart", false, 0)


func _sync_finish() -> void:
	var show := can_watch_last() and not pages.is_open()
	if _finish.visible != show:
		_finish.visible = show
		_place_chips()
	var replay: bool = game.in_replay() and not pages.is_open()
	var drill: bool = game.in_practice() and not pages.is_open()
	if _vod.visible != drill or _replay_bar.visible != replay:
		_vod.visible = drill
		_replay_bar.visible = replay
		_place_chips()
	if replay:
		_replay_bar.follow(game.replay_info())


## What the keys and the buttons of a replay do: "pause", "back", "forward", "slower", "faster" or "restart".
func replay_control(cmd: String) -> void:
	game.replay_control(cmd)
	callout = []
	flashes = []
	bot_flashes = []


func exit_replay() -> void:
	game.stop_replay()
	open_pages("replays")


func practice() -> void:
	if game.practice():
		_after_vod_switch()


func back_to_replay() -> void:
	if game.back_to_replay():
		_after_vod_switch()


func _after_vod_switch() -> void:
	_release_inputs()
	callout = []
	bot_callout = []
	flashes = []
	bot_flashes = []
	get_viewport().gui_release_focus()
	_sync_finish()
	queue_redraw()


func _key_bound(key: Key) -> bool:
	for action in ACTION_ORDER:
		for e in InputMap.action_get_events(action):
			if e is InputEventKey and (e.physical_keycode == key or e.keycode == key):
				return true
	return false


func _url_mode() -> int:
	if not OS.has_feature("web"):
		return -1
	var q = JavaScriptBridge.eval("new URLSearchParams(location.search).get('mode') || ''")
	return mode_keys().find(str(q).to_lower())


func _url_theme() -> String:
	if not OS.has_feature("web"):
		return ""
	var q := str(JavaScriptBridge.eval("new URLSearchParams(location.search).get('theme') || ''")).to_lower()
	return q if theme_index(q) >= 0 else ""


func theme_index(id: String) -> int:
	return THEMES.find_custom(func(t: Array) -> bool: return t[0] == id)


## The theme chosen: the visit's, or the one kept in the settings, "system" when that is none of them.
func theme_choice() -> String:
	var id := _visit_theme if _visit_theme != "" else str(cfg.theme)
	return id if theme_index(id) >= 0 else "system"


## Picks theme `id` in the settings, which shows it.
func pick_theme(id: String) -> void:
	_visit_theme = ""
	set_setting("theme", id)


## The theme drawn, "light" or "dark", the system's looked up when that is the choice.
func theme_drawn() -> String:
	return "light" if Style.light else "dark"


## The theme the button on the menu switches to: the other of light and dark from the one drawn. The system's is
## picked on the Appearance page or from the search.
func flip_theme() -> String:
	return "dark" if Style.light else "light"


static func os_dark() -> bool:
	if DisplayServer.is_dark_mode_supported():
		return DisplayServer.is_dark_mode()
	if OS.has_feature("web"):
		return bool(JavaScriptBridge.eval("matchMedia('(prefers-color-scheme: dark)').matches"))
	return true


## Sets Style.light from the theme chosen, the system's looked up when it is that, and has everything drawn in the
## theme draw itself again when it changed.
func _apply_theme(wipe := true) -> void:
	var choice := theme_choice()
	var light := choice == "light" or (choice == "system" and not os_dark())
	if light == Style.light:
		return
	# Once the menu is drawn, the new theme wipes in over a picture of the old.
	if wipe and not reduced_motion:
		ThemeWipe.over(self)
	Style.set_light(light)
	theme_changed.emit()


func mode_keys() -> Array:
	return MODES.map(func(m: Dictionary) -> String: return m.key)


func mode_index() -> int:
	return maxi(0, mode_keys().find(str(cfg.mode)))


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


func _release_inputs() -> void:
	game.release_all()
	stick_held = {}
	touch_held = {}
	input_held = {}


func open_pages(page := "play") -> void:
	_release_inputs()
	game.rest_bot()
	if game.in_practice():
		game.stop_replay()
	pages.open(page)
	_place_chips()


func _leave_game() -> void:
	if game.in_replay():
		exit_replay()
	elif net.get("active", false):
		open_pages("lan")
	else:
		open_pages()


func resume() -> void:
	pages.close_search()
	pages.close()
	get_viewport().gui_release_focus()
	_place_chips()
	queue_redraw()


## The settings pages of the menu, on `tab`. From a game, which waits behind them as it does behind the menu, until
## they are left.
func open_settings(tab := "handling") -> void:
	pages.settings_tab = maxi(0, Pages.SETTING_TABS.find_custom(func(t: Array) -> bool: return t[1] == tab))
	if pages.is_open():
		pages.show_page("settings")
		return
	_release_inputs()
	game.rest_bot()
	pages.settings_from_game = true
	pages.open("settings")
	_place_chips()


## The settings opened from a game were left for another page of the menu, which leads on to the menu, not the game. A
## replay or practice is over then, as it is when Esc leaves it.
func left_settings() -> void:
	if game.in_replay() or game.in_practice():
		game.stop_replay()


func open_search() -> void:
	_release_inputs()
	pages.open_search()
	queue_redraw()


func close_search() -> void:
	pages.close_search()
	queue_redraw()


## Open a page, and point out one setting on it. The settings, from a game, lead back to it.
func jump(page: String, tab := "", spot := "") -> void:
	if page == "settings":
		open_settings(tab if tab != "" else Pages.SETTING_TABS[pages.settings_tab][1])
	elif pages.is_open():
		pages.show_page(page)
	else:
		if game.in_replay():
			game.stop_replay()
		open_pages(page)
	if spot != "":
		pages.spotlight(spot)


func game_paused() -> bool:
	return pages.search_open() and not net.get("active", false) and not game.in_replay() and not runs_behind()


## Whether the game goes on while the menu, the settings or the search is open: a solo round against the clock (sprint,
## blitz, cheese) is not paused by leaving it, so its time is honest. Zen and versus wait.
func runs_behind() -> bool:
	if net.get("active", false) or game.in_replay() or game.in_practice() or not has_game_to_resume():
		return false
	return stats.get("sprint", false) or stats.get("blitz", false) or stats.get("cheese", false)


func has_game_to_resume() -> bool:
	return played and not stats.is_empty() and stats.state in ["countdown", "playing"]


func resume_summary() -> String:
	return "%s · %ds in" % [stats.mode_name, int(stats.time_ms / 1000)]


func start_mode(i: int) -> void:
	set_setting("mode", MODES[i].key)
	_new_game()
	played = true
	resume()


func set_setting(key: String, value: Variant) -> void:
	cfg[key] = value
	if key == "theme":
		_apply_theme()
	_apply_handling()
	_fx_sync()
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


func _chord(code: Key, ctrl: bool, alt := false, shift := false) -> InputEventKey:
	var e := _key(code)
	e.ctrl_pressed = ctrl
	e.alt_pressed = alt
	e.shift_pressed = shift
	return e


## A key press as a shortcut, or null for a modifier on its own. Ctrl also stands for Cmd.
func chord_of(event: InputEvent) -> InputEventKey:
	if not (event is InputEventKey and event.pressed) or event.echo:
		return null
	var code: Key = event.physical_keycode if event.physical_keycode != KEY_NONE else event.keycode
	if code in MODIFIER_KEYS:
		return null
	return _chord(code, event.ctrl_pressed or event.meta_pressed, event.alt_pressed, event.shift_pressed)


func _same_chord(a: InputEventKey, b: InputEventKey) -> bool:
	return a != null and b != null and a.physical_keycode == b.physical_keycode and a.ctrl_pressed == b.ctrl_pressed \
		and a.alt_pressed == b.alt_pressed and a.shift_pressed == b.shift_pressed


func shortcut_parts(id: String) -> Array[String]:
	var out: Array[String] = []
	var e: InputEventKey = shortcuts.get(id)
	if e:
		for m in [[e.ctrl_pressed, "⌘" if OS.get_name() == "macOS" else "Ctrl"], [e.alt_pressed, "Alt"], [e.shift_pressed, "Shift"]]:
			if m[0]:
				out.append(m[1])
		out.append(event_label(e))
	return out


func shortcut_text(id: String) -> String:
	return " ".join(shortcut_parts(id))


## The shortcut an event triggers, or "".
func shortcut_for(event: InputEvent) -> String:
	var chord := chord_of(event)
	if chord == null:
		return ""
	for id in SHORTCUTS:
		if not _same_chord(chord, shortcuts.get(id)):
			continue
		var plain := not (chord.ctrl_pressed or chord.alt_pressed)
		if plain and get_viewport().gui_get_focus_owner() is LineEdit:
			return ""
		# While playing, keys that are all game keys belong to the game.
		if not pages.is_open() and not pages.search_open() and _key_bound(chord.physical_keycode) \
				and (not chord.ctrl_pressed or _key_bound(KEY_CTRL) or _key_bound(KEY_META)) and (not chord.alt_pressed or _key_bound(KEY_ALT)):
			return ""
		return id
	return ""


func _run_shortcut(id: String) -> void:
	if id == "search":
		if pages.search_open():
			close_search()
		else:
			open_search()
		return
	close_search()
	if pages.settings_from_game and pages.current == "settings":
		resume()
	elif not pages.is_open() or pages.current != "settings":
		open_settings()


func bind_shortcut(id: String, chord: InputEventKey) -> void:
	_release_key(chord)
	shortcuts[id] = chord
	save_settings()
	_refresh_chips()


func clear_shortcut(id: String) -> void:
	shortcuts[id] = null
	save_settings()
	_refresh_chips()


## A key does one thing: whatever had it before gives it up.
func _release_key(e: InputEvent) -> void:
	for id in SHORTCUTS:
		if e is InputEventKey and _same_chord(e, shortcuts.get(id)):
			shortcuts[id] = null
	if e is InputEventKey and (e.ctrl_pressed or e.alt_pressed or e.shift_pressed):
		return
	for a in ACTION_ORDER:
		for existing in InputMap.action_get_events(a):
			if event_label(existing) == event_label(e) or (existing is InputEventKey and e is InputEventKey and existing.physical_keycode == e.physical_keycode):
				InputMap.action_erase_event(a, existing)


func default_bindings() -> void:
	shortcuts = {"search": _chord(KEY_K, true), "settings": _chord(KEY_O, true)}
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
	if _chips:
		_refresh_chips()


func _load_settings() -> void:
	var f := ConfigFile.new()
	# A file that breaks off part of the way still has what came before.
	if f.load(SETTINGS_PATH) != OK and f.get_sections().is_empty():
		return
	cfg.merge(BEFORE, true)
	for k in cfg:
		var v: Variant = f.get_value("handling", k, cfg[k])
		if _is_like(v, cfg[k]) or (k == "mode" and v is int):
			cfg[k] = v if v is int and k == "mode" else type_convert(v, typeof(cfg[k]))
		else:
			push_warning("settings: %s can't be %s, using its default" % [k, v])
	if cfg.mode is int:
		cfg.mode = LEGACY_MODES[clampi(cfg.mode, 0, LEGACY_MODES.size() - 1)]
	if cfg.sdf == LEGACY_SDF_INSTANT:
		cfg.sdf = float(SDF_INSTANT)
	for k in RANGES:
		cfg[k] = clamp(cfg[k], RANGES[k][0], RANGES[k][1])
	var params: Variant = f.get_value("cold_clear", "params", {})
	for key in params if params is Dictionary else {}:
		if _is_like(params[key], 0.0):
			bot_params[key] = params[key]
			game.set_bot_param(key, params[key])
	for action in ACTION_ORDER:
		var events = f.get_value("bindings", action, null)
		if events is Array:
			InputMap.action_erase_events(action)
			for e in events:
				if e is InputEvent:
					InputMap.action_add_event(action, e)
	for id in SHORTCUTS:
		if f.has_section_key("shortcuts", id):
			var e = f.get_value("shortcuts", id)
			shortcuts[id] = e if e is InputEventKey else null


## Whether `v` is the kind of value `usual` is.
func _is_like(v: Variant, usual: Variant) -> bool:
	if usual is int or usual is float:
		return (v is int or v is float) and is_finite(v)
	return typeof(v) == typeof(usual)


func save_settings() -> void:
	var f := ConfigFile.new()
	for k in cfg:
		f.set_value("handling", k, cfg[k])
	f.set_value("cold_clear", "params", bot_params)
	for action in ACTION_ORDER:
		f.set_value("bindings", action, InputMap.action_get_events(action))
	for id in SHORTCUTS:
		f.set_value("shortcuts", id, shortcuts[id] if shortcuts[id] else false)
	var err := f.save(SETTINGS_PATH)
	if err != OK:
		push_error("could not save settings: %s" % error_string(err))


func _apply_handling() -> void:
	game.set_handling(cfg.das, cfg.arr, cfg.sdf)
	game.set_bot_speed(cfg.bot_turn_based, cfg.bot_pps)
	game.set_bot_think(cfg.bot_think)


func _new_game() -> void:
	var m: Dictionary = MODES[mode_index()]
	game.set_randomizer(int(cfg.randomizer))
	game.reset(Time.get_ticks_usec(), m.mode, m.goal)
	callout = []
	bot_callout = []
	flashes = []
	bot_flashes = []


func event_label(e: InputEvent) -> String:
	if e is InputEventKey:
		var code: Key = e.physical_keycode if e.physical_keycode != KEY_NONE else e.keycode
		# One of two alike, as a settings code can ask for: LShift, or Shift for both.
		var side: String = {KEY_LOCATION_LEFT: "L", KEY_LOCATION_RIGHT: "R"}.get(e.location, "") if code in MODIFIER_KEYS else ""
		return side + {KEY_LEFT: "←", KEY_RIGHT: "→", KEY_UP: "↑", KEY_DOWN: "↓"}.get(code, OS.get_keycode_string(code))
	if e is InputEventJoypadButton:
		return {
			JOY_BUTTON_A: "A", JOY_BUTTON_B: "B", JOY_BUTTON_X: "X", JOY_BUTTON_Y: "Y",
			JOY_BUTTON_LEFT_SHOULDER: "LB", JOY_BUTTON_RIGHT_SHOULDER: "RB", JOY_BUTTON_BACK: "Back",
			JOY_BUTTON_START: "Start", JOY_BUTTON_DPAD_UP: "D↑", JOY_BUTTON_DPAD_DOWN: "D↓",
			JOY_BUTTON_DPAD_LEFT: "D←", JOY_BUTTON_DPAD_RIGHT: "D→",
			JOY_BUTTON_LEFT_STICK: "LS", JOY_BUTTON_RIGHT_STICK: "RS",
		}.get(e.button_index, "B%d" % e.button_index)
	if e is InputEventJoypadMotion:
		var neg: bool = e.axis_value < 0
		match e.axis:
			JOY_AXIS_LEFT_X: return "L←" if neg else "L→"
			JOY_AXIS_LEFT_Y: return "L↑" if neg else "L↓"
			JOY_AXIS_RIGHT_X: return "R←" if neg else "R→"
			JOY_AXIS_RIGHT_Y: return "R↑" if neg else "R↓"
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
	_release_key(e)
	InputMap.action_add_event(action, e)
	var events := InputMap.action_get_events(action)
	var kinds := events.filter(func(x: InputEvent) -> bool: return is_pad(x) == is_pad(e))
	if kinds.size() > 4:
		InputMap.action_erase_event(action, kinds[0])
	save_settings()
	_refresh_chips()


func draw_block(ci: CanvasItem, r: Rect2, k: int, alpha := 1.0) -> void:
	Blocks.draw(ci, r, k, skin_style, skin_colors, false, false, skin_tex, skin_src, alpha)


## The last result of each mode, "" where there is none.
func mode_records() -> Dictionary:
	var out := {}
	for m in MODES:
		out[m.key] = ""
	var latest := {}
	for f in _replay_files():
		var slug := f.get_basename().get_slice("-", 1)
		if out.has(slug) and not latest.has(slug):
			latest[slug] = f
	for slug in latest:
		var fa := FileAccess.open(REPLAY_DIR + "/" + latest[slug], FileAccess.READ)
		if fa == null:
			continue
		while not fa.eof_reached():
			var line := fa.get_line()
			if line.begins_with("meta result "):
				out[slug] = line.trim_prefix("meta result ").get_slice(" · ", 0)
				break
	return out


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
	_fx_sync()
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
	pages.rebuild()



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
	if phase == "playing" and pages.is_open():
		played = true
		callout = []
		bot_callout = []
		resume()
	elif pages.is_open():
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
	var slug: String = MODES[mode_index()].key
	var f := FileAccess.open("%s/%d-%s.rrp" % [REPLAY_DIR, now, slug], FileAccess.WRITE)
	if f == null:
		push_error("could not save replay: %s" % error_string(FileAccess.get_open_error()))
		return
	last_replay = game.replay_text(now)
	f.store_string(last_replay)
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
		exit_replay()
		get_viewport().set_input_as_handled()
		return
	if event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_Z:
		practice()
		get_viewport().set_input_as_handled()
		return
	for pair in [["move_left", "back"], ["ui_left", "back"], ["move_right", "forward"], ["ui_right", "forward"],
			["hard_drop", "pause"], ["ui_accept", "pause"], ["rotate_cw", "faster"], ["ui_up", "faster"],
			["rotate_ccw", "slower"], ["ui_down", "slower"], ["restart", "restart"]]:
		if event.is_action_pressed(pair[0]):
			replay_control(pair[1])
			get_viewport().set_input_as_handled()
			return


func _input(event: InputEvent) -> void:
	if event is InputEventScreenTouch or event is InputEventScreenDrag:
		if not pages.search_open():
			_touch_input(event)
		return
	var id := shortcut_for(event) if pages.capture_action == "" else ""
	if id != "":
		if not event.echo:
			_run_shortcut(id)
		get_viewport().set_input_as_handled()


func _shoulder(event: InputEvent) -> int:
	if event is InputEventJoypadButton and event.pressed:
		if event.button_index == JOY_BUTTON_LEFT_SHOULDER:
			return -1
		if event.button_index == JOY_BUTTON_RIGHT_SHOULDER:
			return 1
	return 0


func _unhandled_input(event: InputEvent) -> void:
	if pages.search_open():
		return
	if pages.is_open():
		if event.is_action_pressed("menu") or event.is_action_pressed("ui_cancel"):
			pages.back()
			get_viewport().set_input_as_handled()
		elif _shoulder(event) != 0:
			pages.cycle_tab(_shoulder(event))
			get_viewport().set_input_as_handled()
		elif event is InputEventKey and event.pressed and not event.echo and pages.handle_console_key(event):
			get_viewport().set_input_as_handled()
		return
	if game.in_replay():
		_replay_input(event)
		return
	if game.in_practice() and (event.is_action_pressed("menu") or event.is_action_pressed("ui_cancel")):
		back_to_replay()
		get_viewport().set_input_as_handled()
		return
	if event.is_action_pressed("menu"):
		_leave_game()
		get_viewport().set_input_as_handled()
		return
	if event is InputEventKey and event.echo:
		return
	if event is InputEventKey and event.pressed and event.physical_keycode == KEY_W and can_watch_last() and not _key_bound(KEY_W):
		watch_last()
		get_viewport().set_input_as_handled()
		return
	if _paint_input(event):
		get_viewport().set_input_as_handled()
		return
	if event is InputEventJoypadMotion:
		_stick_input(event)
		return
	for action in ACTION_ORDER:
		var pressed := event.is_action_pressed(action)
		if pressed or event.is_action_released(action):
			_push(action, pressed, _source_id(_source_key(event, action)))


func can_paint() -> bool:
	return stats.get("paint", false)


func _paint_input(event: InputEvent) -> bool:
	if not can_paint():
		_painting = -1
		return false
	if event is InputEventKey and event.pressed and event.physical_keycode >= KEY_0 and event.physical_keycode <= KEY_8 \
			and not _key_bound(event.physical_keycode as Key):
		brush = event.physical_keycode - KEY_0
		queue_redraw()
		return true
	if event is InputEventMouseButton and event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT]:
		if not event.pressed:
			var was := _painting >= 0
			_painting = -1
			return was
		for b in _brush_rects:
			if (b[1] as Rect2).has_point(event.position):
				brush = b[0]
				queue_redraw()
				return true
		_painting = 0 if event.button_index == MOUSE_BUTTON_RIGHT else brush
		if _paint_at(event.position):
			return true
		_painting = -1
		return false
	if event is InputEventMouseMotion and _painting >= 0:
		_paint_at(event.position)
		return true
	return false


func _paint_at(p: Vector2) -> bool:
	if _field.is_empty():
		return false
	var cell: float = _field.cell
	var x := floori((p.x - _field.x) / cell)
	var y := floori((p.y - _field.y) / cell) + RiceltrisGame.BOARD_HEIGHT - int(_field.h)
	if x < 0 or x >= RiceltrisGame.BOARD_WIDTH or y < 0 or y >= RiceltrisGame.BOARD_HEIGHT:
		return false
	if game.paint(x, y, _painting):
		input_changed = true
	return true


func _place_brush() -> void:
	_brush_rects = []
	if not stats.get("paint", false):
		return
	var pad := 6.0
	var head := 18.0
	var h := pad * 2 + head + BRUSHES.size() * (BRUSH_CELL + 4) - 4
	var top := floorf((get_viewport_rect().size.y - h) / 2.0)
	for i in BRUSHES.size():
		_brush_rects.append([BRUSHES[i], Rect2(12 + pad, top + pad + head + i * (BRUSH_CELL + 4), BRUSH_CELL, BRUSH_CELL)])
	_brush_layer.put(draw_brushes, [Rect2(12, top, BRUSH_CELL + pad * 2, h), _brush_rects, brush, _skin()])


func draw_brushes(ci: CanvasItem, panel: Rect2, rects: Array, picked: int, _of: Array) -> void:
	# On paper in the light theme, rounded, the brush picked on black.
	if Style.light:
		Style.paper_rect(ci, panel, 16.0)
	else:
		ci.draw_rect(panel, Color("121316"))
		ci.draw_rect(panel.grow(-0.5), Color("2c2f35"), false, 1.0)
	Style.text(ci, Vector2(panel.position.x, panel.position.y + 17), "PAINT", 11, Style.dim(), Style.DISPLAY, 700, 0.14,
		HORIZONTAL_ALIGNMENT_CENTER, panel.size.x)
	for b: Array in rects:
		var k: int = b[0]
		var r: Rect2 = b[1]
		if k == picked and Style.light:
			Style.rounded(ci, r, Color.BLACK, 8.0)
		elif k == picked:
			ci.draw_rect(r, Color("24262b"))
			ci.draw_rect(r.grow(-0.5), Style.YELLOW, false, 1.0)
		var inner := r.grow(-r.size.x * 0.12)
		if k > 0:
			Blocks.draw(ci, inner, k, skin_style, skin_colors, false, false, skin_tex, skin_src)
		else:
			var e := inner.grow(-2)
			ci.draw_rect(e, Color("8b8e96"), false, 2.0)
			ci.draw_line(e.position + Vector2(3, 3), e.end - Vector2(3, 3), Color("8b8e96"), 2.0)
			ci.draw_line(Vector2(e.end.x - 3, e.position.y + 3), Vector2(e.position.x + 3, e.end.y - 3), Color("8b8e96"), 2.0)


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
	touch_buttons.append(["hard_drop", Rect2(lx + b + g, bottom - 2 * b - g, b, b)])
	touch_buttons.append(["move_left", Rect2(lx, bottom - b, b, b)])
	touch_buttons.append(["soft_drop", Rect2(lx + b + g, bottom - b, b, b)])
	touch_buttons.append(["move_right", Rect2(lx + 2 * (b + g), bottom - b, b, b)])
	var rx := vp.x - g * 2 - 2 * b - g
	touch_buttons.append(["hold", Rect2(rx, bottom - 2 * b - g, b, b)])
	touch_buttons.append(["rotate_180", Rect2(rx + b + g, bottom - 2 * b - g, b, b)])
	touch_buttons.append(["rotate_ccw", Rect2(rx, bottom - b, b, b)])
	touch_buttons.append(["rotate_cw", Rect2(rx + b + g, bottom - b, b, b)])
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
		_refresh_chips()
		queue_redraw()
	if pages.is_open():
		return
	var pos: Vector2 = event.position
	if Rect2(_chips.position, _chips.size).grow(6).has_point(pos) or (_replay_bar.visible and _replay_bar.get_rect().has_point(pos)):
		return
	var idx: int = event.index
	var action := _touch_button_at(pos)
	if action == "hold" and not stats.get("can_hold", true):
		action = ""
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


## The controllers steer in the menus, all in one place.
func _steer_menus() -> void:
	var now := Time.get_ticks_msec() / 1000.0
	for device in Input.get_connected_joypads():
		if not _steers.has(device):
			_steers[device] = Steer.new(device)
		var steer: Steer = _steers[device]
		var way := steer.poll(now, pages.steering())
		if way != Vector2.ZERO:
			pages.steer(way, steer.again)


func _process(delta: float) -> void:
	_steer_menus()
	_theme_checked += delta
	if _theme_checked >= THEME_CHECK:
		_theme_checked = 0.0
		if theme_choice() == "system":
			_apply_theme()
	_net_web_receive()
	if net_role == "host" and RiceltrisGame.net_native() and game.net_poll_host():
		pages.refresh("lan")
	var live: bool = net.get("active", false)
	if live or (not pages.is_open() and not game_paused()) or (pages.is_open() and runs_behind()):
		game.tick(delta)
	_net_web_send()
	_net_follow()
	_poll_web_import()
	var now := Time.get_ticks_msec() / 1000.0
	_fx_now = Time.get_ticks_usec() / 1000.0
	game.fx_react(_fx_now)
	for layer in _fx:
		layer.step(game, _fx_now)
	var heard := {}
	for ev in game.pop_events():
		if ev.has("cue") and not heard.has(ev.cue + str(ev.variant)):
			heard[ev.cue + str(ev.variant)] = true
			play_cue(ev.cue, ev.variant)
		match ev.type:
			"clear":
				callout = _callout_for(ev)
				callout_at = now
				callout_row = ev.get("row", RiceltrisGame.BOARD_HEIGHT)
				callout_col = ev.get("col", RiceltrisGame.BOARD_WIDTH / 2.0)
				_shoot(0, ev)
			"finesse_fault":
				finesse_at = now
			"lines_cleared":
				flashes.append([ev.rows, now])
			"started":
				callout = []
				go_at = now
			"finished", "top_out":
				if not game.in_replay() and not game.in_practice():
					_save_replay()
	if worker:
		for msg in game.bot_take_messages():
			worker.postMessage(msg)
	for ev in game.pop_bot_events():
		match ev.type:
			"clear":
				bot_callout = _callout_for(ev)
				bot_callout_at = now
				bot_callout_row = ev.get("row", RiceltrisGame.BOARD_HEIGHT)
				bot_callout_col = ev.get("col", RiceltrisGame.BOARD_WIDTH / 2.0)
				_shoot(1, ev)
			"lines_cleared":
				bot_flashes.append([ev.rows, now])
	# Behind the menu a game is only followed while it goes on there.
	if pages.is_open() and not runs_behind():
		_intro.visible = false
		return
	var new_board := game.get_board_bytes()
	var new_bot := game.get_bot_board_bytes() if stats.get("versus", false) else PackedByteArray()
	var changed := new_board != board or new_bot != bot_board or input_changed
	board = new_board
	bot_board = new_bot
	if callout_at == now:
		callout_under = _stack_top(board)
		callout_row = minf(callout_row, callout_under)
	if bot_callout_at == now and not bot_board.is_empty():
		bot_callout_under = _stack_top(bot_board)
		bot_callout_row = minf(bot_callout_row, bot_callout_under)
	input_changed = false
	stats = game.get_stats()
	if stats.versus:
		bot_stats = game.get_bot_stats()
	_follow_intro()
	_sync_finish()
	if stats.danger and not _danger and not game.in_replay():
		play_cue("danger", 0)
	_danger = stats.danger
	var animating: bool = not flashes.is_empty() or not bot_flashes.is_empty() or now - callout_at < CALLOUT_TIME \
		or game.fx_shaking(0, _fx_now) or game.fx_shaking(1, _fx_now) or bot_stats.get("danger", false) \
		or now - bot_callout_at < CALLOUT_TIME or now - go_at < 0.6 or now - finesse_at < CALLOUT_TIME \
		or stats.state == "countdown" or not touch_held.is_empty() or game.in_replay() \
		or stats.danger or board.has(RiceltrisGame.CELL_BOMB) or bot_board.has(RiceltrisGame.CELL_BOMB) \
		or _fx_now < meter_hold.until + LAND_MS or _fx_now < bot_meter_hold.until + LAND_MS
	_moved = _moved or animating
	var due := changed or animating
	if not due and now - drawn_at >= IDLE_REDRAW:
		drawn_at = now
		due = _moved or _looks() != _shown
	if due:
		history = game.get_history()
		bot_history = game.get_bot_history() if stats.versus else PackedFloat32Array()
		drawn_at = now
		queue_redraw()


## Everything on screen that can change without an event, to tell whether a still game needs drawing again.
## Starts the versus announcement when a countdown against someone begins (and again when it starts over, on a retry),
## and keeps it on the countdown's clock; not in a replay or practice, nor behind the menu.
func _follow_intro() -> void:
	var counting: bool = stats.state == "countdown" and stats.versus and not game.in_replay() and not game.in_practice()
	if not counting or not cfg.get("versus_intro", true):
		_intro_left = -1.0
		_intro.stop()
		return
	var left: float = stats.get("countdown_left_ms", 0.0)
	var total: float = stats.get("countdown_total_ms", 2100.0)
	if _intro_left < 0.0 or left > _intro_left + 1.0:
		var steps := maxi(1, int(stats.countdown))
		_intro.start(versus_intro_info(), total, total / steps, bool(cfg.effects) and not reduced_motion)
	_intro_left = left
	# Clear of the touch buttons along the bottom.
	var below := 0.0
	for tb: Array in touch_buttons:
		below = maxf(below, get_viewport_rect().size.y - (tb[1] as Rect2).position.y + 8.0)
	_intro.clear_below = below
	_intro.follow(left, int(stats.countdown))
	if pages.is_open():
		_intro.visible = false


## What the versus announcement says: your name, who you play, and for the bot how it is tuned.
func versus_intro_info() -> Dictionary:
	var info := {"you": str(cfg.name).strip_edges()}
	if net.get("active", false) or bot_stats.get("online", false):
		var names: Array = [str(net.get("peer_name", bot_stats.get("name", "")))]
		names = names.filter(func(n: String) -> bool: return n.strip_edges() != "")
		if names.size() <= 1:
			info.label = "OPPONENT"
			info.name = names[0] if names.size() == 1 else "OPPONENT"
		else:
			info.label = "%d PLAYERS" % names.size()
			var shown := names.slice(0, 4)
			info.name = " · ".join(shown) + ("  +%d" % (names.size() - 4) if names.size() > 4 else "")
		return info
	info.label = "BOT"
	info.name = "COLD CLEAR"
	var pace := "TURN-BASED" if cfg.bot_turn_based else "REAL-TIME · %s PPS" % _short_num(float(cfg.bot_pps))
	var p: Dictionary = game.get_bot_params()
	var base: Dictionary = RiceltrisGame.default_bot_params()
	var nodes: float = p.get("node_limit", 0.0)
	var search := ("1M" if RiceltrisGame.bot_external() else "3M") if nodes <= 0.0 \
		else ("%sM" % _short_num(nodes / 1e6) if nodes >= 1e6 else ("%dk" % int(nodes / 1000) if nodes >= 1000 else str(int(nodes))))
	var changed := 0
	for key in p:
		if key != "node_limit" and absf(float(p[key]) - float(base.get(key, p[key]))) > 1e-4:
			changed += 1
	info.lines = [pace, "THINK %d MS" % int(cfg.bot_think), "SEARCH " + search,
		"WEIGHTS DEFAULT" if changed == 0 else "WEIGHTS CUSTOM · %d CHANGED" % changed]
	return info


## `v` with one decimal, or none when it is whole: 1.5, 2.
func _short_num(v: float) -> String:
	return str(int(v)) if is_equal_approx(v, roundf(v)) else "%.1f" % v


func _looks() -> Array:
	return [stats, bot_stats, net, get_viewport_rect().size, cfg.input_hud, touch_on, game_paused(), can_watch_last(),
		_lit_keys(null)]


func _callout_for(ev: Dictionary) -> Array:
	var out := []
	if ev.b2b_bonus:
		out.append(["B2B ×%d" % ev.b2b, Style.YELLOW])
	var color := Style.well_text()
	if ev.spin != "none":
		color = skin_colors[ev.piece]
	elif ev.lines >= 4:
		color = skin_colors[1]
	if ev.title != "":
		out.push_front([str(ev.title).to_upper(), color])
	if ev.combo >= 1:
		out.append(["%d COMBO" % ev.combo, Style.orange()])
	if ev.all_clear:
		out.append(["ALL CLEAR", Style.PURPLE])
	if ev.get("bombs", 0) > 0:
		out.append(["BOMB ×%d" % ev.bombs if ev.bombs > 1 else "BOMB", Style.BAD])
	if ev.attack > 0:
		out.append(["+%d" % ev.attack, Style.BAD])
	return out


func _fmt_time(ms: float) -> String:
	var t := maxi(0, int(ms))
	return "%d:%02d.%03d" % [t / 60000, (t / 1000) % 60, t % 1000]


func _gx(col: float) -> float:
	return _ox + col * _u


func _gy(row: float) -> float:
	return _oy + row * _c


func _t(ci: CanvasItem, col: float, row: float, s: String, color: Color, display := false, bold := true, scale := 1.0,
		align := HORIZONTAL_ALIGNMENT_LEFT) -> void:
	var size := int(_u / 0.6 * scale * (1.12 if display else 1.0))
	if size < 4:
		return
	var family := Style.DISPLAY if display else Style.MONO
	var weight := (700 if bold else 600) if display else (700 if bold else 500)
	var tracking := 0.08 if display else 0.0
	var x := _gx(col)
	var y := _gy(row) + _c / 2.0 + Style.baseline(size, family, weight)
	var width := -1.0
	if align == HORIZONTAL_ALIGNMENT_CENTER:
		width = 60 * _u
		x -= width / 2.0
	elif align == HORIZONTAL_ALIGNMENT_RIGHT:
		width = 60 * _u
		x -= width
	Style.text(ci, Vector2(x, y), s, size, color, family, weight, tracking, align, width)


## Where the parts of the table are, for painters to be called again when it moves.
func _spot() -> Array:
	return [_u, _ox, _oy]


func _skin() -> Array:
	return [skin_tex, skin_src, skin_style, skin_colors]


## A box for hold or next, from `left` or to `right` when given, the side it has on the board. The light theme draws it
## as a well, kept clear of the board's own well and reaching a little higher for its tab to clear the first piece,
## its name in a tab cut out of the well's corner.
func _box(ci: CanvasItem, col: float, row: float, w: float, h: float, title: String, left := -1.0, right := -1.0) -> Rect2:
	var r := Rect2(_gx(col + 0.5), _gy(row + 0.5), (w - 1) * _u, (h - 1) * _c)
	if left >= 0.0:
		r = Rect2(left, r.position.y, r.end.x - left, r.size.y)
	if right >= 0.0:
		r.size.x = right - r.position.x
	if Style.light:
		# The panel's edge, the box and the board's well all stand BEZEL_PAD apart.
		var clear := 2.0 - _well_pad() - BEZEL_PAD * _u
		r = r.grow_individual(clear if left >= 0.0 else -0.2 * _u, 0.0, clear if right >= 0.0 else -0.2 * _u, 0.0)
		var up := _c * BOX_LIFT
		var well := r.grow_individual(0.0, up, 0.0, 0.0)
		Style.well(ci, well, _u * WELL_R, Style.tab_size(title, _u))
		Style.notch(ci, well.position, title, _u)
		return r
	ci.draw_rect(r, Style.PANEL)
	Style.frame(ci, r, maxf(5.0, _u * 1.1))
	var size := int(_u / 0.6 * 0.95 * 1.12)
	Style.tag(ci, r.position.x - 1, r.position.y, title, size, Style.TEXT, Style.INK, false, Color(0, 0, 0, 0), _c * 0.78)
	return r


func _piece_at(ci: CanvasItem, kind: int, origin: Vector2, size: float, dim := false) -> void:
	Blocks.piece(ci, kind, origin, size, skin_style, skin_colors, dim, skin_tex, skin_src)


func _hold_box(ci: CanvasItem, col: float, row: float, w: float, kind: int, used: bool, right: float, _of: Array) -> void:
	var r := _box(ci, col, row, w, 4, "HOLD", -1.0, right)
	if kind > 0:
		var size := _c * PIECE
		_piece_at(ci, kind, r.position + (r.size - Vector2(4 * size, 2 * size)) / 2.0, size, used)


func _next_box(ci: CanvasItem, col: float, row: float, w: float, next: PackedByteArray, left: float, _of: Array) -> void:
	var r := _box(ci, col, row, w, next.size() * 2 + 2, "NEXT", left, -1.0)
	var size := _c * PIECE
	var x := r.position.x + (r.size.x - 4 * size) / 2.0
	for i in next.size():
		_piece_at(ci, next[i], Vector2(x, _gy(row + 1 + i * 2) + (2 * _c - 2 * size) / 2.0), size)


func _field_at(col: float, row: float) -> Dictionary:
	var h := RiceltrisGame.BOARD_HEIGHT
	var above := RiceltrisGame.SHOWN_ABOVE
	return {"col": col, "row": row + above, "w": RiceltrisGame.BOARD_WIDTH * 2 + 2, "h": h - above, "x": _gx(col + 1),
		"y": _gy(row) + above * _c, "cell": _c}


## Has the board at `field` painted. While part of it moves (a flash, a bomb, the danger frame, a landing attack)
## the time is one of the things it shows, so it is painted on every frame.
func _put_board(layer: DrawLayer, field: Dictionary, bytes: PackedByteArray, fl: Array, s: Dictionary, label: String, opponent: bool) -> void:
	var playing: bool = s.get("state", "") == "playing"
	var danger: bool = playing and s.get("danger", false)
	var left: int = s.goal - s.progress if playing and s.get("sprint", false) else 0
	var hold: Dictionary = bot_meter_hold if opponent else meter_hold
	var moving: bool = not fl.is_empty() or danger or bytes.has(RiceltrisGame.CELL_BOMB) or _fx_now < hold.until + LAND_MS
	layer.put(_draw_board, [field, bytes, fl, int(s.pending), left, danger, label, opponent,
		Time.get_ticks_usec() / 1000.0 if moving else 0.0, _spot(), _skin()])


func _draw_board(ci: CanvasItem, f: Dictionary, bytes: PackedByteArray, fl: Array, pending: int, left: int, danger: bool, label: String,
		opponent: bool, now_ms: float, _at: Array, _of: Array) -> void:
	var w := RiceltrisGame.BOARD_WIDTH
	var above := RiceltrisGame.SHOWN_ABOVE
	var cell := _c
	var x0: float = f.x
	var fy: float = f.y
	var y0 := fy - above * cell
	var fh: float = f.h * cell
	var pad := _well_pad()
	if Style.light:
		# On a player's panel the well's top lines up with those of hold and next, and holds the rows a piece enters by.
		var top: float = _gy(1.5 - BOX_LIFT) if f.get("panelled", false) else fy - pad
		Style.well(ci, Rect2(x0 - pad, top, w * cell + 2.0 * pad, fy + fh + pad - top), _u * WELL_R)
	ci.draw_rect(Rect2(x0, fy, w * cell, fh), Style.field())
	var dot := maxf(1.0, roundf(_u * 0.18))
	for i in range(above * w, bytes.size()):
		if bytes[i] == 0:
			ci.draw_rect(Rect2(x0 + (i % w) * cell + cell / 2 - dot / 2, y0 + (i / w) * cell + cell / 2 - dot / 2, dot, dot), Style.dots())
	for i in bytes.size():
		var c := bytes[i]
		if c == RiceltrisGame.CELL_BOMB:
			_bomb(ci, Rect2(x0 + (i % w) * cell, y0 + (i / w) * cell, cell, cell), now_ms)
		elif c != 0:
			Blocks.draw(ci, Rect2(x0 + (i % w) * cell, y0 + (i / w) * cell, cell, cell), c & 0x0f, skin_style, skin_colors,
				c & GHOST != 0, false, skin_tex, skin_src)
	for flash: Array in fl:
		var t: float = now_ms / 1000.0 - flash[1]
		if t < FLASH_TIME:
			var k: float = 1.0 - t / FLASH_TIME
			for r: int in flash[0]:
				ci.draw_rect(Rect2(x0, y0 + r * cell, w * cell, cell), Color(1, 1, 1, k * k))
	# The light theme's well is its walls.
	if not Style.light:
		ci.draw_rect(Rect2(x0 - 2, fy, 2, fh + 2), Color("4a4d55"))
		ci.draw_rect(Rect2(x0 + w * cell, fy, 2, fh + 2), Color("4a4d55"))
		ci.draw_rect(Rect2(x0 - 2, fy + fh, w * cell + 4, 3), Style.YELLOW if opponent else Style.TEXT)
		ci.draw_rect(Rect2(x0 - 2, fy - 1, _u, 1), Style.TICK)
		ci.draw_rect(Rect2(x0 + w * cell + 2 - _u, fy - 1, _u, 1), Style.TICK)
	var size := int(_u / 0.6 * 0.95 * 1.12)
	Style.tag(ci, x0 + w * cell / 2.0, fy + fh + pad + _c * (0.5 if Style.light else 0.62), label.to_upper(), size,
		Style.YELLOW if opponent else Style.fg(), Style.INK if opponent else Style.on_fg(), true, Color(0, 0, 0, 0), _c * 0.78)
	_meter(ci, x0, pending, fy, fh, bot_meter_hold if opponent else meter_hold)
	_board_marks(ci, f, left, danger, now_ms)


## How far the light theme's well reaches past a board on every side.
func _well_pad() -> float:
	return _c * 0.25 if Style.light else 0.0


func _board_marks(ci: CanvasItem, f: Dictionary, left: int, danger: bool, now_ms: float) -> void:
	var w: float = f.cell * RiceltrisGame.BOARD_WIDTH
	var h: float = f.cell * f.h
	if left > 0 and left <= f.h:
		var y := roundf(f.y + (f.h - left) * f.cell)
		var x := 0.0
		while x < w:
			ci.draw_rect(Rect2(f.x + x, y - 1, f.cell / 4.0, 2), Style.YELLOW)
			x += f.cell / 2.0
		Style.tag(ci, f.x + w + _well_pad() + _u * 0.6, y, str(left), int(_u / 0.6 * 0.95 * 1.12), Style.YELLOW, Style.INK, false,
			Color(0, 0, 0, 0), _c * 0.78)
	if danger:
		var k := 0.5 + 0.5 * sin(now_ms / 110.0)
		ci.draw_rect(Rect2(f.x, f.y, w, h), Color(Style.BAD, 0.06 + 0.08 * k))
		var lw := maxf(2.0, _u * 0.35)
		ci.draw_rect(Rect2(f.x - lw / 2.0, f.y - lw / 2.0, w + lw, h + lw), Color(Style.BAD, 0.55 + 0.45 * k), false, lw)
		Style.tag(ci, f.x + w / 2.0, f.y + f.cell * 1.2, "DANGER", int(_u / 0.6 * 0.95 * 1.12), Style.BAD, Style.INK, true,
			Color(0, 0, 0, 0), _c * 0.78)


func _bomb(ci: CanvasItem, r: Rect2, now_ms: float) -> void:
	var pulse := 0.5 + 0.5 * sin(now_ms / 160.0)
	ci.draw_rect(r, Color("1a1b1f"))
	var lw := maxf(1.0, r.size.x * 0.08)
	ci.draw_rect(r.grow(-lw / 2.0), Color("f5c518"), false, lw)
	var c := r.get_center()
	var k := r.size.x * (0.24 + 0.06 * pulse)
	ci.draw_colored_polygon(PackedVector2Array([c + Vector2(0, -k), c + Vector2(k, 0), c + Vector2(0, k), c + Vector2(-k, 0)]),
		Color8(230 + int(25 * pulse), 60 + int(40 * pulse), 40))


func _meter(ci: CanvasItem, x0: float, pending: int, fy: float, fh: float, hold: Dictionary) -> void:
	var now := Time.get_ticks_usec() / 1000.0
	var shown := mini(pending, hold.value) if now < hold.until else pending
	var hgt := minf(shown * _c, fh)
	var mw := _meter_width()
	if shown > 0:
		ci.draw_rect(Rect2(x0, fy + fh - hgt, mw, hgt), Style.BAD)
	var since: float = now - hold.until
	if since >= 0.0 and since < LAND_MS and hgt > 0.0:
		var k := 1.0 - since / LAND_MS
		var grow := roundf(_u * 0.4 * k)
		ci.draw_rect(Rect2(x0 - grow / 2.0, fy + fh - hgt, mw + grow, hgt), Color(1, 1, 1, 0.85 * k))


func _meter_width() -> float:
	return maxf(3.0, roundf(_u * 0.4))


## Flies a clear's attack from player `who`'s cleared rows to the other player's garbage meter (1v1 only). The
## shot lives in the sender's effects pool, so the target is given in the sender's board cells; the receiver's
## meter holds what it showed until the shot lands.
func _shoot(who: int, ev: Dictionary) -> void:
	var from: Dictionary = _bot_field if who == 1 else _field
	var to: Dictionary = _field if who == 1 else _bot_field
	if int(ev.get("attack", 0)) <= 0 or from.is_empty() or to.is_empty() or not stats.get("versus", false):
		return
	var hold: Dictionary = meter_hold if who == 1 else bot_meter_hold
	var pending := int((stats if who == 1 else bot_stats).get("pending", 0))
	var shown := mini(pending, hold.value) if _fx_now < hold.until else pending
	var cell: float = from.cell
	var origin := Vector2(from.x, from.y - RiceltrisGame.SHOWN_ABOVE * cell)
	var target := Vector2(to.x + _meter_width() / 2.0, to.y + maxf(0.0, to.h - shown - ev.attack / 2.0) * to.cell)
	var piece := int(ev.get("piece", 0))
	var rgba: int = skin_colors[piece].to_rgba32() if piece > 0 and piece < skin_colors.size() else 0xf0503cff
	var start := Vector2(RiceltrisGame.BOARD_WIDTH / 2.0, float(ev.get("row", 12)) + 0.5)
	hold.value = shown
	hold.until = game.fx_launch(who, start, (target - origin) / cell, int(ev.attack), rgba, _fx_now)


## The highest exported row holding a locked block, ignoring the falling piece and its ghost.
func _stack_top(bytes: PackedByteArray) -> float:
	var w := RiceltrisGame.BOARD_WIDTH
	for i in range(RiceltrisGame.SHOWN_ABOVE * w, bytes.size()):
		if bytes[i] != 0 and bytes[i] & 0xc0 == 0:
			return float(i / w)
	return float(RiceltrisGame.BOARD_HEIGHT)


## Draws a clear's callout above its effects with its bottom 1.7 cells above `row` (exported board rows), so it
## never covers the stack, on the side of the board away from `col` (the piece's mean column). Near the top of the
## board it sits closer to `row`; with no room there either it goes just under `under`, the top of the stack the clear
## left, over blocks that are buried rather than the ones being built on.
## It pops in from the left, holds, then drifts up a row and fades.
func _callout(f: Dictionary, entries: Array, at: float, row: float, under: float, col: float, shake: Vector2) -> void:
	var age := Time.get_ticks_msec() / 1000.0 - at
	if age >= CALLOUT_TIME or entries.is_empty():
		return
	var cell: float = f.cell
	var width := cell * RiceltrisGame.BOARD_WIDTH
	var fit := width * 0.88
	var sizes: Array[int] = []
	var height := 0.0
	var wide := 0.0
	for i in entries.size():
		var size := int(_u / 0.6 * (1.75 if i == 0 else 1.05) * 1.12)
		var tw := Style.text_width(entries[i][0], size, Style.DISPLAY, 700, 0.06)
		if tw > fit:
			size = int(size * fit / tw)
			tw = Style.text_width(entries[i][0], size, Style.DISPLAY, 700, 0.06)
		wide = maxf(wide, minf(fit, tw))
		sizes.append(size)
		height += size * (1.05 if i == 0 else 1.15)
	# Sit on the side of the board away from the piece, anchored half a cell in from that wall. Tilted up to the
	# right, right-aligned text hangs lower at its left end, so that block is lifted by the rise.
	var left := col + 0.5 >= RiceltrisGame.BOARD_WIDTH / 2.0
	var rise := absf(sin(deg_to_rad(8.0))) * wide * 1.12
	var lowest := 0.0 if left else rise
	var top: float = f.y - RiceltrisGame.SHOWN_ABOVE * cell
	var extent := height * 1.12 + rise
	var bottom := maxf(f.y + extent, top + (row - 1.7) * cell)
	if bottom > top + (row - 0.3) * cell:
		bottom = minf(f.y + (f.h - 0.5) * cell, top + (under + CALLOUT_UNDER) * cell + extent)
	var cy := bottom - lowest - height / 2.0
	var ax: float = f.x + cell * 0.5 if left else f.x + width - cell * 0.5
	var pop := 0.18
	var out := 0.5
	var scale := 1.0
	var slide := 0.0
	var alpha := 1.0
	var lift := 0.0
	if age < pop:
		var k := age / pop
		scale = lerpf(0.6, 1.12, k / 0.55) if k < 0.55 else lerpf(1.12, 1.0, (k - 0.55) / 0.45)
		slide = (-1.0 if left else 1.0) * cell * 1.5 * pow(1.0 - minf(1.0, age / 0.12), 2.0)
		alpha = minf(1.0, age / 0.08)
	elif age > CALLOUT_TIME - out:
		var k := (age - (CALLOUT_TIME - out)) / out
		lift = -cell * k * (2.0 - k)
		alpha = 1.0 - k
	var anchor := Vector2(ax + slide, cy + lift) + shake
	RenderingServer.canvas_item_add_set_transform(_over, Transform2D(deg_to_rad(-8.0), Vector2(scale, scale), 0.0, anchor))
	var align := HORIZONTAL_ALIGNMENT_LEFT if left else HORIZONTAL_ALIGNMENT_RIGHT
	var y := -height / 2.0
	for i in entries.size():
		var size: int = sizes[i]
		var line := size * (1.05 if i == 0 else 1.15)
		var font := Style.font(Style.DISPLAY, 700, Style.em(size, 0.06))
		var base := y + line / 2.0 + Style.baseline(size, Style.DISPLAY, 700)
		var pos := Vector2(0.0 if left else -fit, base)
		var outline := maxi(2, int(size * 0.16))
		font.draw_string_outline(_over, pos, entries[i][0], align, fit, size, outline, Color(Style.INK, 0.85 * alpha))
		font.draw_string(_over, pos, entries[i][0], align, fit, size, Color(entries[i][1], alpha))
		y += line
	RenderingServer.canvas_item_add_set_transform(_over, Transform2D.IDENTITY)


## Which keys of the input display are lit, row by row.
func _lit_keys(replayed: Variant) -> Array:
	var now := Time.get_ticks_msec() / 1000.0
	var lit := []
	for row: Array in OVERLAY_LAYOUT:
		for action: String in row:
			lit.append((replayed as PackedStringArray).has(action) if replayed is PackedStringArray \
				else input_held.get(action, false) or now - input_at.get(action, -10.0) < OVERLAY_FLASH)
	return lit


func _draw_keys(ci: CanvasItem, col: float, row: float, lit_keys: Array, _at: Array) -> void:
	var n := 0
	# In the light theme the keys are rounded, and as wide all together as the hold box over them.
	var first := _gx(col)
	var step := _u * 3.0
	var wide := _u * 2.6
	if Style.light:
		first = _gx(col + BEZEL_PAD + 0.1)
		wide = (_gx(col + BOARD_COL + 1) - _well_pad() - BEZEL_PAD * _u - first - 0.6 * _u) / 4.0
		step = wide + 0.2 * _u
	for r in OVERLAY_LAYOUT.size():
		for i in OVERLAY_LAYOUT[r].size():
			var action: String = OVERLAY_LAYOUT[r][i]
			var lit: bool = lit_keys[n]
			n += 1
			var rect := Rect2(first + i * step, _gy(row + r) + 1, wide, _c - 2)
			if Style.light:
				Style.rounded(ci, rect, InputDiagram.ACTION_COLORS[action] if lit else Style.key(), _u * 0.5)
			else:
				ci.draw_rect(rect, InputDiagram.ACTION_COLORS[action] if lit else Style.PANEL)
				if not lit:
					ci.draw_rect(Rect2(rect.position.x, rect.end.y - 2, rect.size.x, 2), Style.FAINT)
			var g := minf(rect.size.x, rect.size.y) * 0.9
			Icons.action(ci, action, Rect2(rect.get_center() - Vector2(g, g) / 2.0, Vector2(g, g)),
				(Style.ink() if Style.light else Style.BG) if lit else Style.dim())


func _chains(lines: Array, s: Dictionary) -> Array:
	if s.get("b2b", 0) >= 1:
		lines.append(["B2B", "×%d" % s.b2b, Style.YELLOW])
	if s.get("combo", 0) >= 1:
		lines.append(["COMBO", str(s.combo), Style.orange()])
	return lines


func _my_lines(s: Dictionary) -> Array:
	var lines := []
	if s.blitz:
		lines.append(["SCORE", str(s.score), Style.YELLOW])
		lines.append(["LEVEL", str(s.level), Style.fg()])
		lines.append(["LEFT", _fmt_time(s.goal * 1000 - s.time_ms), Style.fg()])
		lines.append(["LINES", str(s.lines), Style.fg()])
	else:
		if s.goal > 0:
			lines.append(["GARBAGE" if s.cheese else "LINES", "%d/%d" % [s.progress, s.goal], Style.fg()])
		else:
			lines.append(["LINES", str(s.lines), Style.fg()])
		lines.append(["TIME", _fmt_time(s.time_ms), Style.fg()])
		lines.append(["BLOCKS" if s.cheese else "PIECES", str(s.pieces), Style.YELLOW if s.cheese else Style.fg()])
	lines.append(["PPS", "%.2f" % s.pps, Style.fg()])
	lines.append(["APM", "%.1f" % s.apm, Style.fg()])
	if not s.blitz:
		lines.append(["KPP", "%.2f" % s.kpp, Style.fg()])
	lines.append(["FINESSE", str(s.finesse), Style.BAD if s.finesse > 0 else Style.fg()])
	return _chains(lines, s)


func _opp_lines(s: Dictionary) -> Array:
	var lines := [["LINES", str(s.lines), Style.fg()], ["ATTACK", str(s.attack), Style.fg()], ["PPS", "%.2f" % s.pps, Style.fg()],
		["APM", "%.1f" % s.apm, Style.fg()]]
	if not s.replay and not s.get("online", false):
		var n: int = s.nodes
		lines.append(["SEARCH", ("%.1fM" % (n / 1e6)) if n >= 1000000 else ("%dk" % (n / 1000)), Style.fg()])
		lines.append(["PACE", "turns" if s.turn_based else "%.1f/s" % s.bot_pps, Style.fg()])
	return _chains(lines, s)


func _put_stats(seat: Seat, box: Rect2, lines: Array) -> void:
	var pad := maxf(3.0, roundf(_u * 0.6))
	var step := roundf(_c * 0.8)
	var r0 := mini(STATS_ROW, 24 - lines.size())
	for i in lines.size():
		seat.line(i).put(_draw_stat, [box.position.x + pad, box.end.x - pad, _gy(r0) + i * step + step / 2.0, pad, lines[i], _spot()])


func _draw_stat(ci: CanvasItem, left: float, right: float, cy: float, pad: float, line: Array, _at: Array) -> void:
	var label_size := int(_u / 0.6 * 0.72 * 1.12)
	var lw := Style.text_width(line[0], label_size, Style.DISPLAY, 600, 0.08)
	var room := right - left - lw - pad
	var vs := int(_u / 0.6 * 0.8)
	var vw := Style.text_width(line[1], vs, Style.MONO, 700)
	if vw > room:
		vs = maxi(4, int(vs * room / vw))
	Style.text(ci, Vector2(left, cy + Style.baseline(label_size, Style.DISPLAY, 600)), line[0], label_size, Style.dim(),
		Style.DISPLAY, 600, 0.08)
	var color: Color = line[2]
	# In the light theme a number in the accent is set on a chip of it: the accent alone does not show on paper.
	if Style.light and color == Style.YELLOW:
		var chip := minf(vw, room)
		var cp := vs * 0.5
		Style.rounded(ci, Rect2(right - chip - 2.0 * cp, cy - vs * 0.675, chip + 2.0 * cp, vs * 1.35), color, vs * 0.675)
		right -= cp
		color = Style.INK
	Style.text(ci, Vector2(right - 200.0, cy + Style.baseline(vs, Style.MONO, 700)), line[1], vs, color,
		Style.MONO, 700, 0.0, HORIZONTAL_ALIGNMENT_RIGHT, 200.0)


## The PPS and APM chart tops every chart on screen shares, so players compare at a glance: the highest value in
## any history (at least 1 and 10) plus a tenth.
func _shared_peaks(histories: Array) -> Array:
	var out := [1.0, 10.0]
	for h: PackedFloat32Array in histories:
		for i in h.size() / 3:
			out[0] = maxf(out[0], h[i * 3 + 1])
			out[1] = maxf(out[1], h[i * 3 + 2])
	return [out[0] * 1.1, out[1] * 1.1]


func _graphs(ci: CanvasItem, x: float, w: float, row: float, hist: PackedFloat32Array, peaks: Array, color: Color, _at: Array) -> void:
	var n := hist.size() / 3
	var size := int(_u / 0.6 * 0.72 * 1.12)
	for g in [[1, "PPS %.2f", 0.0], [2, "APM %.0f", 2.5]]:
		var idx: int = g[0]
		var cur := hist[hist.size() - 3 + idx] if n > 0 else 0.0
		var r: float = row + g[2]
		Style.text(ci, Vector2(x, _gy(r) + _c / 2.0 + Style.baseline(size, Style.DISPLAY, 600)), g[1] % cur, size, Style.dim(),
			Style.DISPLAY, 600, 0.08)
		var box := Rect2(x, _gy(r) + _c * 0.95, w, _c * 1.3).abs()
		box = Rect2(box.position.round(), box.size.round())
		for k in 4:
			var gy := box.position.y + roundf(box.size.y * k / 3.0)
			ci.draw_rect(Rect2(box.position.x, gy, box.size.x, 1), Style.faint() if k < 3 else Style.line())
		if n < 2:
			continue
		var top: float = peaks[idx - 1]
		var line := PackedVector2Array()
		var span := maxf(1.0, n - 1.0)
		for i in n:
			var v := clampf(hist[i * 3 + idx] / top, 0.0, 1.0)
			line.append(Vector2(box.position.x + i / span * box.size.x, box.end.y - v * box.size.y))
		var area := line.duplicate()
		area.append(Vector2(box.end.x, box.end.y))
		area.append(Vector2(box.position.x, box.end.y))
		if Geometry2D.triangulate_polygon(area).size() > 0:
			ci.draw_colored_polygon(area, Color(color, 0.16))
		ci.draw_polyline(line, color, 1.0)
		var last := line[line.size() - 1]
		ci.draw_rect(Rect2(last - Vector2(1.5, 1.5), Vector2(3, 3)), color)


func _player(base: float, s: Dictionary, bytes: PackedByteArray, fl: Array, co: Array, co_at: float, hist: PackedFloat32Array,
		opponent: bool, label: String) -> Dictionary:
	var who := 1 if opponent else 0
	var seat := _seats[who]
	var shake := _shake_offset(who)
	var x0 := _gx(base + BOARD_COL + 1)
	var next_left := x0 + _c * RiceltrisGame.BOARD_WIDTH + 2.0
	var next_right := _gx(base + NEXT_COL + 0.5) + (SIDE - 1) * _u
	var hold := Rect2(Vector2(_gx(base + 0.5), _gy(1.5)), Vector2(x0 - 2.0 - _gx(base + 0.5), 3 * _c))
	seat.panel.put(_panel_frame, [hold.position.x, next_right, RiceltrisGame.BOARD_HEIGHT, _spot()])
	seat.shaken.position = shake
	if s.get("can_hold", true):
		seat.hold.put(_hold_box, [base, 1.0, SIDE, int(s.hold), s.hold_used, x0 - 2.0, _spot() + _skin()])
	var field := _field_at(base + BOARD_COL, 0)
	field.panelled = true
	_put_board(seat.board, field, bytes, fl, s, label, opponent)
	_fx[who].place(field, shake)
	var next: PackedByteArray = s.next
	if opponent:
		next = next.slice(0, 5)
	if not next.is_empty():
		seat.next.put(_next_box, [base + NEXT_COL, 1.0, SIDE, next, next_left, _spot() + _skin()])
	var bottom := next.size() * 2 + 3
	_callout(field, co, co_at, bot_callout_row if opponent else callout_row,
		bot_callout_under if opponent else callout_under, bot_callout_col if opponent else callout_col, shake)
	var pad := maxf(3.0, roundf(_u * 0.6))
	# Each player's charts are in their own colour, but on paper the accent does not show: there they are in ink.
	seat.graphs.put(_graphs, [next_left + pad, next_right - next_left - 2.0 * pad, bottom + 2.0, hist, _peaks,
		Style.YELLOW if opponent and not Style.light else Style.fg(), _spot()])
	_put_stats(seat, hold, _opp_lines(s) if opponent else _my_lines(s))
	return field


## A hairline frame around one player's whole panel, from above the hold and next tags to below the name tag.
func _panel_frame(ci: CanvasItem, left: float, right: float, board_rows: int, _at: Array) -> void:
	var pad := roundf(_u * 0.75)
	var side := roundf(_u * 0.5)
	var top := _gy(1.5) - _c * 0.39 - pad
	var bottom := _gy(board_rows) + _c * 1.01 + pad
	if Style.light:
		# The light theme's bezel: paper, rounded, where the frame would be. Its wells for hold and next stand in its top
		# corners the same distance from its top as from its sides.
		top = _gy(1.5 - BOX_LIFT) - BEZEL_PAD * _u
		Style.paper_rect(ci, Rect2(left - side + 0.1 * _u, top, right - left + 2.0 * side - 0.2 * _u, bottom - top), _u * BEZEL_R)
		return
	Style.frame(ci, Rect2(left - side, top, right - left + 2.0 * side, bottom - top), maxf(5.0, _u * 1.1))


func _banner(ci: CanvasItem, f: Dictionary, row: float, label: String, bg: Color) -> void:
	var y := _gy(f.row + row)
	var w: float = f.cell * RiceltrisGame.BOARD_WIDTH
	ci.draw_rect(Rect2(f.x, y - _c * 0.9, w, _c * 1.8), bg)
	var x: float = f.x
	while x < f.x + w:
		ci.draw_rect(Rect2(x, y + _c * 0.9 - 3, minf(_u * 0.6, f.x + w - x), 3), Color(Style.INK, 0.25))
		x += _u * 1.2
	Style.text_inked(ci, Vector2(f.x + w / 2.0, y), label, int(_u / 0.6 * 1.9 * 1.12), Style.INK, Style.DISPLAY, 700, 0.08)


## Writes `s` across the middle of board `f`, where text is in the board's own colours.
func _center(ci: CanvasItem, f: Dictionary, row: float, s: String, color: Color, scale := 1.0, mono := false) -> void:
	if color == Style.TEXT:
		color = Style.well_text()
	elif color == Style.DIM:
		color = Style.well_dim()
	var size := int(_u / 0.6 * scale * (1.0 if mono else 1.12))
	var room: float = f.cell * RiceltrisGame.BOARD_WIDTH - 2.0 * _u
	var tw := Style.text_width(s, size, Style.MONO if mono else Style.DISPLAY, 700, 0.0 if mono else 0.08)
	if tw > room:
		scale *= room / tw
	_t(ci, f.col + f.w / 2.0, f.row + row, s, color, not mono, true, scale, HORIZONTAL_ALIGNMENT_CENTER)


func _overlays(ci: CanvasItem, f: Dictionary, s: Dictionary, now: float, opponent: bool, versus: bool) -> void:
	var mid := floorf(f.h / 2.0)
	var retry := "TAP TO RETRY" if touch_on else ("R RETRY · W WATCH REPLAY" if can_watch_last() else "R TO RETRY")
	var online: bool = net.get("active", false)
	if versus and not online:
		retry = retry.replace("RETRY", "REMATCH")
	if online:
		retry = "WAITING FOR THE NEXT ROUND"
	if not opponent and game_paused() and s.state in ["playing", "countdown"]:
		_banner(ci, f, mid, "PAUSED", Style.YELLOW)
	elif s.state == "countdown":
		# While the versus intro is up it shows the count itself.
		if not (_intro.running() and _intro.visible):
			VersusIntro.count(ci, Vector2(f.x + f.cell * RiceltrisGame.BOARD_WIDTH / 2.0, f.y + f.cell * f.h / 2.0), f.cell * 3.8,
				str(int(s.get("countdown", stats.countdown))))
	elif s.state == "playing" and now - go_at < 0.5:
		_banner(ci, f, mid, "GO", Style.YELLOW)
	elif opponent:
		if s.state == "top_out":
			_banner(ci, f, mid, "K.O.", Style.BAD)
	elif s.state == "finished":
		if versus:
			_banner(ci, f, mid - 1, "YOU WIN", Style.YELLOW)
		elif s.blitz:
			_banner(ci, f, mid - 2, "TIME UP", Style.YELLOW)
			_center(ci, f, mid, str(s.score), Style.TEXT, 1.6, true)
			_center(ci, f, mid + 1.5, "LEVEL %d · %d LINES" % [s.level, s.lines], Style.DIM)
		else:
			_banner(ci, f, mid - 2, "CLEAR", Style.GOOD)
			_center(ci, f, mid, _fmt_time(s.time_ms), Style.TEXT, 1.4, true)
			if s.cheese:
				_center(ci, f, mid + 1.5, "%d BLOCKS" % s.pieces, Style.YELLOW)
		_center(ci, f, mid + 3, retry, Style.DIM)
	elif s.state == "top_out":
		_banner(ci, f, mid - 1, "K.O." if versus else "TOP OUT", Style.BAD)
		_center(ci, f, mid + 1, retry, Style.DIM)
	if not opponent and net.get("phase", "") == "closed":
		_banner(ci, f, mid - 4, "DISCONNECTED", Style.BAD)
		_center(ci, f, mid - 2, str(net.reason), Style.DIM, 0.8)
		_center(ci, f, mid - 1, "ESC FOR THE MENU", Style.DIM, 0.8)


func _draw_touch() -> void:
	var held := touch_held.values()
	for tb in touch_buttons:
		var r: Rect2 = tb[1]
		var on: bool = tb[0] in held
		draw_rect(r, Style.YELLOW if on else Color(Style.PANEL, 0.88))
		draw_rect(Rect2(r.position + Vector2(0.5, 0.5), r.size - Vector2(1, 1)), Style.YELLOW if on else Color("34373e"), false, 1.0)
		var g := r.size.x * 0.5
		Icons.action(self, tb[0], Rect2(r.get_center() - Vector2(g, g) / 2.0, Vector2(g, g)), Style.INK if on else InputDiagram.ACTION_COLORS[tb[0]])


func _draw_replay_bar(ci: CanvasItem, cols: float) -> void:
	var info: Dictionary = game.replay_info()
	if info.is_empty():
		return
	var state := "PAUSED" if info.paused else ("END" if info.finished else "REPLAY")
	var y := -REPLAY_ROWS + 0.4
	var size := int(_u / 0.6 * 0.95 * 1.12)
	var tag_w := Style.tag(ci, _gx(1), _gy(y) + _c / 2.0, state, size, Style.YELLOW, Style.INK, false, Color(0, 0, 0, 0), _c * 0.78)
	var times := "%s / %s" % [_fmt_time(info.position_ms), _fmt_time(info.duration_ms)]
	var left := 2.0 + tag_w / _u
	_t(ci, left, y, times, Style.fg())
	var bar_x := _gx(left + times.length() + 2)
	var bar_r := _gx(cols - 1)
	var bar_y := _gy(y) + _c * 0.4
	var span := maxf(0.0, bar_r - bar_x)
	ci.draw_rect(Rect2(bar_x, bar_y, span, _c * 0.2), Style.panel())
	ci.draw_rect(Rect2(bar_x, bar_y, span * minf(1.0, info.position_ms / maxf(1.0, info.duration_ms)), _c * 0.2), Style.YELLOW)


func _exit_tree() -> void:
	if _over.is_valid():
		RenderingServer.free_rid(_over)
		_over = RID()


func _draw() -> void:
	RenderingServer.canvas_item_clear(_over)
	_shown = _looks()
	_moved = false
	# Settings opened from a game show it behind them, as it was when they were opened.
	_table.visible = not stats.is_empty() and (not pages.is_open() or pages.over_game())
	if not _table.visible:
		return
	var stage := get_viewport_rect().size
	if Style.light:
		Style.ground(self, Rect2(Vector2.ZERO, stage))
		Style.halftone(self, stage)
	else:
		Style.dark_ground(self, stage)
	var play := _touch_layout(stage)
	if touch_on:
		_draw_touch()
	_place_brush()
	_place_table(play)
	for seat in _seats:
		seat.settle()
	for layer: DrawLayer in [_brush_layer, _keys_layer, _notes_layer]:
		layer.settle()


func _place_table(play: Rect2) -> void:
	var versus: bool = stats.versus and not bot_stats.is_empty() and bot_board.size() == board.size()
	var portrait := not versus and play.size.y > play.size.x * 1.1
	var cols := 40.0 if portrait else (2.0 * PANEL + GAP if versus else float(PANEL))
	var replay: bool = game.in_replay()
	var top := float(REPLAY_ROWS) if replay else 0.0
	if portrait and replay:
		# Without a frame there is no edge kept for the replay's bar and buttons, so it is left here.
		play = play.grow_individual(0, -EDGE, 0, -EDGE)
	# The frames sit in the middle of the height, or under the replay bar.
	var rows := 27.0 + top
	var deep := play.size.y / rows
	if not portrait:
		rows = FRAME_ROWS + (top + FRAME_TOP if replay else 0.0)
		deep = minf((play.size.y - 2.0 * EDGE) / rows, play.size.y / (rows + 2.0 * MARGIN))
		if not replay:
			top = -FRAME_TOP
	_u = floorf(minf(play.size.x / cols, deep / 2.0))
	if _u < 3:
		return
	_c = _u * 2.0
	_ox = play.position.x + floorf((play.size.x - cols * _u) / 2.0)
	_oy = play.position.y + floorf((play.size.y - rows * _c) / 2.0 + top * _c)
	var now := Time.get_ticks_msec() / 1000.0
	flashes = flashes.filter(func(f: Array) -> bool: return now - f[1] < FLASH_TIME)
	bot_flashes = bot_flashes.filter(func(f: Array) -> bool: return now - f[1] < FLASH_TIME)
	var title: String = "LAN MATCH" if net.get("active", false) else stats.mode_name
	_bot_field = {}
	if portrait:
		var seat := _seats[0]
		var shake := _shake_offset(0)
		seat.shaken.position = shake
		var px0 := _gx(10)
		if stats.get("can_hold", true):
			seat.hold.put(_hold_box, [0.0, 1.0, 9.0, int(stats.hold), stats.hold_used, px0 - 2.0, _spot() + _skin()])
		_field = _field_at(9, 0)
		_put_board(seat.board, _field, board, flashes, stats, title, false)
		var next: PackedByteArray = stats.next
		if not next.is_empty():
			seat.next.put(_next_box, [31.0, 1.0, 9.0, next.slice(0, 4), px0 + _c * RiceltrisGame.BOARD_WIDTH + 2.0,
				_spot() + _skin()])
		_fx[0].place(_field, shake)
		_callout(_field, callout, callout_at, callout_row, callout_under, callout_col, shake)
	else:
		_peaks = _shared_peaks([history, bot_history] if versus else [history])
		_field = _player(0, stats, board, flashes, callout, callout_at, history, false, title)
		if (not versus or game.in_replay()) and cfg.input_hud:
			_keys_layer.put(_draw_keys, [0.0, 12.0, _lit_keys(stats.inputs if game.in_replay() else null), _spot()])
		if versus:
			_bot_field = _player(PANEL + GAP, bot_stats, bot_board, bot_flashes, bot_callout, bot_callout_at, bot_history, true,
				str(bot_stats.get("name", "Cold Clear")))
	_notes_layer.put(_draw_notes, [portrait, versus, cols, now])


## The words over and around the boards.
func _draw_notes(ci: CanvasItem, portrait: bool, versus: bool, cols: float, now: float) -> void:
	if portrait:
		var prog: String = ("%d pts" % stats.score) if stats.blitz else (("%d/%d" % [stats.progress, stats.goal]) if stats.goal > 0 else "%dL" % stats.lines)
		var clock := _fmt_time(stats.goal * 1000 - stats.time_ms) if stats.blitz else _fmt_time(stats.time_ms)
		_t(ci, 20, 24.4, "%s   %s   %.2f pps" % [prog, clock, stats.pps], Style.fg(), false, true, 1.0, HORIZONTAL_ALIGNMENT_CENTER)
	elif now - finesse_at < CALLOUT_TIME:
		_t(ci, SIDE / 2.0, 11, "FINESSE", Style.BAD, true, true, 1.0, HORIZONTAL_ALIGNMENT_CENTER)
	_overlays(ci, _field, stats, now, false, versus)
	if versus:
		if net.get("active", false):
			var line := "ROUND %d   %d - %d" % [net.round, net.score_you, net.score_them]
			if net.rematch_them and not net.rematch_you:
				line += "   REMATCH?"
			_t(ci, PANEL + GAP + BOARD_COL + 11, 23.6, line, Style.dim(), true, false, 0.9, HORIZONTAL_ALIGNMENT_CENTER)
		_overlays(ci, _bot_field, bot_stats, now, true, true)
	_draw_replay_bar(ci, cols)


func _shake_offset(who: int) -> Vector2:
	return (game.fx_shake(who, _fx_now) * _c).round()


func _fx_sync() -> void:
	if _fx.is_empty():
		return
	var palette := PackedInt64Array([Color.WHITE.to_rgba32()])
	for k in range(1, 9):
		palette.append(skin_colors[k].to_rgba32() if k < skin_colors.size() else Color.WHITE.to_rgba32())
	game.fx_set_palette(palette)
	game.fx_set_flags(bool(cfg.shake), bool(cfg.effects), reduced_motion)
