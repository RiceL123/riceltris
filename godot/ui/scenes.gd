extends Node
## The pages of the menu. A page's items take the place of the mode cards, what the selected one shows takes the
## place of the boards in the frame, and the bar under the frame works it. build() gives
##   {width, items, start, sweeps, plain, error, state}
## with `start` the item selected at first, `plain` a page without a heading, and `state` a name that changes when the
## items become another set. An item is
##   {id, find, label, value, hint, icon | color | action | skin, prompt, careful, inside, stats, control, view}
## and holds plain values: the whole page is built again when one of them changes. `careful` items are only worked from
## the bar, and Enter on an `inside` one goes into the frame. A control is one of
##   {type: "step", lo, hi, cap, step, ladder, value, fmt, parse, change}
##   {type: "pick", labels, current, pick, other}
##   {type: "acts", acts: [{label, run, icon, quiet, on, off}]}: the first that isn't `quiet` is what Enter does
##   {type: "text", value, placeholder, max, write, act}
##   {type: "none", text}
## and a view is {kind, ...}: see console.gd for what each kind shows, and panel.gd for the one that is read and used.

const Painter := preload("res://ui/painter.gd")
const Share := preload("res://ui/share.gd")
const BOARD := 520.0
const WIDE := 740.0
const NODE_LADDER := [0, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 300000, 500000, 1000000]
const TRY := {"kind": "try", "board": "zen"}
const DEMO := {"kind": "demo"}
const SLICE_MS := 6
## How far "forward" skips in a replay.
const SKIP_MS := 5000.0

## What each saved round came to, by file. A round never changes, so it is only worked out once.
static var _totals := {}

var app: Node
var pages: Node
var console: Control
var _skins: Array = []
var _entries: Array = []
var _loaded := false
var _uncounted: Array = []
var _counter: RiceltrisGame
var _skips := -1
var _join_code := ""
var _copied := false
## The settings code that was copied, the one being typed, and once that is in use, what could not be had from it.
var _shared := ""
var _code := ""
var _used: Variant = null


func _init(owner_app: Node, owner_pages: Node, owner_console: Control) -> void:
	app = owner_app
	pages = owner_pages
	console = owner_console
	set_process(false)


## Reads the files of skins and replays again when they are next shown.
func forget() -> void:
	_skins = []
	_entries = []
	_loaded = false


func build(key: String) -> Dictionary:
	var page := {"width": BOARD, "items": [], "start": "", "sweeps": false, "plain": false, "error": "", "state": ""}
	var more := {}
	match key:
		"handling": more = {"items": _handling()}
		"controls": more = {"items": _controls(), "width": WIDE}
		"bot": more = {"items": _bot()}
		"sound": more = {"items": _sound()}
		"skin": more = {"items": _skin_items(), "start": "theme", "sweeps": true}
		"replays": more = {"items": _replays(), "sweeps": true}
		"scoring": more = {"items": _scoring(), "width": WIDE, "sweeps": true}
		"about": more = {"items": _about(), "sweeps": true, "plain": true}
		"lan": more = _lan()
	page.merge(more, true)
	return page


func _item(id: String, label: String, value: String, hint: String, control: Dictionary, more := {}) -> Dictionary:
	var it := {"id": id, "find": id, "label": label, "value": value, "hint": hint, "control": control, "view": DEMO, "prompt": "", "careful": false, "inside": false}
	it.merge(more, true)
	return it


func _changed() -> void:
	console.reload()


func _set_to(key: String) -> Callable:
	return func(v: Variant) -> void:
		app.set_setting(key, v)
		_changed()


func _step(lo: float, hi: float, step: float, value: float, fmt: Callable, change: Callable, more := {}) -> Dictionary:
	var c := {"type": "step", "lo": lo, "hi": hi, "cap": INF, "step": step, "ladder": [], "value": value, "fmt": fmt, "parse": Stepper.number,
		"change": change}
	c.merge(more, true)
	return c


func _pick(labels: Array, current: int, pick: Callable) -> Dictionary:
	return {"type": "pick", "labels": labels, "current": current, "pick": pick}


func _switch(key: String) -> Dictionary:
	return _pick(["Off", "On"], 1 if app.cfg[key] else 0, func(i: int) -> void:
		app.set_setting(key, i == 1)
		_changed())


func _acts(list: Array) -> Dictionary:
	return {"type": "acts", "acts": list}


func _act(label: String, run: Callable, more := {}) -> Dictionary:
	var a := {"label": label, "run": run}
	a.merge(more)
	return a


func _on_off(key: String) -> String:
	return "On" if app.cfg[key] else "Off"


func _handling() -> Array:
	var c: Dictionary = app.cfg
	var ms := func(v: float) -> String: return "%d ms" % int(v)
	var arr := func(v: float) -> String: return "instant" if v <= 0 else "%d ms" % int(v)
	var sdf := func(v: float) -> String: return "instant" if v >= app.SDF_INSTANT else "%d×" % int(v)
	var order := int(c.randomizer)
	var try_it := {"view": TRY}
	return [
		_item("das", "DAS", ms.call(c.das), "How long you hold a direction before the piece slides.",
			_step(0, 500, 1, c.das, ms, _set_to("das"), {"cap": 5000.0}), try_it),
		_item("arr", "ARR", arr.call(c.arr), "The time per column while it slides.",
			_step(0, 100, 1, c.arr, arr, _set_to("arr"), {"cap": 5000.0, "parse": Stepper.word_or_number(["instant", "inf"], 0.0)}), try_it),
		_item("sdf", "SDF", sdf.call(c.sdf), "How fast soft drop falls.",
			_step(1, app.SDF_INSTANT, 1, c.sdf, sdf, _set_to("sdf"),
				{"cap": float(app.SDF_INSTANT), "ladder": app.SDF_STEPS, "parse": Stepper.word_or_number(["instant", "inf", "∞"], app.SDF_INSTANT)}), try_it),
		_item("order", "Piece order", pages.RANDOMIZERS[order], "How pieces are dealt, from the next game.",
			_pick(pages.RANDOMIZERS, order, _set_to("randomizer")), try_it),
	] + _sharing()


## The settings as a code to copy, a code to paste, and once one is in use, the way back.
func _sharing() -> Array:
	var own := Share.own_code(app)
	var out: Array = [
		_item("share", "Share a code", "", "Everything you have set, in one short code.", _acts([
			_act("Copied" if _shared == own else "Copy code", func() -> void:
				DisplayServer.clipboard_set(own)
				_shared = own
				_changed()),
		]), {"view": _told("Your settings", "In one code", "Your name and addresses are not in it. A skin or sound pack of your own goes by its name.", {"code": own})}),
		_item("use-code", "Use a code", "", "Paste a code to see what is in it, then use it.", _text(_code, "RTS1-…", func(t: String) -> void:
			_code = t
			_used = null
			_changed(), {"act": {"label": "Use it", "run": func(_t: String) -> void: _use_code()}}), {"view": _incoming()}),
	]
	if not Share.replaced.is_empty():
		out.append(_item("undo-code", "Undo the code", "", "Puts your settings back as they were before it.", _acts([
			_act("Undo the code", func() -> void:
				Share.undo(app)
				_code = ""
				_used = null
				_changed()),
		]), {"view": _told("In use", "Settings from a code", "Undo puts yours back, until the app is closed.")}))
	return out


func _told(kicker: String, title: String, text: String, more := {}) -> Dictionary:
	var v := {"kind": "info", "kicker": kicker, "title": title, "text": text, "code": "", "facts": []}
	v.merge(more, true)
	return v


func _incoming() -> Dictionary:
	if _code.strip_edges() == "":
		return _told("A code", "Someone's settings", "Paste the code in the field below. It takes the place of your settings, and can be undone.")
	var read := Share.read_code(_code)
	if read.has("error"):
		return _told("A code", "Can't be used", read.error)
	if _used != null:
		return _told("A code", "In use", " ".join(["The code took the place of your settings. “Undo the code” puts them back, until the app is closed."] + _used))
	return _told("A code", "What is in it", "It takes the place of your settings, and can be undone.", {"facts": read.about})


func _use_code() -> void:
	var read := Share.read_code(_code)
	# Once only, so that a second Enter doesn't make it the settings to go back to.
	if read.has("error") or _used != null:
		return
	_used = Share.use(app, read)
	_changed()


func _labels(action: String, pad: bool) -> Array[String]:
	var out: Array[String] = []
	for e in InputMap.action_get_events(action):
		if app.is_pad(e) == pad:
			out.append(app.event_label(e))
	return out


func _capture_act(action: String, kind: String, label: String, asking: String, more := {}) -> Dictionary:
	if pages.capture_action == action and pages.capture_kind == kind:
		return _act(asking, func() -> void: pages.capture("", kind), {"on": true})
	return _act(label, func() -> void: pages.capture(action, kind), more)


func _controls() -> Array:
	var out: Array = []
	# The page's settings come first, where they are seen; the keys for each move, of which there are many, after them.
	out.append(_hud_item())
	var uses := {"search": "Jump to a page or a setting, from anywhere.", "settings": "Open the settings from a game, and go back to it."}
	for id: String in app.SHORTCUTS:
		var text: String = app.shortcut_text(id)
		out.append(_item("shortcut-" + id, app.SHORTCUT_LABELS[id], text if text != "" else "—", uses[id], _acts([
			_capture_act(id, "chord", "Set shortcut", "Press keys…"),
			_act("Clear", func() -> void:
				app.clear_shortcut(id)
				_changed(), {"quiet": true}),
		])))
	for action: String in app.ACTION_ORDER:
		var keys := _labels(action, false)
		var pads := _labels(action, true)
		out.append(_item(action, app.ACTION_LABELS[action], "—" if keys.is_empty() else " ".join(keys),
			"%s · %s. Up to four of each." % ["No key" if keys.is_empty() else "  ".join(keys), "no button" if pads.is_empty() else "  ".join(pads)],
			_acts([
				_capture_act(action, "key", "Add key", "Press a key…"),
				_capture_act(action, "pad", "Add button", "Press it…", {"quiet": true}),
				_act("Clear", func() -> void:
					InputMap.action_erase_events(action)
					app.save_settings()
					_changed(), {"quiet": true}),
			]), {"find": "bind-" + action, "action": action}))
	out.append(_item("reset", "Reset controls", "", "Puts every key, button and shortcut back to its default.", _acts([
		_act("Reset controls", func() -> void:
			app.default_bindings()
			app.save_settings()
			_changed()),
	]), {"careful": true}))
	var waiting: String = pages.capture_action
	for it: Dictionary in out:
		if it.id != "hud":
			it.view = {"kind": "devices", "action": waiting if waiting in app.ACTION_ORDER else it.get("action", "")}
	return out


## The input display, which is set on the Controls page and on the Appearance page both. With it, a board to try, with
## the keys you press beside it while the display is on.
func _hud_item() -> Dictionary:
	return _item("hud", "Input display", _on_off("input_hud"), "The buttons you press, beside the board in solo play and replays.",
		_switch("input_hud"), {"view": {"kind": "try", "board": "zen", "hud": true}})


func _bot() -> Array:
	var c: Dictionary = app.cfg
	var pps := func(v: float) -> String: return "%.1f pps" % v
	var ms := func(v: float) -> String: return "%d ms" % int(v)
	var out: Array = [
		_item("pace", "Pace", "Turn-based" if c.bot_turn_based else "Real-time", "Turn-based: it plays one piece for each of yours.",
			_pick(["Turn-based", "Real-time"], 0 if c.bot_turn_based else 1, func(i: int) -> void:
				app.set_setting("bot_turn_based", i == 0)
				_changed())),
		_item("speed", "Speed", pps.call(c.bot_pps), "Pieces per second, when it plays in real time.",
			_step(0.2, 10, 0.1, c.bot_pps, pps, _set_to("bot_pps"), {"cap": 100.0})),
		_item("think", "Think", ms.call(c.bot_think), "A pause before each move.",
			_step(0, 5000, 50, c.bot_think, ms, _set_to("bot_think"), {"cap": 60000.0})),
	]
	var params: Dictionary = app.game.get_bot_params()
	for p: Array in app.BOT_PARAMS:
		out.append(_weight(p, params[p[0]]))
	out.append(_item("reset-engine", "Reset engine", "", "Puts the search limit and every weight back to its default.", _acts([
		_act("Reset engine", func() -> void:
			app.reset_bot_params()
			_changed()),
	]), {"careful": true}))
	for it: Dictionary in out:
		it.view = {"kind": "try", "board": "bot"}
	return out


func _weight(p: Array, value: float) -> Dictionary:
	var key: String = p[0]
	var step: float = p[4]
	var form := "%.1f" if step >= 0.1 else "%.2f"
	var fmt := func(v: float) -> String: return form % v
	var hint: String = "A %s: how much it counts in choosing a move." % p[5]
	var more := {}
	if key == "exploration":
		hint = "How widely it searches."
	elif key == "node_limit":
		var top := "1M (max)" if RiceltrisGame.bot_external() else "3M (max)"
		fmt = func(v: float) -> String: return top if v <= 0 else "%dk" % int(v / 1000)
		hint = "Positions it looks at for each move. More is stronger, and uses more of your processor."
		more = {"ladder": NODE_LADDER, "cap": 1000000.0 if RiceltrisGame.bot_external() else 3000000.0, "parse": Stepper.word_or_number(["max"], 0.0)}
	var change := func(v: float) -> void:
		app.set_bot_param(key, v)
		_changed()
	return _item(key, p[1], fmt.call(value), hint, _step(p[2], p[3], step, value, fmt, change, more), {"find": "bot-" + key})


func _use_sounds(pack: String) -> void:
	app.set_setting("sound_pack", pack)
	app.load_sound_pack()
	app.play_cue("line_clear", 4)
	_changed()


## The button that brings in files of the player's own: a folder to put them in, or a chooser in a browser.
func _files_act(dir: String, kind: String, choose: String) -> Dictionary:
	if OS.has_feature("web"):
		return _act(choose, func() -> void: app.web_import(kind))
	return _act("Open the folder", func() -> void:
		DirAccess.make_dir_recursive_absolute(dir)
		OS.shell_open(ProjectSettings.globalize_path(dir)))


func _sound() -> Array:
	var volume := func(v: float) -> String: return "muted" if v <= 0 else "%d%%" % int(v)
	var voices := Array(RiceltrisGame.sound_voices())
	var packs: Array = ["Built in"]
	if DirAccess.dir_exists_absolute(app.SOUND_DIR):
		packs.append_array(Array(DirAccess.get_directories_at(app.SOUND_DIR)))
	var pack: String = app.cfg.sound_pack
	var built_in := pack == "" or pack.begins_with("voice:")
	var out: Array = [
		_item("volume", "Volume", volume.call(app.cfg.volume), "How loud every sound is. Alt+scroll changes it from anywhere.",
			_step(0, 100, 5, app.cfg.volume, volume, app.volume.change, {"cap": 100.0, "parse": Stepper.word_or_number(["muted", "mute", "off"], 0.0)})),
		_item("voice", "Voice", app.voice if built_in else "", "The built-in sounds, made as they play.",
			_pick(voices, voices.find(app.voice) if built_in else -1, func(i: int) -> void:
				_use_sounds("" if voices[i] == "Classic" else "voice:" + str(voices[i])))),
		_item("pack", "Sound pack", "Built in" if built_in else pack, "Sounds of your own, in place of the built-in ones.",
			_pick(packs, 0 if built_in else packs.find(pack), func(i: int) -> void: _use_sounds("" if i == 0 else str(packs[i])))),
		_item("import", "Add a pack", "", "A folder of files named like TETR.IO PLUS packs: harddrop.ogg, clearquad.wav…",
			_acts([_files_act(app.SOUND_DIR, "sounds", "Choose sound files")])),
	]
	for it: Dictionary in out:
		it.view = TRY
	return out


func _skin_items() -> Array:
	if _skins.is_empty():
		for value: String in app.skin_choices():
			_skins.append([value, app.skin_data(value)])
	# The page's settings come first, where they are seen; the skins, of which there are many, after them.
	var out: Array = []
	var theme: int = app.theme_index(app.theme_choice())
	out.append(_item("theme", "Theme", str(app.THEMES[theme][1]), "How the menu is drawn: light, dark, or as your system is.",
		_pick(app.THEMES.map(func(t: Array) -> String: return t[1]), theme, func(i: int) -> void:
			app.pick_theme(app.THEMES[i][0])
			_changed())))
	out.append(_item("shake", "Board shake", _on_off("shake"), "On clears, spins and incoming garbage.", _switch("shake")))
	out.append(_item("parallax", "Menu parallax", _on_off("parallax"), "The menu turns toward what is selected, in depth.", _switch("parallax")))
	out.append(_item("versus_intro", "Versus intro", _on_off("versus_intro"),
		"Before a versus round, the count shows who plays whom, and how Cold Clear is tuned.", _switch("versus_intro")))
	out.append(_item("effects", "Clear effects", _on_off("effects"), "Pixel bursts on clears and spins.", _switch("effects")))
	out.append(_hud_item())
	for s: Array in _skins:
		var value: String = s[0]
		var data: Dictionary = s[1]
		var used: bool = value == app.cfg.skin
		var broken: String = data.get("error", "")
		var use := _act("Select skin", func() -> void:
			app.set_setting("skin", value)
			app.load_skin()
			console.sweep()
			_changed(), {"icon": "skins"})
		if used:
			use = _act("In use", _changed, {"off": true})
		elif broken != "":
			use = _act("Unreadable", _changed, {"off": true})
		var hint := "On every board now." if used else "Shown on the board. Select it to use it everywhere."
		out.append(_item("skin:" + value, str(data.get("name", value)), "In use" if used else ("Unreadable" if broken != "" else ""),
			"This file can't be used: %s." % broken if broken != "" else hint, _acts([use]), {
				"find": "skin" if used else "", "skin": data, "view": DEMO if broken != "" else {"kind": "demo", "skin": data},
				"prompt": "" if used or broken != "" else "Click the board to use it",
			}))
	out.append(_item("import", "Add a skin", "", "An image strip: Jstris (9:1) or TETR.IO legacy (372×30).",
		_acts([_files_act(app.SKIN_DIR, "skin", "Choose an image")])))
	return out


static func span(ms: float) -> String:
	var tenths := roundi(ms / 100.0)
	return "%d:%04.1f" % [floori(tenths / 600.0), (tenths % 600) / 10.0]


func _replays() -> Array:
	if not _loaded:
		_loaded = true
		_entries = app.replay_entries()
		_uncounted = _entries.filter(func(e: Dictionary) -> bool: return not _totals.has(e.file))
		_skips = -1
		set_process(not _uncounted.is_empty())
	var out: Array = []
	for e: Dictionary in _entries:
		out.append(_replay(e))
	var hint := "Nothing saved yet. Finish a round and it is kept here." if _entries.is_empty() \
		else "Your latest %d rounds. Add others by putting their files here." % app.REPLAY_KEEP
	if OS.has_feature("web"):
		if out.is_empty():
			out.append(_item("none", "No replays", "", hint, {"type": "none", "text": "Every round you finish is kept here to watch again."}, {"icon": "replays"}))
		return out
	out.append(_item("folder", "Replay files", "", hint, _acts([_files_act(app.REPLAY_DIR, "", "")]), {"icon": "replays"}))
	return out


func _replay(e: Dictionary) -> Dictionary:
	var info: Dictionary = e.info
	var label := str(info.mode)
	var icon := "replays"
	for m: Dictionary in app.MODES:
		if label.begins_with(m.name):
			label = m.get("short", m.name)
			icon = m.icon
			break
	var result := str(info.result)
	var said := result.get_slice(" · ", 0)
	var t: Dictionary = _totals.get(e.file, {})
	var ms := float(t.get("time_ms", info.duration_ms))
	var acts: Array = [_act("Watch", func() -> void: app.watch_replay(e.text), {"icon": "replays"})]
	if OS.has_feature("web"):
		acts.append(_act("Save", func() -> void: app.download_replay(e.file, e.text), {"quiet": true}))
	acts.append(_act("Delete", func() -> void:
		app.delete_replay(e.file)
		forget()
		_changed(), {"quiet": true}))
	return _item(e.file, label, "cleared" if said.get_slice(":", 0).is_valid_int() and said.contains(":") else said,
		"%s · %s" % [result if result != "" else "No result", app.ago(int(info.date))], _acts(acts), {
			"find": "", "icon": icon, "view": {"kind": "replay", "file": e.file, "text": e.text}, "prompt": "Click the board to watch",
			# Each with what it says where they don't all fit.
			"stats": [[span(ms), "time", "%d:%02d" % [floori(roundi(ms / 1000.0) / 60.0), roundi(ms / 1000.0) % 60]],
				["%.1f" % t.apm if t.has("apm") else "–", "APM", "%d" % roundi(t.apm) if t.has("apm") else "–"],
				["%.2f" % t.pps if t.has("pps") else "–", "PPS", "%.2f" % t.pps if t.has("pps") else "–"]],
		})


## Plays the saved rounds through, a few milliseconds a frame: files don't hold the rates.
func _process(_dt: float) -> void:
	if not console.is_visible_in_tree():
		return
	if _counter == null:
		_counter = RiceltrisGame.new()
	var until := Time.get_ticks_msec() + SLICE_MS
	var counted := false
	while not _uncounted.is_empty() and Time.get_ticks_msec() < until:
		var e: Dictionary = _uncounted[0]
		if _skips > 0:
			_counter.replay_control("forward")
			_skips -= 1
		elif _skips == 0:
			_totals[e.file] = _counter.get_stats()
			_counter.stop_replay()
			_uncounted.pop_front()
			_skips = -1
			counted = true
		elif _counter.start_replay(e.text) == "":
			_skips = maxi(1, ceili(float(e.info.duration_ms) / SKIP_MS))
		else:
			_totals[e.file] = {}
			_uncounted.pop_front()
	if _uncounted.is_empty():
		_counter = null
		set_process(false)
	if counted:
		_changed()


func _clear(clear_name: String, sent: int, hint: String, worth: int) -> Dictionary:
	var tint := 0
	if clear_name.begins_with("T-Spin"):
		tint = 6
	elif clear_name == "Quad":
		tint = 1
	elif clear_name.begins_with("Other"):
		tint = 5
	elif clear_name == "All clear":
		tint = 4
	return _item(clear_name, clear_name, "+%d" % worth if worth > 0 else "0", hint,
		{"type": "none", "text": "Attacks cancel the garbage waiting on your own board first. Whatever is left is sent."},
		{"color": app.skin_colors[tint] if tint > 0 else Color("8a8d94"), "view": {"kind": "lesson", "name": clear_name, "sent": sent}})


func _scoring() -> Array:
	var sc: Dictionary = RiceltrisGame.scoring()
	var out: Array = []
	var worth := {}
	for row: Array in sc.rows:
		var n := int(row[1])
		worth[row[0]] = n
		var hint := "Sends nothing on its own, but keeps a combo going."
		if n > 0:
			hint = "Sends %s to your opponent." % ("1 line" if n == 1 else "%d lines" % n)
		out.append(_clear(row[0], n, hint, n))
	var b2b := int(sc.b2b)
	var all := int(sc.all_clear)
	out.append(_clear("Back-to-back", b2b + int(worth.get("Quad", 0)), "Quads or spins in a row each send %d more. This is the second of two quads." % b2b, b2b))
	out.append(_clear("All clear", all + int(worth.get("Double", 0)), "Emptying the board sends %d more. Here a double does it." % all, all))
	var top := 1
	for v: int in sc.combo:
		top = maxi(top, v)
	out.append(_item("combo", "Combo", "to +%d" % top, "Pieces in a row that each clear a line send more and more.",
		{"type": "none", "text": "Count the pieces in a row that each cleared at least one line."},
		{"color": Color("8a8d94"), "view": {"kind": "combo", "table": sc.combo, "top": top}}))
	return out


func _credit(c: Dictionary, kicker: String) -> Dictionary:
	return _item(str(c.name), str(c.name), "", "", _acts([_act("Open website", func() -> void: OS.shell_open(c.url))]), {
		"prompt": "Click to open its website",
		"view": {"kind": "credit", "kicker": kicker, "title": str(c.name), "text": str(c.role), "facts": [["By", c.author]] + ([["Version", c.version]] if str(c.get("version", "")) != "" else []) + [["Licence", c.license]]},
	})


func _about() -> Array:
	var a: Dictionary = RiceltrisGame.about()
	var out: Array = [
		_item("riceltris", str(a.name), "", "", _acts([_act("Source code", func() -> void: OS.shell_open(a.repository))]), {
			"prompt": "Click to see the source",
			"view": {
				"kind": "credit", "kicker": "Version %s" % a.version, "title": str(a.name),
				"text": "A falling-block puzzle game for the desktop, the browser and the terminal. Rules, replays and netcode live in one Rust core; "
					+ "this window is a Godot shell around it, with no server behind it.",
				"facts": [["Created by", a.author], ["Written in", ", ".join(a.languages)], ["Licence", a.license]],
			},
		}),
		_credit(a.bot, "The opponent"),
	]
	for lib: Dictionary in a.libraries:
		out.append(_credit(lib, "Built with"))
	# The rest of the project, which this version does not use: the website's and the terminal app's.
	for lib: Dictionary in a.get("others", []):
		out.append(_credit(lib, str(lib.kicker)))
	return out


func _text(value: String, placeholder: String, write: Callable, more := {}) -> Dictionary:
	var c := {"type": "text", "value": value, "placeholder": placeholder, "write": write}
	c.merge(more)
	return c


## A setting typed as text. The page is not built again for every letter: the card follows when the typing is done.
func _typed(key: String, placeholder: String, more := {}) -> Dictionary:
	return _text(str(app.cfg[key]), placeholder, func(t: String) -> void: app.set_setting(key, t.strip_edges()), more)


## A code to paste, and what takes it.
func _paste(label: String, placeholder: String, take: Callable) -> Dictionary:
	var send := func(t: String) -> void:
		var code := t.strip_edges()
		if code != "":
			take.call(code)
			_join_code = ""
			_changed()
	return _text(_join_code, placeholder, func(t: String) -> void: _join_code = t, {"act": {"label": label, "run": send}})


func _lan() -> Dictionary:
	var st: Dictionary = app.net
	var active: bool = st.get("active", false)
	var role: String = app.net_role
	var connecting: bool = st.get("phase", "connecting") == "connecting"
	if not active and role in ["", "join"] and app.net_code == "" and not app.net_lite:
		_copied = false
		return {"items": _outside(), "width": WIDE, "state": "outside", "error": app.net_error}
	var out: Array = []
	var state := "match"
	if role == "host" and (not active or connecting):
		state = "host"
		out = _hosting()
	elif role == "join" and connecting:
		state = "join"
		out = _joining()
	else:
		out = [_match_item(st, active)]
	if role == "host" or not connecting:
		out.append_array(_rules(out[0].view))
	return {"items": out, "width": WIDE, "state": state, "error": app.net_error if app.net_error != "" else pages.rules_error}


func _outside() -> Array:
	var native := RiceltrisGame.net_native()
	var out: Array = [
		_item("host", "Host a room", "", "Open a room, then send your friend the code it shows.", _acts([
			_act("Host a room", func() -> void:
				app.net_host()
				_changed(), {"icon": "lan"}),
		]), {"icon": "lan"}),
		_item("join", "Join a room", "", "Paste the code the host sent you.%s" % (" Desktop and terminal hosts also take IP:port." if native else ""),
			_paste("Join", "RT1-… or IP:port" if native else "RT1-…", func(code: String) -> void: app.net_join(code)), {"icon": "versus"}),
		_item("player", "Your name", app.player_name(), "What your opponent sees.", _typed("name", "Player", {"max": 16})),
		_item("passthrough", "Passthrough", "Zero" if int(app.cfg.passthrough) == 1 else "Full", "Full: attacks fired at the same time both land.",
			_pick(["Full", "Zero"], int(app.cfg.passthrough), _set_to("passthrough"))),
	]
	var ip: String = app.cfg.public_ip
	if native:
		var port := int(app.cfg.host_port)
		out.append(_item("port", "Host port", str(port) if port > 0 else "Random", "Forward this UDP port on your router to play over the internet.",
			_text(str(port) if port > 0 else "", "Random", func(t: String) -> void: app.set_setting("host_port", clampi(int(t), 0, 65535) if t.is_valid_int() else 0))))
		out.append(_item("address", "Public IP", ip if ip != "" else "LAN only", "Your router's internet address. VPN addresses are added by themselves.",
			_typed("public_ip", "LAN only")))
	else:
		out.append(_item("address", "Your address", ip if ip != "" else "Automatic", "Your VPN's address, when both players are in browsers.",
			_typed("public_ip", "Automatic")))
	for it: Dictionary in out:
		it.view = {"kind": "duel"}
	return out


func _leave(label: String) -> Dictionary:
	return _act(label, func() -> void:
		app.net_leave()
		_join_code = ""
		_changed(), {"quiet": true})


func _copy_code() -> void:
	DisplayServer.clipboard_set(app.net_code)
	_copied = true
	_changed()


func _copy_acts(label: String) -> Array:
	if app.net_code == "":
		return [_leave("Cancel")]
	return [_act("Copied" if _copied else label, _copy_code), _leave("Cancel")]


func _hosting() -> Array:
	var view := {"kind": "info", "kicker": "Hosting", "title": "Send this code to your friend", "code": app.net_code if app.net_code != "" else "Preparing a code…",
		"text": "They paste it and are in. Waiting for them to join…", "facts": [], "copy": _copy_code}
	var native := RiceltrisGame.net_native()
	if not native:
		view.text = "They paste it and get a code to send back. Paste that one here to connect."
		view.copied = _copied
		view.reply = _paste("Connect", "Their reply: RT1-…", func(code: String) -> void: app.net_accept(code))
	elif app.net_addresses != "":
		view.facts = [["Or type", app.net_addresses]]
	return [_item("room", "Your room", "waiting", "", _acts(_copy_acts("Copy code")), {"icon": "lan", "inside": not native, "prompt": "" if native else "Enter to paste their code", "view": view})]


func _joining() -> Array:
	var view := {"kind": "info", "kicker": "Joining", "title": "Connecting to the host…", "code": "", "text": "", "facts": []}
	if not app.net_lite:
		view.title = "Send this code back to the host"
		view.text = "Waiting for the host to connect…"
		view.code = app.net_code if app.net_code != "" else "Preparing a code…"
	return [_item("room", "Joining", "", "", _acts([_leave("Cancel")] if app.net_lite else _copy_acts("Copy reply code")), {"icon": "versus", "view": view})]


static func _sentence(s: String) -> String:
	return s.left(1).to_upper() + s.substr(1)


func _match_item(st: Dictionary, active: bool) -> Dictionary:
	var phase: String = st.get("phase", "")
	var peer: String = st.get("peer_name", "")
	var title: String = {
		"waiting": "Connected to %s" % peer, "playing": "Playing %s" % peer, "round_over": "Round over", "closed": "Disconnected",
	}.get(phase, phase.capitalize())
	var text: String = {
		"waiting": "Starting…", "round_over": "%s. Press Retry for a rematch." % _sentence(str(st.get("outcome", ""))), "closed": str(st.get("reason", "")),
	}.get(phase, "")
	var facts: Array = []
	if active:
		facts = [["Round", str(st.round)], ["You", str(st.score_you)], [peer, str(st.score_them)]]
	var acts: Array = []
	if active and phase == "playing" and app.has_game_to_resume():
		acts.append(_act("Back to the game", func() -> void: app.resume()))
	acts.append(_leave("Leave" if active else "Close"))
	return _item("room", "Room", phase.replace("_", " "), "", _acts(acts),
		{"icon": "lan", "view": {"kind": "info", "kicker": "Match", "title": title, "code": "", "text": text, "facts": facts}})


## What the rounds in a room are played with. Guests can read it, and only the host can change it.
func _rules(view: Dictionary) -> Array:
	var r: Dictionary = pages.room_rules()
	var o: Dictionary = RiceltrisGame.net_room_options()
	var host: bool = r.editable
	var rule := func(id: String, label: String, value: String, hint: String, labels: Array, current: int, values: Array) -> Dictionary:
		var control := {"type": "none", "text": "Only the host can change this."}
		if host:
			control = _pick(labels, current, func(i: int) -> void: pages.change_rule(id, values[i]))
			control.other = value
		return _item(id, label, value, hint + (" From the next round." if r.live else ""), control, {"view": view})
	var names := func(list: Array) -> Array: return list.map(func(x: Dictionary) -> String: return x.name)
	var ids := func(list: Array) -> Array: return list.map(func(x: Dictionary) -> String: return x.id)
	var bag_ids: Array = ids.call(o.bags)
	var garbage_ids: Array = ids.call(o.garbage)
	var map_names: Array = names.call(o.maps)
	var bag := bag_ids.find(r.randomizer)
	var garbage := garbage_ids.find(r.garbage)
	var damages := Array(o.damage)
	var out: Array = []
	if not host:
		out.append(rule.call("passthrough", "Passthrough", "Zero" if int(app.net.get("passthrough", 0)) == RiceltrisGame.PASSTHROUGH_ZERO else "Full",
			"Full: attacks fired at the same time both land.", [], 0, []))
	out.append(rule.call("randomizer", "Piece bag", o.bags[bag].name if bag >= 0 else str(r.randomizer), "How pieces are dealt.", names.call(o.bags), bag, bag_ids))
	out.append(rule.call("attack_percent", "Damage", "%d%%" % int(r.attack_percent), "The share of each attack's lines that is sent.",
		damages.map(func(d: int) -> String: return "%d%%" % d), damages.find(int(r.attack_percent)), damages))
	out.append(rule.call("garbage", "Garbage", o.garbage[garbage].name if garbage >= 0 else str(r.garbage), o.garbage[garbage].about if garbage >= 0 else "",
		names.call(o.garbage), garbage, garbage_ids))
	var falls: Array = o.gravity
	out.append(rule.call("gravity_ms", "Gravity", str(r.gravity_name), str(r.gravity_about), names.call(falls),
		falls.find_custom(func(g: Dictionary) -> bool: return g.ms == r.gravity_ms), falls.map(func(g: Dictionary) -> int: return g.ms)))
	var previews: Array = o.previews
	out.append(rule.call("previews", "Previews", str(r.previews), "How many of the next pieces everyone can see.",
		previews.map(func(n: int) -> String: return str(n)), previews.find(r.previews), previews))
	out.append(rule.call("hold", "Hold", "On" if r.hold else "Off", "Whether a piece can be kept for later.", ["Off", "On"], 1 if r.hold else 0, [false, true]))
	var map: Dictionary = rule.call("map", "Map", str(r.map_name), "The rows on every board at the start.", map_names, map_names.find(r.map_name),
		o.maps.map(func(m: Dictionary) -> String: return m.text))
	map.view = {"kind": "map", "map": r.map, "fixed": true}
	out.append(map)
	if host:
		out.append(_draw_item(r))
	return out


func _draw_item(r: Dictionary) -> Dictionary:
	var draft: String = pages.map_draft
	var redraw := func(text: String) -> void:
		pages.map_draft = text
		_changed()
	return _item("draw", "Draw a map", "" if Painter.grid_of(draft) == Painter.grid_of(r.map) else "not in use yet",
		"The rows every board starts with. Right-click erases.", _acts([
			_act("Use this map", func() -> void: pages.change_rule("map", pages.map_draft), {"off": Painter.has_full_row(draft)}),
			_act("Clear", redraw.bind(""), {"quiet": true}),
			_act("Copy", func() -> void: DisplayServer.clipboard_set(pages.map_draft), {"quiet": true}),
			_act("Paste", func() -> void: redraw.call(DisplayServer.clipboard_get().strip_edges()), {"quiet": true}),
		]), {"inside": true, "prompt": "Enter to paint", "view": {"kind": "map", "map": draft, "write": redraw}})
