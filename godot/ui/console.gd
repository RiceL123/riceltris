class_name Console
extends Control
## The menu: modes on the left, pages on the right, and a frame between them that shows whichever is picked. On a page
## its items take the place of the modes, and what there is to the selected one goes in the frame and the bar under it.
## scenes.gd says what is on each page.

const Scenes := preload("res://ui/scenes.gd")
const Under := preload("res://ui/under.gd")
const Notes := preload("res://ui/panel.gd")
const Painter := preload("res://ui/painter.gd")
const Lesson := preload("res://ui/lesson.gd")
const Light := preload("res://ui/light.gd")
const Volume := preload("res://ui/volume.gd")

const STAGE := Vector2(1600, 900)
const FRAME := Rect2(430, 108, 740, 600)
const PLUS := [[0.03, 0.04], [0.60, 0.07], [0.93, 0.46], [0.28, 0.93], [0.78, 0.95], [0.36, 0.15]]
const BG := Color("101214")
const FACE := Color("e4e3de")
const FACE_HI := Color("f4f3ef")
const CARD_INK := Color("14161a")
const LINE := Color(0.925, 0.933, 0.949, 0.62)
const DIM := Color("8a8d94")
const PANEL := Color("16191c")
const PILL := Color("1b1e22")
const EDGE := Color("3a3e45")
## How much of the ground covers a game waiting behind settings opened from it, in each theme.
const OVER_DARK := 0.62
const OVER_LIGHT := Color(201 / 255.0, 199 / 255.0, 192 / 255.0, 0.6)
const STROKE := 1.4
## What each tile says, its icon, and the page it opens.
const TILES := [["Handling", "settings", "handling"], ["Controls", "controls", "controls"], ["Appearance", "skins", "skin"],
	["Sound", "sound", "sound"], ["Replays", "replays", "replays"], ["Scoring", "scoring", "scoring"],
	["Cold Clear", "bot", "bot"], ["About", "about", "about"]]
const TILT := preload("res://ui/tilt.gdshader")
## A list with more items than this has smaller cards, and scrolls.
const FEW := 5
## How far the mouse goes before a press is a drag, or before it takes over again from the keyboard.
const NUDGE := 8.0
const FADE := 70.0
## The height a list of the page has, fitted.
const REEL_ROOM := 560.0
const ARROWS := {"ui_left": Vector2.LEFT, "ui_right": Vector2.RIGHT, "ui_up": Vector2.UP, "ui_down": Vector2.DOWN}
## The menu is a cube pivoting on the board, as the website's (site/src/ui/motion.js): every plane turns by the same
## angles about its own middle, TURN degrees at the edge of the stage, and slides by its depth z times SHIFT, under an
## eye EYE away. The far face, the boards seen through the frame, slides the other way.
const SHIFT := Vector2(110, 72)
const TURN := Vector2(30, -20)
const EYE := 1300.0
const FRAME_Z := 0.3
const FAR_Z := -1.2
const NOWHERE := Vector4(-1e6, -1e6, 1e6, 1e6)
## The spring the aim swings on: its rate, and how much of it is damped.
const SWING_W := 13.0
const SWING_Z := 0.68

var app: Node
var pages: Node
var selected := 0
var records := {}
var fitted := true
var _stage: Control
var _brand: Button
var _quick: Array[Button] = []
## The volume's button, one of `_quick`, and the slider under it, open while the mouse or the keys are on either. A
## finger has no hover: its first tap opens the slider, and the next one mutes; a tap anywhere else closes it.
var _loud: Button
var _slider: Volume.Fader
var _tapped := false
## Whether the press under way is a finger's while the slider is closed.
var _opens := false
var _linger := 0.0
var _pills: Control
var _bag: Control
var _back: Button
var _notice: Button
var _notice_live := false
var _notice_said := ""
var _cards: Array[Button] = []
var _frame: Button
var _boards: Array[Attract] = []
var _start: Button
var _lan: Button
var _under: Under
var _tiles: Control
var _tile_nodes: Array[Button] = []
var _badge: Control
var _name: LineEdit
var _foot: Control
var _deco: Control
var _side: Control
var _mid: Control
var _hud: Control
var _fx: Control
var _ring: Control
var _ring_rect := Rect2()
## What the ring is on, and how far it still is from there: see _follow_ring().
var _ring_on := 0
var _ring_off := Rect2()
## The control the mouse was last on. What it moves onto gets the focus, so there is one place to look for what is
## current. The cards of a page are the exception, since the focus selects them: `_aimed` is the one that is pointed at
## until the focus moves again.
var _hovered: Control
var _aimed: Button
## Where the menu is turned to, as a point of the stage from its middle (each axis -0.5 to 0.5), and how fast it moves.
var _par := Vector2.ZERO
var _par_v := Vector2.ZERO
## The planes of the menu, front first: what is on each, how deep it is, its material, and the map that turns it.
var _planes: Array[Dictionary] = []
## Where the mouse really is, before it is taken back through the plane it is over.
var _raw_mouse := Vector2.INF
## While the mouse's event goes round again with the point it is over on the menu laid out flat.
var _unturning := false
var _fw := 740.0
var _fw_tween: Tween
var _fx_t := -1.0
var _hoverables: Array[Control] = []
## Where the mouse was when a key last moved the focus. It points at nothing until it has really moved from there.
var _rest := Vector2.INF
var _frame_ref := INF
var _viewing := -1
var _bv: SubViewport
var _bart: Control
var _deep: Control
var _face: Control
var _words: Control
var _deep_tilt := ShaderMaterial.new()
## The lines of text on the frame: where each starts, and the node that carries it.
var _texts: Array[DrawLayer] = []
var _text_at := PackedVector2Array()
var _picked := false
var _view := {}
var _live: LiveBoard
var _skins: Array = []
var _skin_data: Array = []
var _skin_i := 0
var _skin_t := 0.0
var _replays: Array = []
## The page that is open, or "" for the menu itself, and what scenes.gd made of it.
var _page := ""
var _scene := {}
var _items: Array = []
var _item := 0
var _scenes: Scenes
var _dirty := false
var _fresh := false
var _was_typing := false
## Whether the focus was last in the frame, for when what had it there goes.
var _was_inside := false
## The page's items, in a column that bends like a wheel and scrolls when they don't fit.
var _reel: Control
var _reel_cards: Array[Button] = []
var _row := Vector2(340, 100)
var _row_gap := 12.0
var _scroll := 0.0
var _scroll_to := 0.0
var _scroll_max := 0.0
## How long the items have been coming in, or -1 once they are there.
var _reel_t := -1.0
var _drag_y := INF
var _drag_scroll := 0.0
var _dragged := false
## The item that was selected before the mouse was pressed: a press selects, and only a second one works the item.
var _before := -1
## What the selected item shows, where it needs a node of its own, and whether the board in it has the keys.
var _view_node: Control
var _view_id := ""
var _trying := false
var _tally := ""
var _tally_at := 0.0
## Where the tab on the board's frame ends, in the light theme.
var _tab_end := 0.0


func _init(owner_app: Node, owner_pages: Node) -> void:
	app = owner_app
	pages = owner_pages
	selected = pages.home_selected if pages.home_selected >= 0 else app.mode_index()
	_fw = _frame_width()
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_PASS
	clip_contents = true


func _ready() -> void:
	records = app.mode_records()
	_scenes = Scenes.new(app, pages, self)
	add_child(_scenes)
	_stage = Control.new()
	_stage.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_stage)
	_build_brand()
	_build_pills()
	_build_notice()
	_build_cards()
	_build_frame()
	_build_under()
	_build_tiles()
	_build_badge()
	_foot = _child(Control.new())
	_foot.draw.connect(func() -> void:
		if Style.light:
			Light.foot(_foot)
			return
		_foot.draw_rect(Rect2(0, 5, 7, 7), Style.GOOD)
		Style.text(_foot, Vector2(15, 13), "P2P · NO SERVER", 11, DIM, Style.MONO, 500, 0.12)
		var x := 15 + Style.text_width("P2P · NO SERVER", 11, Style.MONO, 500, 0.12) + 22
		Style.text(_foot, Vector2(x, 13), "RUST CORE · GODOT", 11, DIM, Style.MONO, 500, 0.12))
	_build_layers()
	app.theme_changed.connect(_on_theme)
	app.volume.changed.connect(_on_volume)
	resized.connect(_layout)
	(get_parent() as Control).resized.connect(_layout)
	_layout()
	_layout.call_deferred()
	_select(selected)
	_rest = get_viewport().get_mouse_position()
	if pages.scene_key() == "":
		_enter()
		focus_spot.call_deferred()


func _exit_tree() -> void:
	app.volume.sliding = false


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_MOUSE_EXIT:
		_raw_mouse = Vector2.INF
	# Files may have been put in the game's folders meanwhile.
	if what == NOTIFICATION_APPLICATION_FOCUS_IN and _page in ["skin", "sound", "replays"]:
		reload(true)
	elif what == NOTIFICATION_APPLICATION_FOCUS_OUT and _trying:
		_stop_trying()


## Goes to a page, or back to the menu itself with "".
func turn_to(key: String) -> void:
	if key == _page:
		if key != "":
			reload()
			_focus_card()
		return
	var from := _page
	_set_view(-1)
	_stop_trying()
	_drop_view()
	_page = key
	_scene = {}
	_items = []
	_item = 0
	_hovered = null
	_aimed = null
	_was_inside = false
	_frame_ref = INF
	_tally = ""
	_scenes.forget()
	for k in 2:
		_boards[k].skin = {}
		_boards[k].deal(7 if k == 0 and key == "" and app.MODES[selected].art == "cheese" else 0)
	if key == "":
		_under.clear()
		_deep.modulate.a = 1.0
		_frame.focus_mode = Control.FOCUS_ALL
		_frame.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	else:
		_reel_t = -1.0 if app.reduced_motion else 0.0
		_load()
	for b in _tile_nodes:
		_repaint(b)
	_resize_frame(true)
	_layout()
	sweep()
	_settle.call_deferred(from)


## Focuses the selected item of the page that was opened, or the tile of the one that was left.
func _settle(from: String) -> void:
	if not is_visible_in_tree():
		return
	if _page != "":
		_focus_card()
		return
	var tile := TILES.find_custom(func(t: Array) -> bool: return t[2] == from)
	if tile >= 0 and fitted:
		_focus(_tile_nodes[tile])
	else:
		focus_spot()


## Builds the page again before the next frame, after something it shows changed; with `fresh`, files too.
func reload(fresh := false) -> void:
	_dirty = true
	_fresh = _fresh or fresh


func _load() -> void:
	if _fresh:
		_scenes.forget()
	_dirty = false
	_fresh = false
	if not _name.has_focus():
		_name.text = app.player_name()
	_pills.queue_redraw()
	if _page == "":
		return
	var was := _scene
	var first := was.is_empty()
	_scene = _scenes.build(_page)
	_items = _scene.items
	var id: String = pages.picked.get(_page, _scene.start)
	var at := _items.find_custom(func(it: Dictionary) -> bool: return it.id == id)
	if not first and was.state != _scene.state:
		at = 0
	elif at < 0:
		at = 0 if first else clampi(_item, 0, _items.size() - 1)
	var moved: bool = first or at != _item or was.items.size() != _items.size()
	_item = at
	pages.picked[_page] = _items[at].id
	while _reel_cards.size() < _items.size():
		_add_reel_card(_reel_cards.size())
	for b in _reel_cards:
		_repaint(b)
	if moved:
		_measure_reel()
		_center_item(not first)
	_place_reel()
	_place_pills()
	_show_item()
	var f := get_viewport().gui_get_focus_owner()
	if not first and _is_item(f) and f != _card():
		_focus_card()


## Goes to the item that search calls `spot`.
func reveal(spot: String) -> void:
	if _dirty:
		_load()
	var at := _items.find_custom(func(it: Dictionary) -> bool: return it.find == spot)
	if at >= 0:
		_pick(at)
		_focus_card()


## Esc: from the frame it leads back to the selected item. Returns false when there is nothing to step back from.
func step_back() -> bool:
	if _page == "" or not (_trying or _in_frame(get_viewport().gui_get_focus_owner())):
		return false
	_stop_trying()
	_focus_card()
	return true


func _layer() -> Control:
	var c := Control.new()
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_stage.add_child(c)
	return c


func _build_layers() -> void:
	_deco = _layer()
	_deco.draw.connect(_draw_deco)
	_side = _layer()
	_mid = _layer()
	_hud = _layer()
	for c in _cards:
		c.reparent(_side, false)
	_reel = Control.new()
	_reel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	# Cut where the list's room ends, a card past it partly shown: by its plane's shader, so the cut turns with it.
	_side.add_child(_reel)
	for c in [_frame, _start, _lan, _under]:
		(c as Control).reparent(_mid, false)
	# The tiles are over the frame where the menu turns them onto it, and the cards under it.
	_tiles.reparent(_hud, false)
	_hud.move_child(_tiles, 0)
	for c in [_brand, _pills, _back, _notice, _badge, _foot] + _quick:
		(c as Control).reparent(_hud, false)
	_ring = _layer()
	_ring.draw.connect(_draw_ring)
	_build_planes()


## The planes of the menu, as the website's layers marked data-z, front first: each has the material that turns it,
## and everything drawn under its roots draws with it.
func _build_planes() -> void:
	var plane := func(z: float, roots: Array, mat: ShaderMaterial = null) -> void:
		if mat == null:
			mat = ShaderMaterial.new()
			mat.shader = TILT
		var typed: Array[Control] = []
		for r: Control in roots:
			r.material = mat
			typed.append(r)
		_planes.append({"z": z, "roots": typed, "mat": mat, "h": Basis.IDENTITY, "inv": Basis.IDENTITY})
	plane.call(0.6, [_brand] + _quick)
	plane.call(0.6, [_pills, _back])
	plane.call(0.6, [_notice])
	plane.call(0.6, [_badge])
	plane.call(0.6, [_foot])
	plane.call(1.0, [_tiles])
	plane.call(-0.5, [_start, _lan, _under])
	plane.call(FRAME_Z, [_frame])
	plane.call(1.0, _cards + [_reel])
	plane.call(FAR_Z, [_deco])
	_deep.material = _deep_tilt
	for p in _planes:
		for r: Control in p.roots:
			for n in r.find_children("*", "CanvasItem", true, false):
				_inherit(n)
	get_tree().node_added.connect(_inherit)


## What is drawn on a plane turns with it, as it comes.
func _inherit(n: Node) -> void:
	var c := n as CanvasItem
	if c == null or c.material != null or not _stage.is_ancestor_of(c) or c.get_viewport() != get_viewport():
		return
	c.use_parent_material = true


func _child(c: Control) -> Control:
	c.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_stage.add_child(c)
	return c


func _flat(b: Button) -> void:
	for st in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		b.add_theme_stylebox_override(st, StyleBoxEmpty.new())
	b.focus_mode = Control.FOCUS_ALL
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND


## A button that `draw_fn` paints on a child, its art: a Control draws itself again when it is scaled, and the tilt
## scales these on every frame. The art moves by `lift` while the button is pointed at.
func _art_button(draw_fn: Callable, on_press: Callable, lift := Vector2.ZERO) -> Button:
	var b := Button.new()
	_flat(b)
	var art := Control.new()
	art.mouse_filter = Control.MOUSE_FILTER_IGNORE
	art.set_anchors_preset(Control.PRESET_FULL_RECT)
	art.draw.connect(func() -> void: draw_fn.call(art, b))
	b.add_child(art)
	b.pressed.connect(on_press)
	# Deferred, because the button only says it is hovered once it has told everyone.
	b.set_meta("lift", lift)
	for sig: Signal in [b.mouse_entered, b.mouse_exited, b.focus_entered, b.focus_exited]:
		sig.connect(_warm.bind(b), CONNECT_DEFERRED)
	return b


func _warm(b: Button) -> void:
	var art := b.get_child(0) as Control
	var lift: Vector2 = b.get_meta("lift")
	if lift != Vector2.ZERO and not app.reduced_motion:
		art.position = lift if _hot(b) else Vector2.ZERO
	art.queue_redraw()


func _hot(b: Button) -> bool:
	return b.has_focus() or (b.is_hovered() and _rest == Vector2.INF)


## Lets the mouse point again (`Vector2.INF`), or leaves it at rest where it is until it has really moved.
func _set_rest(at: Vector2) -> void:
	if at == _rest:
		return
	_rest = at
	_under.pointed = at == Vector2.INF
	var over := get_viewport().gui_get_hovered_control() as Button
	if over != null and over.has_meta("lift"):
		_warm(over)


## An art button that is always on the menu.
func _button(draw_fn: Callable, on_press: Callable, lift := Vector2.ZERO) -> Button:
	var b := _art_button(draw_fn, on_press, lift)
	var spot := _hoverables.size()
	for sig: Signal in [b.pressed, b.focus_entered]:
		sig.connect(func() -> void:
			if _page == "":
				pages.home_spot = spot)
	_hoverables.append(b)
	_stage.add_child(b)
	return b


func _repaint(b: Button) -> void:
	(b.get_child(0) as Control).queue_redraw()


func _fill(ci: CanvasItem, pts: PackedVector2Array, col: Color) -> void:
	if not Geometry2D.triangulate_polygon(pts).is_empty():
		ci.draw_colored_polygon(pts, col)


func _draw() -> void:
	# Over a game the ground lets it show through, and in the light theme it is plain.
	var over: bool = pages.over_game()
	if Style.light:
		if over:
			draw_rect(Rect2(Vector2.ZERO, size), OVER_LIGHT)
		else:
			Light.back(self, size)
		return
	Style.dark_ground(self, size, Color(BG, OVER_DARK) if over else BG)


func _draw_deco() -> void:
	if not fitted:
		return
	if Style.light:
		Light.field_word(_deco, STAGE, _field_word())
		return
	for p in PLUS:
		var c := Vector2(p[0], p[1]) * STAGE
		_deco.draw_rect(Rect2(c.x, c.y + 7, 15, 1), Color(1, 1, 1, 0.4))
		_deco.draw_rect(Rect2(c.x + 7, c.y, 1, 15), Color(1, 1, 1, 0.4))
	_deco.draw_rect(Rect2(180.5, 40.5, 1239, 819), Color(1, 1, 1, 0.07), false, 1.0)
	_dashed(Rect2(300.5, 90.5, 999, 719), Color(0.992, 0.459, 0, 0.18))


## The word set huge along the bottom of the menu in the light theme: the mode selected, or what the page is for.
func _field_word() -> String:
	if _page == "":
		return str(app.MODES[selected].get("short", app.MODES[selected].name))
	return {"replays": "Replay", "scoring": "Score", "about": "About", "lan": "LAN"}.get(_page, "Setup")


## The name on the board's tab in the light theme.
func _tab_name() -> String:
	if _page != "":
		return _title()
	if _viewing >= 0:
		return "PREVIEW"
	return str(app.MODES[selected].get("short", app.MODES[selected].name)).to_upper()


func _dashed(r: Rect2, col: Color) -> void:
	for edge in [[r.position, Vector2(r.end.x, r.position.y)], [Vector2(r.end.x, r.position.y), r.end],
			[r.end, Vector2(r.position.x, r.end.y)], [Vector2(r.position.x, r.end.y), r.position]]:
		_deco.draw_dashed_line(edge[0], edge[1], col, 1.0, 3.0)


func _build_brand() -> void:
	var version: String = RiceltrisGame.about().version
	# Back to the menu, and on the menu itself nowhere. Not a `_button`: the menu would give the focus back to it.
	_brand = _art_button(func(ci: Control, _b: Button) -> void:
		if Style.light:
			Light.brand(ci, fitted, version, size.x >= 560, _hot(_b))
			return
		var h := ci.size.y
		var top := (h - 32) / 2.0
		ci.draw_rect(Rect2(0, top, 42, 32), Style.YELLOW)
		for cell in [[1, 0], [0, 1], [1, 1], [2, 1]]:
			ci.draw_rect(Rect2(7 + cell[0] * 10, top + 7 + cell[1] * 10, 8, 8), Style.INK)
		var fs := 26 if fitted else 20
		Style.text(ci, Vector2(54, h / 2.0 + Style.baseline(fs, Style.DISPLAY, 700)), "RICELTRIS", fs, Color("eceef0"), Style.DISPLAY, 700, 0.16)
		if size.x < 560:
			return
		var x := 54 + Style.text_width("RICELTRIS", fs, Style.DISPLAY, 700, 0.16) + 12
		Style.text(ci, Vector2(x, h / 2.0 + Style.baseline(11, Style.MONO, 500)), "v" + version, 11, DIM, Style.MONO, 500, 0.1),
		func() -> void: pages.open_scene(""))
	_brand.tooltip_text = "Menu"
	_stage.add_child(_brand)
	# The theme's button steps through the themes like a light/dark/system switch, its icon the one chosen.
	for q in [["settings", "handling", "Settings"], ["theme", "", "Theme"], ["volume", "", ""],
			["search", "", "Search"]]:
		var b := _button(func(ci: Control, btn: Button) -> void:
			var icon: String = _theme_icon() if q[0] == "theme" else (app.volume.icon() if q[0] == "volume" else q[0])
			if Style.light:
				Light.quick(ci, btn, icon, _hot(btn))
				return
			var col := Style.YELLOW if _hot(btn) else Color("f2f2ee")
			var k := btn.size.x * 34.0 / 52.0
			Icons.line(ci, icon, Rect2((btn.size - Vector2(k, k)) / 2.0, Vector2(k, k)), col, STROKE)
			ci.draw_rect(Rect2(0, btn.size.y - 2, btn.size.x, 2), Style.YELLOW if _hot(btn) else Color(1, 1, 1, 0.35)),
			func() -> void:
				if q[0] == "search":
					app.open_search()
				elif q[0] == "theme":
					app.pick_theme(app.flip_theme())
				elif q[0] == "volume":
					if not _opens:
						app.volume.toggle()
					_opens = false
				else:
					pages.open_scene(q[1]))
		b.tooltip_text = q[2]
		_quick.append(b)
	_loud = _quick[2]
	_slider = Volume.Fader.new(app.volume)
	_loud.add_child(_slider)
	_name_theme()


func _theme_icon() -> String:
	return app.THEMES[app.theme_index(app.theme_drawn())][2]


func _name_theme() -> void:
	_quick[1].tooltip_text = "Switch to " + str(app.THEMES[app.theme_index(app.flip_theme())][1])


func _on_volume() -> void:
	_repaint(_loud)
	if _page == "sound":
		reload()
	elif _viewing == 3:
		_view = _view_data(3)
		_face.queue_redraw()


## Whether `at`, on the menu laid out flat, is on the volume's button or its open slider.
func _over_volume(at: Vector2) -> bool:
	return at.is_finite() and (_has(_loud, at) or (_slider.visible and _has(_slider, at)))


## Opens the slider while it is in use, and closes it a moment after, so it can be crossed to by a corner.
func _run_slider(dt: float) -> void:
	_slider.position = Vector2((_loud.size.x - _slider.size.x) / 2.0, _loud.size.y)
	var keyed := _rest != Vector2.INF and get_viewport().gui_get_focus_owner() in [_loud, _slider]
	var pointed := _rest == Vector2.INF and _raw_mouse.is_finite() and _over_volume(_unturn(_raw_mouse))
	_linger = 0.25 if keyed or pointed or _tapped or _slider.dragging else _linger - dt
	if _slider.visible != (_linger > 0.0):
		_slider.visible = _linger > 0.0
		app.volume.sliding = _slider.visible


## The theme changed: everything on the menu draws itself again, in its colours.
func _on_theme() -> void:
	_name_theme()
	_style_seg(_bag)
	_style_name()
	if _page != "":
		reload()
	# The faces measure differently: what is placed by its text is placed again.
	_layout()
	_redraw(self)


func _redraw(n: Node) -> void:
	if n is CanvasItem:
		(n as CanvasItem).queue_redraw()
	for c in n.get_children():
		_redraw(c)


func _brand_width() -> float:
	return 54 + Style.text_width("RICELTRIS", 26 if fitted else 20, Style.DISPLAY, 700, 0.16) + 12 + Style.text_width("v0.0.0", 11, Style.MONO, 500, 0.1)


func _build_pills() -> void:
	_pills = _child(Control.new())
	_pills.draw.connect(func() -> void:
		if _page != "":
			_draw_title()
			return
		for p in _pill_rects():
			var r: Rect2 = p[0]
			if Style.light:
				Light.readout(_pills, r, p[1], p[2])
				continue
			var pts := PackedVector2Array([r.position + Vector2(10, 0), Vector2(r.end.x, r.position.y), r.end, Vector2(r.position.x, r.end.y),
				r.position + Vector2(0, 10)])
			_fill(_pills, pts, PILL)
			_pills.draw_polyline(pts + PackedVector2Array([pts[0]]), EDGE, 1.0)
			var y := r.get_center().y
			Style.text(_pills, Vector2(r.position.x + 12, y + Style.baseline(11, Style.MONO, 600)), p[1], 11, DIM, Style.MONO, 600, 0.16)
			if p[2] != "":
				var x := r.position.x + 12 + Style.text_width(p[1], 11, Style.MONO, 600, 0.16) + 10
				Style.text(_pills, Vector2(x, y + Style.baseline(20, Style.MONO, 600)), p[2], 20, Color.WHITE, Style.MONO, 600))
	_bag = _dark_seg(["7", "14", "Rnd"], int(app.cfg.randomizer), func(i: int) -> void: app.set_setting("randomizer", i))
	_pills.add_child(_bag)
	_back = _button(_draw_back, func() -> void: pages.back())


func _title() -> String:
	var tile := TILES.find_custom(func(t: Array) -> bool: return t[2] == _page)
	return str(TILES[tile][0]).to_upper() if tile >= 0 else "LAN ROOM"


func _count() -> String:
	return "%d / %d" % [_item + 1, _items.size()] if _items.size() > FEW else ""


## Where the name of the page goes, beside the button back to the menu.
func _title_rect() -> Rect2:
	var w := 26.0 + Style.text_width(_title(), 20, Style.DISPLAY, 700, 0.08)
	if _count() != "":
		w += 12.0 + Style.text_width(_count(), 11, Style.MONO, 600, 0.16)
	return Rect2((_pills.size.x + _back.size.x + 14.0 - w) / 2.0, 0, w, 40)


func _draw_title() -> void:
	var r := _title_rect()
	if Style.light:
		Light.title(_pills, r, _title(), _count())
		return
	var y := r.get_center().y
	_pills.draw_rect(r, PILL)
	_pills.draw_rect(r.grow(-0.5), EDGE, false, 1.0)
	Style.text(_pills, Vector2(r.position.x + 13, y + Style.baseline(20, Style.DISPLAY, 700)), _title(), 20, Color.WHITE, Style.DISPLAY, 700, 0.08)
	var count := _count()
	if count != "":
		Style.text(_pills, Vector2(r.end.x - 11 - Style.text_width(count, 11, Style.MONO, 600, 0.16), y + Style.baseline(11, Style.MONO, 600)), count, 11, DIM,
			Style.MONO, 600, 0.16)


## What the button back leads to: the game the settings were opened from, or the menu.
func _back_word() -> String:
	return "GAME" if pages.settings_from_game and pages.current == "settings" else "MENU"


func _draw_back(ci: Control, b: Button) -> void:
	var hot := _hot(b)
	if Style.light:
		Light.back_pill(ci, b, hot, _back_word())
		return
	var r := Rect2(Vector2.ZERO, b.size)
	ci.draw_rect(r, Style.YELLOW if hot else PILL)
	ci.draw_rect(r.grow(-0.5), Style.YELLOW if hot else EDGE, false, 1.0)
	var y := r.size.y / 2.0
	ci.draw_colored_polygon(PackedVector2Array([Vector2(22, y - 7), Vector2(13, y), Vector2(22, y + 7)]), Style.INK if hot else Style.YELLOW)
	Style.text(ci, Vector2(32, y + Style.baseline(18, Style.DISPLAY, 700)), _back_word(), 18, Style.INK if hot else Color.WHITE, Style.DISPLAY, 700, 0.1)
	Style.text(ci, Vector2(r.size.x - 11 - Style.text_width("ESC", 11, Style.MONO, 600), y + Style.baseline(11, Style.MONO, 600)), "ESC", 11,
		Style.INK if hot else DIM, Style.MONO, 600)


func _place_pills() -> void:
	if _page == "":
		_place_bag()
		return
	_back.size = Vector2(56.0 + Style.text_width(_back_word(), 18, Style.DISPLAY, 700, 0.1) + Style.text_width("ESC", 11, Style.MONO, 600), 40)
	if Style.light:
		# Its arrow is on a round chip, and Esc on a pill.
		_back.size.x += 22.0
	_back.position = _pills.position + Vector2(_title_rect().position.x - 14.0 - _back.size.x, 0)
	_back.queue_redraw()
	_pills.queue_redraw()


func _pill_values() -> Array:
	var last: String = records.get(app.MODES[selected].key, "")
	if last == "":
		last = "—"
	if Style.text_width(last, 20, Style.MONO, 600) > 220:
		last = last.left(14) + "…"
	return [["LAST", last], ["BAG", ""]]


func _pill_rects() -> Array:
	var out := []
	var vals := _pill_values()
	var widths: Array[float] = []
	for v in vals:
		var w := 12 + Style.text_width(v[0], 11, Style.MONO, 600, 0.16) + 10 + 16
		w += _bag.get_combined_minimum_size().x if v[0] == "BAG" else Style.text_width(v[1], 20, Style.MONO, 600)
		widths.append(w)
	var rows: Array = [[]]
	var line_w := 0.0
	for i in vals.size():
		if line_w > 0 and line_w + 14 + widths[i] > _pills.size.x:
			rows.append([])
			line_w = 0.0
		rows[-1].append(i)
		line_w += (14.0 if line_w > 0 else 0.0) + widths[i]
	for r in rows.size():
		var total := 0.0
		for i in rows[r]:
			total += widths[i]
		total += 14 * (rows[r].size() - 1)
		var x := (_pills.size.x - total) / 2.0
		for i in rows[r]:
			out.append([Rect2(x, r * 54, widths[i], 40), vals[i][0], vals[i][1]])
			x += widths[i] + 14
	return out


func _pills_height() -> float:
	var rects := _pill_rects()
	return (rects[-1][0] as Rect2).end.y


func _dark_seg(labels: Array, current: int, on_pick: Callable) -> Control:
	var wrap := PanelContainer.new()
	var row := HBoxContainer.new()
	wrap.add_child(row)
	var group := ButtonGroup.new()
	for i in labels.size():
		var b := Button.new()
		b.text = str(labels[i]).to_upper()
		b.toggle_mode = true
		b.button_group = group
		b.button_pressed = i == current
		b.add_theme_font_override("font", Style.font(Style.DISPLAY, 600, Style.em(13, 0.08)))
		b.add_theme_font_size_override("font_size", 13)
		b.pressed.connect(func() -> void: on_pick.call(i))
		_hoverables.append(b)
		row.add_child(b)
	_style_seg(wrap)
	return wrap


## The colours of a row of choices made by _dark_seg: in the light theme a row of round chips outlined in black, the
## one in use lit.
func _style_seg(wrap: Control) -> void:
	var lit := Style.light
	wrap.add_theme_stylebox_override("panel", StyleBoxEmpty.new() if lit else Style.box(Color("121417"), Color("4a4e56"), 1, Vector2(1, 1)))
	var row := wrap.get_child(0) as HBoxContainer
	row.add_theme_constant_override("separation", 4 if lit else 0)
	var buttons := row.get_children()
	for i in buttons.size():
		var b := buttons[i] as Button
		for st in ["normal", "hover", "pressed", "hover_pressed"]:
			var bg := Color(0, 0, 0, 0)
			if st == "hover":
				bg = Color.WHITE if lit else Color("24262b")
			elif st != "normal":
				bg = Style.YELLOW
			var s := Style.box(bg, EDGE, 0, Vector2(10, 3))
			s.content_margin_top = 4
			s.border_width_right = 0 if i == buttons.size() - 1 else 1
			if lit:
				s.set_border_width_all(0 if st.contains("pressed") else 2)
				s.border_color = Style.INK
				s.set_corner_radius_all(99)
				s.anti_aliasing = true
			b.add_theme_stylebox_override(st, s)
		b.add_theme_stylebox_override("focus", Style.outline(Style.INK if lit else Style.YELLOW, 2, 1.0))
		for c in ["font_color", "font_hover_color", "font_focus_color"]:
			b.add_theme_color_override(c, Style.INK if lit else Color("cfd1d5"))
		b.add_theme_color_override("font_pressed_color", Style.INK)
		b.add_theme_color_override("font_hover_pressed_color", Style.INK)
		b.add_theme_font_override("font", Style.font(Style.SANS, 600) if lit else Style.font(Style.DISPLAY, 600, Style.em(13, 0.08)))
		b.add_theme_font_size_override("font_size", 14 if lit else 13)


func _build_notice() -> void:
	_notice_live = app.has_game_to_resume()
	_notice = _button(_draw_notice, func() -> void:
		if app.has_game_to_resume():
			app.resume()
		elif app.updater.offered():
			app.updater.act()
		else:
			pages.open_scene("lan"))
	# A method, not a lambda: the connection goes when this menu does.
	app.updater.changed.connect(_on_update)


func _on_update() -> void:
	_repaint(_notice)


func _draw_notice(ci: Control, b: Button) -> void:
	var live := _notice_live
	var tag := "IN PROGRESS" if live else "LAN"
	var title := "RESUME" if live else "PLAY A FRIEND"
	var sub: String = app.resume_summary() if live else "One room code, no server"
	# A new version of the app, when there is one and no game waits: it is lit as a game to resume is.
	if not live and app.updater.offered():
		live = true
		var u: Updater = app.updater
		tag = "UPDATE"
		match u.state:
			Updater.State.AVAILABLE:
				title = "GET V" + u.version
				sub = "You have v%s · downloads and restarts" % Updater.current()
			Updater.State.DOWNLOADING:
				title = "UPDATING…"
				sub = "Downloading %d%%" % roundi(u.progress() * 100.0) if u.progress() >= 0.0 else "Downloading…"
			Updater.State.INSTALLED:
				title = "RESTART"
				sub = "v%s is in · press to start it" % u.version
			_:
				title = "UPDATE FAILED"
				sub = u.error.left(1).to_upper() + u.error.substr(1) + " · press to try again"
	if Style.light:
		Light.notice(ci, b, live, tag, title, sub, _hot(b))
		return
	var r := Rect2(Vector2.ZERO, b.size)
	ci.draw_rect(r, PANEL)
	var k := 0.0
	while k < r.size.x + r.size.y:
		ci.draw_line(Vector2(maxf(0, k - r.size.y), minf(r.size.y, k)), Vector2(minf(r.size.x, k), maxf(0, k - r.size.x)), Color(1, 1, 1, 0.03), 2.0)
		k += 9
	ci.draw_rect(r.grow(-1), Style.YELLOW if live or _hot(b) else Color("56595f"), false, 2.0)
	var tw := Style.text_width(tag, 11, Style.DISPLAY, 700, 0.14) + 20
	ci.draw_rect(Rect2(0, 0, tw, 19), Style.YELLOW if live else Color("c8202e"))
	Style.text(ci, Vector2(10, 9.5 + Style.baseline(11, Style.DISPLAY, 700)), tag, 11, Style.INK if live else Color.WHITE, Style.DISPLAY, 700, 0.14)
	Style.text(ci, Vector2(22, 42 + Style.baseline(24, Style.DISPLAY, 700)), title, 24, Color.WHITE, Style.DISPLAY, 700, 0.06)
	Style.text(ci, Vector2(22, 66 + Style.baseline(12, Style.MONO, 500)), sub, 12, DIM, Style.MONO, 500, 0.06)


func _build_cards() -> void:
	for i in app.MODES.size():
		var b := _button(func(ci: Control, btn: Button) -> void: _draw_card(ci, btn, i), func() -> void:
			if selected == i:
				app.start_mode(i)
			else:
				_select(i), Vector2(-2, -3))
		b.focus_entered.connect(func() -> void: _select(i))
		if app.MODES[i].has("short"):
			b.tooltip_text = app.MODES[i].name
		_cards.append(b)


func _card_left(i: int) -> float:
	return 70.0 - i * 34.0 + i * i * 9.0


## A slanted card whose corners are cut in by `cut`.
func _draw_face(ci: Control, w: float, h: float, cut: float, on: bool, hot: bool) -> void:
	_fill(ci, PackedVector2Array([Vector2(cut, 0), Vector2(w, 0), Vector2(w - cut, h), Vector2(0, h)]), Style.YELLOW if on else (FACE_HI if hot else FACE))
	var y := 0.0
	while y < h:
		var t := y / h
		ci.draw_line(Vector2(cut * (1 - t), y), Vector2(w - cut * t, y), Color(0, 0, 0, 0.035), 1.0)
		y += 4
	for ly: float in [8.0, h - 10.0]:
		var t := ly / h
		var x := maxf(18.0, cut * (1 - t))
		ci.draw_rect(Rect2(x, ly, minf(w - 18.0, w - cut * t) - x, 2), Color(0.078, 0.086, 0.102, 0.14))


func _draw_card(ci: Control, b: Button, i: int) -> void:
	var m: Dictionary = app.MODES[i]
	var on := selected == i
	var w := b.size.x
	var h := b.size.y
	if Style.light:
		if fitted and on:
			Light.strap(ci, w - 22, h / 2.0, 60.0 + i * 34.0 - i * i * 9.0)
		Light.card(ci, b, m.icon, str(m.get("short", m.name)).to_upper(), str(i + 1), on, _hot(b), not fitted)
		return
	if fitted:
		var cable := 60.0 + i * 34.0 - i * i * 9.0
		var col := Color(1, 0.871, 0, 0.7) if on else Color(1, 1, 1, 0.3)
		var y := h / 2.0 - 6
		while y < h / 2.0 + 7:
			ci.draw_rect(Rect2(w - 22, y, cable, 1), col)
			y += 4
	_draw_face(ci, w, h, w * 0.14, on, _hot(b))
	var compact := not fitted
	var icon := 28.0 if compact else 46.0
	var left := 28.0 if compact else 52.0
	var ink := Style.INK if on else CARD_INK
	Icons.line(ci, m.icon, Rect2(Vector2(left, (h - icon) / 2.0), Vector2(icon, icon)), ink, STROKE)
	var fs := 19 if compact else 28
	var name_x := left + (30.0 if compact else 54.0) + (10.0 if compact else 14.0)
	var label := str(m.get("short", m.name)).to_upper()
	Style.text(ci, Vector2(name_x, h / 2.0 + Style.baseline(fs, Style.DISPLAY, 700)), label, fs, ink, Style.DISPLAY, 700, 0.08)
	var key := str(i + 1)
	var kx := w - (24.0 if compact else 44.0) - Style.text_width(key, 12, Style.MONO, 600)
	if kx > name_x + Style.text_width(label, fs, Style.DISPLAY, 700, 0.08) + 8:
		Style.text(ci, Vector2(kx, h / 2.0 + Style.baseline(12, Style.MONO, 600)), key, 12, Style.INK if on else Color("6d7077"), Style.MONO, 600)


func _add_reel_card(i: int) -> void:
	var b := _art_button(func(ci: Control, btn: Button) -> void: _draw_item(ci, btn, i), func() -> void:
		if _dragged:
			return
		if _before == i and _item == i:
			_work()
		else:
			_pick(i), Vector2(-2, -3))
	b.focus_entered.connect(func() -> void: _pick(i))
	_reel_cards.append(b)
	_reel.add_child(b)


func _draw_item(ci: Control, b: Button, i: int) -> void:
	if i >= _items.size():
		return
	var it: Dictionary = _items[i]
	var on := i == _item
	var w := b.size.x
	var h := b.size.y
	var tall := h >= 90.0
	var cut := 40.0 if tall else (24.0 if h >= 70.0 else 22.0)
	if Style.light:
		_draw_light_item(ci, it, w, h, on, _hot(b))
		return
	_draw_face(ci, w, h, cut, on, _hot(b))
	var ink := Style.INK if on else CARD_INK
	var faint := Color(Style.INK, 0.75) if on else Color("5f6269")
	var icon := 46.0 if tall else 28.0
	var x := cut + (12.0 if tall else 10.0)
	_draw_lead(ci, it, Rect2(x, (h - icon) / 2.0, icon, icon), ink)
	x += icon + (14.0 if tall else 10.0)
	var x0 := x
	var right := w - cut - 8.0
	var value: String = it.value
	var stats: Array = it.get("stats", [])
	var fs := 28 if tall else 20
	var label := Style.fit(str(it.label).to_upper(), fs, right - x, Style.DISPLAY, 700, 0.08)
	var mid := h / 2.0
	var line := mid
	if tall and value != "":
		line -= 10.0
	elif not stats.is_empty():
		line -= 13.0
	Style.text(ci, Vector2(x, line + Style.baseline(fs, Style.DISPLAY, 700)), label, fs, ink, Style.DISPLAY, 700, 0.08)
	if tall:
		Style.text(ci, Vector2(x, mid + 18.0 + Style.baseline(14, Style.MONO, 600)), Style.fit(value, 14, right - x, Style.MONO, 600), 14, faint, Style.MONO, 600)
		return
	var room := right - x - Style.text_width(label, fs, Style.DISPLAY, 700, 0.08) - 12.0
	if value != "" and room > 24.0:
		var said := Style.fit(value, 13, room, Style.MONO, 600)
		Style.text(ci, Vector2(right - Style.text_width(said, 13, Style.MONO, 600), line + Style.baseline(13, Style.MONO, 600)), said, 13, faint, Style.MONO, 600)
	var wide := -13.0
	for s: Array in stats:
		wide += Style.text_width(s[0], 15, Style.MONO, 700) + 5.0 + Style.text_width(s[1], 11, Style.MONO, 500) + 13.0
	for s: Array in stats:
		var said: String = s[2] if wide > right - x0 else s[0]
		Style.text(ci, Vector2(x, mid + 14.0 + Style.baseline(15, Style.MONO, 700)), said, 15, ink, Style.MONO, 700)
		x += Style.text_width(said, 15, Style.MONO, 700) + 5.0
		Style.text(ci, Vector2(x, mid + 14.0 + Style.baseline(11, Style.MONO, 500)), s[1], 11, faint, Style.MONO, 500)
		x += Style.text_width(s[1], 11, Style.MONO, 500) + 13.0


## An item in the light theme: what the dark one shows, on paper, its name in Anybody and the rest in Outfit.
func _draw_light_item(ci: Control, it: Dictionary, w: float, h: float, on: bool, hot: bool) -> void:
	Light.item_face(ci, w, h, on, hot)
	var tall := h >= 90.0
	var ink := Light.INK
	var faint := Light.INK if on else Light.GRAPH
	var icon := 34.0 if tall else 26.0
	var x := 22.0
	if it.has("icon") or it.has("action") or it.has("color") or (it.has("skin") and it.skin.has("style")):
		_draw_lead(ci, it, Rect2(x, (h - icon) / 2.0, icon, icon), ink)
	else:
		var c := Vector2(x + icon / 2.0, h / 2.0)
		Light.disc(ci, c, 6, Light.INK if on else Color(0, 0, 0, 0))
		Light.ring(ci, c, 6, Light.INK if on else Color(0, 0, 0, 0.45), 2.0)
	x += icon + 14.0
	var right := w - 22.0
	var value: String = it.value
	var stats: Array = it.get("stats", [])
	var fs := 26 if tall else 20
	var label := Light.narrow_fit(str(it.label).to_upper(), fs, right - x)
	var mid := h / 2.0
	var line := mid
	if tall and value != "":
		line -= 10.0
	elif not stats.is_empty():
		line -= 13.0
	Light.narrow_text(ci, Vector2(x, line + fs * 0.36), label, fs, ink)
	if tall:
		Style.text(ci, Vector2(x, mid + 18.0 + Style.baseline(14)), Style.fit(value, 14, right - x), 14, faint)
		return
	var room := right - x - Light.narrow_width(label, fs) - 12.0
	if value != "" and room > 24.0:
		var said := Style.fit(value, 13, room)
		Style.text(ci, Vector2(right - Style.text_width(said, 13), line + Style.baseline(13)), said, 13, faint)
	for st: Array in stats:
		Style.text(ci, Vector2(x, mid + 14.0 + Style.baseline(13, Style.SANS, 700)), st[0], 13, ink, Style.SANS, 700)
		x += Style.text_width(st[0], 13, Style.SANS, 700) + 4.0
		Style.text(ci, Vector2(x, mid + 14.0 + Style.baseline(12)), st[1], 12, faint)
		x += Style.text_width(st[1], 12) + 12.0


## What a card starts with: an icon, the sign of an action, a colour, a few blocks of a skin, or just a dot.
func _draw_lead(ci: Control, it: Dictionary, r: Rect2, ink: Color) -> void:
	if it.has("icon"):
		Icons.line(ci, it.icon, r, ink, STROKE)
	elif it.has("action"):
		ci.draw_rect(r, InputDiagram.ACTION_COLORS[it.action])
		Icons.action(ci, it.action, r, Style.INK)
	elif it.has("color"):
		var chip := r.grow(-r.size.x * 0.22)
		ci.draw_rect(chip, it.color)
		ci.draw_rect(chip, Color(Style.INK, 0.35), false, 1.0)
	elif it.has("skin") and it.skin.has("style"):
		var k: Dictionary = it.skin
		var s := r.size.x / 3.0
		for c: Array in [[1, 0, 6], [0, 1, 6], [1, 1, 6], [2, 1, 6], [0, 0, 1], [2, 0, 4]]:
			Blocks.draw(ci, Rect2(r.position + Vector2(c[0], c[1] + 0.5) * s, Vector2(s, s)), c[2], k.style, k.colors, false, false, k.tex, k.src)
	else:
		ci.draw_rect(Rect2(r.get_center() - Vector2(5, 5), Vector2(10, 10)), Color(ink, 0.55))


func _measure_reel() -> void:
	var n := _items.size()
	var stats: bool = n > 0 and _items[0].has("stats")
	if fitted:
		_row = Vector2(340, 78.0 if stats else (100.0 if n <= FEW else 60.0))
		_row_gap = 12.0 if n <= FEW else 10.0
	else:
		_row = Vector2(_reel.size.x, 72.0 if stats else 56.0)
		_row_gap = 8.0
	# A list longer than its room ends on a card cut through its middle, so it plainly goes on: the room is cut down
	# to whole rows and half of the next.
	if fitted:
		var pitch := _row.y + _row_gap
		_reel.size.y = REEL_ROOM
		if n * pitch - _row_gap > REEL_ROOM:
			_reel.size.y = floorf((REEL_ROOM - _row.y / 2.0) / pitch) * pitch + _row.y / 2.0
	_scroll_max = maxf(0.0, n * (_row.y + _row_gap) - _row_gap - _reel.size.y)
	_scroll_to = clampf(_scroll_to, 0.0, _scroll_max)
	_scroll = clampf(_scroll, 0.0, _scroll_max)


## Scrolls to the selected item, or only until it is all in view when the mouse is what selected it: it stays under
## the pointer then, for the second click.
func _center_item(smooth: bool) -> void:
	var top := _item * (_row.y + _row_gap)
	# In whole rows, so the card at the bottom stays cut through its middle (_measure_reel), until the list's end.
	var want := roundf((top + _row.y / 2.0 - _reel.size.y / 2.0) / (_row.y + _row_gap)) * (_row.y + _row_gap)
	if smooth and Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT):
		want = clampf(_scroll_to, top + _row.y - _reel.size.y, top)
	_scroll_to = clampf(want, 0.0, _scroll_max)
	if not smooth or app.reduced_motion:
		_scroll = _scroll_to


func _place_reel() -> void:
	var n := _items.size()
	var pitch := _row.y + _row_gap
	var h := _reel.size.y
	var from := (maxf(0.0, (h - n * pitch + _row_gap) / 2.0) if fitted else 0.0) - _scroll
	var first := floorf(_scroll / pitch)
	for i in _reel_cards.size():
		var b := _reel_cards[i]
		if i >= n:
			b.visible = false
			continue
		var y := from + i * pitch
		var mid := y + _row.y / 2.0
		var a := 1.0
		if _scroll > 2.0:
			a = clampf(mid / FADE, 0.0, 1.0)
		# At the bottom the cut is what says there is more: only a card wholly past it is gone.
		if y >= h:
			a = 0.0
		var x := 0.0
		if fitted:
			var t := mid / h * 2.0 - 1.0
			x = 38.0 + 40.0 * minf(1.4, t * t)
		if _reel_t >= 0.0:
			var k := 1.0 - pow(1.0 - clampf((_reel_t - clampf(i - first, 0.0, 9.0) * 0.04) / 0.45, 0.0, 1.0), 3.0)
			x -= 60.0 * (1.0 - k)
			a *= k
		b.position = Vector2(x, y)
		b.size = _row
		b.modulate.a = a
		# The selected one stays even where it can't be seen: a hidden control can't have the focus.
		b.visible = a > 0.0 or i == _item
		b.mouse_filter = Control.MOUSE_FILTER_STOP if a > 0.2 else Control.MOUSE_FILTER_IGNORE


func _run_reel(dt: float) -> void:
	if _reel_t < 0.0 and _scroll == _scroll_to:
		return
	if _reel_t >= 0.0:
		_reel_t += dt
		if _reel_t > 0.85:
			_reel_t = -1.0
	_scroll = lerpf(_scroll, _scroll_to, 1.0 - exp(-dt / 0.08))
	if absf(_scroll - _scroll_to) < 0.1:
		_scroll = _scroll_to
	_place_reel()
	_aim_beneath()


## Scrolling is the mouse's, wherever it was left.
func _scroll_by(d: float) -> void:
	_set_rest(Vector2.INF)
	_scroll_to = clampf(_scroll_to + d, 0.0, _scroll_max)
	_aim_beneath()


## The cards have moved under the mouse, so it points at another one now: the nearest, where it is between two. While
## the keys are in charge it points at nothing.
func _aim_beneath() -> void:
	var at := _unturn(get_viewport().get_mouse_position())
	if _rest != Vector2.INF or _trying or not _over_reel(at) or get_viewport().gui_get_focus_owner() is LineEdit:
		return
	var card := _card_near((_reel.get_global_transform_with_canvas().affine_inverse() * at).y)
	if card != null:
		_hovered = card
		_aimed = card
		_frame_ref = INF


## The card in view nearest to `y` in the list.
func _card_near(y: float) -> Button:
	var best: Button = null
	var least := INF
	for b in _reel_cards:
		var d := absf(b.position.y + b.size.y / 2.0 - y)
		if b.visible and _in_view(b) and d < least:
			least = d
			best = b
	return best


func _in_view(b: Button) -> bool:
	return b.modulate.a > 0.2 or _reel_t >= 0.0


func _build_frame() -> void:
	_frame = _button(_draw_frame, _activate_frame)
	_deep_tilt.shader = TILT
	_face = _frame.get_child(0)
	_bv = SubViewport.new()
	_bv.transparent_bg = true
	_bv.disable_3d = true
	_bv.gui_disable_input = true
	_bart = Control.new()
	_bart.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_bart.draw.connect(_draw_boards_art)
	_bart.draw.connect(_refresh_boards)
	_bv.add_child(_bart)
	_deep = Control.new()
	_deep.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_deep.material = _deep_tilt
	_deep.draw.connect(_draw_deep)
	_deep.add_child(_bv)
	_frame.add_child(_deep)
	_words = Control.new()
	_words.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_frame.add_child(_words)
	_fx = Control.new()
	_fx.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_fx.draw.connect(_draw_fx)
	_frame.add_child(_fx)
	visibility_changed.connect(_sync_boards_view)
	for k in 2:
		var a := Attract.new(app)
		a.draw.connect(_refresh_boards)
		_bart.add_child(a)
		_boards.append(a)


func _board_rects() -> Array:
	var w := _frame.size.x
	var viewing := _viewing >= 0
	var duel: bool = app.MODES[selected].key == "versus" and not viewing
	if _page != "":
		duel = _view_kind() == "duel"
		if not _view_kind() in ["duel", "demo", "credit"]:
			return []
	elif viewing and not _view_has_board():
		return []
	var box := _boards_box()
	var gap := 40.0 if fitted else 18.0
	var vs_w := Style.text_width("VS", 44 if fitted else 28, Style.DISPLAY, 700, 0.06)
	var bh := box.size.y
	var bw := bh / 2.0
	if not fitted:
		bw = w * (0.36 if duel or viewing else 0.44)
		bh = bw * 2.0
		if bh > box.size.y:
			bh = box.size.y
			bw = bh / 2.0
	var cy := box.get_center().y
	if not duel and not viewing:
		return [Rect2((w - bw) / 2.0, cy - bh / 2.0, bw, bh)]
	var total := bw * 2 + vs_w + gap * 2
	var x := (w - total) / 2.0
	if viewing:
		return [Rect2(maxf(22.0 if fitted else 14.0, x), cy - bh / 2.0, bw, bh)]
	return [Rect2(x, cy - bh / 2.0, bw, bh), Rect2(x + bw + gap * 2 + vs_w, cy - bh / 2.0, bw, bh)]


func _draw_frame(ci: Control, b: Button) -> void:
	_text_at.clear()
	var hot := _hot(b)
	var w := b.size.x
	var h := b.size.y
	if Style.light:
		_tab_end = Light.frame(ci, w, h, _tab_name(), hot)
		Light.split_text(ci, Vector2(22, Light.mid(27, 22, Style.DISPLAY, 700)), _tab_name(), 22, Light.INK)
		if _page != "":
			_draw_page(ci, w, h)
		else:
			_draw_mode(ci, b)
		_draw_prompt(ci, w, h, hot)
		for t in _texts:
			t.settle()
		_place_tilt()
		return
	_prect(ci, Rect2(-11, -11, w + 22, h + 22), LINE, false, 2.0)
	_prect(ci, Rect2(w * 0.28, -16, w * 0.44, 6), LINE)
	var my := h / 2.0
	_fill(ci, PackedVector2Array([Vector2(-34, my - 12), Vector2(-22, my), Vector2(-34, my + 12)]), Style.YELLOW)
	_fill(ci, PackedVector2Array([Vector2(w + 34, my - 12), Vector2(w + 22, my), Vector2(w + 34, my + 12)]), Style.YELLOW)
	_prect(ci, Rect2(0, 0, w, h), Color("08090b"))
	var y := 0.0
	while y < h:
		_prect(ci, Rect2(0, y, w, 1), Color(1, 1, 1, 0.025))
		y += 3
	var x := 0.0
	while x < w:
		_prect(ci, Rect2(x, 0, 1, h), Color(0.588, 0.824, 1, 0.05))
		x += 58
	y = 0.0
	while y < h:
		_prect(ci, Rect2(0, y, w, 1), Color(0.588, 0.824, 1, 0.05))
		y += 58
	_prect(ci, Rect2(0.5, 0.5, w - 1, h - 1), Color("5a5d66") if hot else Color("2e3238"), false, 1.0)
	if _page != "":
		_draw_page(ci, w, h)
	else:
		_draw_mode(ci, b)
	_draw_prompt(ci, w, h, hot)
	for t in _texts:
		t.settle()
	_place_tilt()


func _draw_mode(ci: Control, b: Button) -> void:
	var w := b.size.x
	var m: Dictionary = app.MODES[selected]
	var viewing := _viewing >= 0
	if viewing:
		_draw_view(ci, b)
	var nfs := 30 if fitted else 22
	var hx := 22.0 if fitted else 14.0
	var hy := (16.0 if fitted else 12.0) + nfs * 0.85
	var nm := str(TILES[_viewing][0] if viewing else m.name).to_upper()
	var desc: String = _view.desc if viewing else m.sub
	if Style.light:
		# The tab carries the mode's name, and what it is goes beside it; over a preview its title is shown again.
		var lx := _tab_end + 22.0
		var ly := 27.0
		if viewing:
			_ptext(Vector2(lx, ly + Style.baseline(24, Style.DISPLAY, 700)), nm, 24, Color.WHITE, Style.DISPLAY, 700)
			lx += Style.text_width(nm, 24, Style.DISPLAY, 700) + 14.0
		var lines := Style.wrap(desc, 13, w - lx - 22.0)
		ly -= (mini(lines.size(), 2) - 1) * 9.0
		for line in lines.slice(0, 2):
			_ptext(Vector2(lx, ly + Style.baseline(13)), line, 13, Light.ASH, Style.SANS, 500)
			ly += 18.0
		return
	_ptext(Vector2(hx, hy), nm, nfs, Color("eceef0"), Style.DISPLAY, 700, 0.08)
	if fitted and not _wide_frame():
		var sy := hy + 4 + 11
		for line in Style.wrap(desc, 11, w - hx * 2, Style.MONO, 500, 0.04):
			_ptext(Vector2(hx, sy), line, 11, DIM, Style.MONO, 500, 0.04)
			sy += 15
	elif fitted:
		var sx := hx + Style.text_width(nm, nfs, Style.DISPLAY, 700, 0.08) + 14
		_ptext(Vector2(sx, hy), Style.fit(desc, 12, w - 22 - sx, Style.MONO, 500, 0.04), 12, DIM, Style.MONO, 500, 0.04)


## What a click on the frame would do.
func _prompt() -> String:
	if _page == "":
		return "CLICK TO OPEN" if _viewing >= 0 else "CLICK THE BOARD TO PLAY"
	if _trying:
		for e in InputMap.action_get_events("restart"):
			if not app.is_pad(e):
				return "ESC TO STOP · %s TO RESTART" % str(app.event_label(e)).to_upper()
		return "ESC TO STOP"
	if _can_try():
		return "ENTER OR CLICK TO TRY IT"
	return str(_items[_item].prompt).to_upper() if _item < _items.size() else ""


func _draw_prompt(ci: Control, w: float, h: float, hot: bool) -> void:
	var hint := _prompt()
	if hint == "":
		return
	if Style.light:
		var t := Light.sentence(hint)
		var tw := Style.text_width(t, 13, Style.SANS, 600) + 46.0
		var at := Vector2(w - (22.0 if fitted else 12.0) - tw, h - (19.0 if fitted else 16.0))
		Light.prompt(ci, at, hint, hot or _trying)
		_ptext(Vector2(at.x + 34, at.y + Style.baseline(13, Style.SANS, 600)), t, 13, Color.WHITE if hot or _trying else Color("d8d7d1"), Style.SANS, 600)
		return
	var fs := 12 if fitted else 10
	var hw := Style.text_width(hint, fs, Style.MONO, 600, 0.16)
	var px := w - (18.0 if fitted else 12.0) - hw
	if _page == "" and fitted and not _wide_frame():
		px = (w - hw - 20) / 2.0 + 20
	var py := h - (14.0 if fitted else 10.0) - 8
	_ptext(Vector2(px, py + Style.baseline(fs, Style.MONO, 600)), hint, fs, Style.YELLOW if hot or _trying else DIM, Style.MONO, 600, 0.16)
	_fill(ci, PackedVector2Array([Vector2(px - 20, py - 6), Vector2(px - 10, py), Vector2(px - 20, py + 6)]), Style.YELLOW)


func _centred(s: String, fs: int, w: float, family: int, weight: int, tracking: float) -> float:
	return (w - Style.text_width(s, fs, family, weight, tracking)) / 2.0


func _draw_page(ci: Control, w: float, h: float) -> void:
	if _item >= _items.size():
		return
	var it: Dictionary = _items[_item]
	if not _scene.plain and Style.light:
		var lx := _tab_end + 22.0
		var room := w - lx - 22.0
		var label := Style.fit(str(it.label).to_upper(), 24, room, Style.DISPLAY, 700)
		_ptext(Vector2(lx, 34.0), label, 24, Color.WHITE, Style.DISPLAY, 700)
		var y := 56.0
		for line in Style.wrap(it.hint, 13, room).slice(0, 2):
			_ptext(Vector2(lx, y), line, 13, Light.ASH, Style.SANS, 500)
			y += 18.0
	elif not _scene.plain:
		var fs := 30 if fitted else 22
		var wide := fitted and _wide_frame()
		var label := Style.fit(str(it.label).to_upper(), fs, w - 44, Style.DISPLAY, 700, 0.08)
		var y := (16.0 if fitted else 12.0) + fs * 0.85
		_ptext(Vector2(22.0 if wide else _centred(label, fs, w, Style.DISPLAY, 700, 0.08), y), label, fs, Color("eceef0"), Style.DISPLAY, 700, 0.08)
		y += 20.0
		for line in Style.wrap(it.hint, 12, w - 44 if wide else minf(430.0, w - 32), Style.MONO, 500, 0.04):
			_ptext(Vector2(22.0 if wide else _centred(line, 12, w, Style.MONO, 500, 0.04), y), line, 12, Color("a5a7ae"), Style.MONO, 500, 0.04)
			y += 16.0
	match _view_kind():
		"credit": _draw_credit(ci, it.view)
		"combo": _draw_combo(ci, it.view)
	var left := 26.0 if fitted else 14.0
	var small := 12 if fitted else 10
	if _scene.error != "":
		var lines := Style.wrap(_scene.error, 12, minf(w - left * 2.0 - 30.0, 440.0), Style.MONO, 600, 0.04)
		var tall := lines.size() * 17.0 + 13.0
		var r := Rect2(left - 8.0, h - 12.0 - tall, minf(w - left * 2.0 + 16.0, 476.0), tall)
		_prect(ci, r, Color("1d1213"))
		_prect(ci, Rect2(r.position, Vector2(4, tall)), Color("e5402f"))
		for i in lines.size():
			_ptext(r.position + Vector2(18, 20 + i * 17.0), lines[i], 12, Color("ff9d91"), Style.MONO, 600, 0.04)
	elif _tally != "":
		_ptext(Vector2(left, h - (22.0 if fitted else 18.0) + Style.baseline(small, Style.MONO, 600)), _tally, small, DIM, Style.MONO, 600, 0.06)


## Who made one of the parts, over a faint board.
func _draw_credit(ci: Control, v: Dictionary) -> void:
	var box := _boards_box()
	var w := minf(380.0, box.size.x * 0.86)
	var fs := 46 if fitted else 30
	var title := Style.wrap(str(v.title).to_upper(), fs, w, Style.DISPLAY, 700, 0.03)
	var text := Style.wrap(v.text, 15, w, Style.SANS, 500)
	var facts: Array = v.facts
	var tall := title.size() * fs * 0.95 + text.size() * 24.0 + facts.size() * 28.0 + 72.0
	var x := box.get_center().x - w / 2.0
	var y := box.get_center().y - tall / 2.0 + 12.0
	_ptext(Vector2(x, y), str(v.kicker).to_upper(), 12, Style.YELLOW, Style.MONO, 600, 0.16)
	y += 8.0
	for line in title:
		y += fs * 0.95
		_ptext(Vector2(x, y - fs * 0.1), line, fs, Color.WHITE, Style.DISPLAY, 700, 0.03)
	y += 14.0
	for line in text:
		y += 24.0
		_ptext(Vector2(x, y - 7.0), line, 15, Color("d6d8db"), Style.SANS, 500)
	y += 22.0
	_prect(ci, Rect2(x, y, w, 1), Color("3a3e45"))
	y += 16.0
	for f: Array in facts:
		_ptext(Vector2(x, y + 13.0), str(f[0]).to_upper(), 13, DIM, Style.DISPLAY, 600, 0.14)
		for line in Style.wrap(str(f[1]), 13, w - 110.0, Style.MONO, 600):
			_ptext(Vector2(x + 110.0, y + 13.0), line, 13, Color("eceae4"), Style.MONO, 600)
			y += 19.0
		y += 9.0


func _draw_combo(ci: Control, v: Dictionary) -> void:
	var table: PackedInt32Array = v.table
	var top: int = v.top
	var box := _boards_box()
	var n := table.size()
	var w := minf(560.0, box.size.x * 0.9)
	var bw := (w - 8.0 * (n - 1)) / n
	var tall := minf(380.0, box.size.y)
	var base := box.get_center().y + tall / 2.0 - 24.0
	for i in n:
		var x := box.get_center().x - w / 2.0 + i * (bw + 8.0)
		var h := maxf(3.0, (tall - 54.0) * table[i] / top)
		_prect(ci, Rect2(x, base - h, bw, h), Style.YELLOW if table[i] >= top else Color("5a5d66"))
		var sent := "+%d" % table[i] if table[i] > 0 else "0"
		_ptext(Vector2(x + _centred(sent, 18, bw, Style.DISPLAY, 700, 0.0), base - h - 8.0), sent, 18, Color("eceef0"), Style.DISPLAY, 700)
		var count := "%d+" % i if i == n - 1 else str(i)
		_ptext(Vector2(x + _centred(count, 12, bw, Style.MONO, 600, 0.0), base + 19.0), count, 12, DIM, Style.MONO, 600)


func _build_under() -> void:
	_start = _button(func(ci: Control, b: Button) -> void: _draw_go(ci, b, "START", "ENTER", app.MODES[selected].icon, false),
		func() -> void: app.start_mode(selected))
	_lan = _button(func(ci: Control, b: Button) -> void: _draw_go(ci, b, "LAN ROOM", "L", "lan", true), func() -> void: pages.open_scene("lan"))
	_under = Under.new(app)
	_stage.add_child(_under)


func _draw_go(ci: Control, b: Button, text: String, key: String, icon_name: String, alt: bool) -> void:
	if Style.light:
		Light.go(ci, b, text, key, icon_name, alt, _hot(b), not fitted)
		return
	var w := b.size.x
	Style.slab(ci, Rect2(Vector2.ZERO, b.size), 0.0 if alt else Style.CUT, Style.CUT if alt else 0.0, Style.YELLOW_HI if _hot(b) else Style.YELLOW, Style.YELLOW_LIP)
	var compact := not fitted
	var icon := 26.0 if compact else 34.0
	var fs := 18 if compact else 26
	var x := (16.0 if alt else 30.0) if compact else (30.0 if alt else 46.0)
	var cy := (b.size.y - Style.LIP) / 2.0
	Icons.line(ci, icon_name, Rect2(Vector2(x, cy - icon / 2.0), Vector2(icon, icon)), Style.INK, STROKE)
	x += icon + (10.0 if compact else 14.0)
	Style.text(ci, Vector2(x, cy + Style.baseline(fs, Style.DISPLAY, 700)), text, fs, Style.INK, Style.DISPLAY, 700, 0.1)
	if not compact:
		var kw := Style.text_width(key, 11, Style.MONO, 600) + 12
		var kx := w - (46.0 if alt else 30.0) - kw
		ci.draw_rect(Rect2(kx, cy - 9, kw, 18), Style.INK)
		Style.text(ci, Vector2(kx, cy + Style.baseline(11, Style.MONO, 600)), key, 11, Style.YELLOW, Style.MONO, 600, 0.0, HORIZONTAL_ALIGNMENT_CENTER, kw)


func _build_tiles() -> void:
	_tiles = _child(Control.new())
	for t: Array in TILES:
		var b := _button(func(ci: Control, btn: Button) -> void: _draw_tile(ci, btn, t), func() -> void: pages.open_scene(t[2]), Vector2(0, -4))
		_stage.remove_child(b)
		_tiles.add_child(b)
		_tile_nodes.append(b)


func _draw_tile(ci: Control, b: Button, t: Array) -> void:
	var on: bool = t[2] == _page
	if Style.light:
		Light.tile(ci, b, t[1], t[0], on, _hot(b))
		return
	var w := b.size.x
	var h := b.size.y
	var c := 14.0
	var pts := PackedVector2Array([Vector2(0, 0), Vector2(w - c, 0), Vector2(w, c), Vector2(w, h), Vector2(c, h), Vector2(0, h - c)])
	_fill(ci, pts, Style.YELLOW if on else (FACE_HI if _hot(b) else FACE))
	var y := 0.0
	while y < h:
		ci.draw_line(Vector2(maxf(0.0, y - (h - c)), y), Vector2(w - maxf(0.0, c - y), y), Color(0, 0, 0, 0.03), 1.0)
		y += 4
	ci.draw_polyline(pts + PackedVector2Array([pts[0]]), Color(0.078, 0.086, 0.102, 0.1), 2.0)
	var icon := 44.0
	var fs := 15
	var top := (h - icon - 10 - fs) / 2.0
	Icons.line(ci, t[1], Rect2(Vector2((w - icon) / 2.0, top), Vector2(icon, icon)), CARD_INK, STROKE)
	Style.text(ci, Vector2(0, top + icon + 10 + fs * 0.8), str(t[0]).to_upper(), fs, CARD_INK, Style.DISPLAY, 700, 0.1, HORIZONTAL_ALIGNMENT_CENTER, w)


func _view_kind() -> String:
	return _items[_item].view.kind if _item < _items.size() else ""


func _can_try() -> bool:
	return _view_kind() == "try" and _items[_item].view.board == "zen"


## Whether what the item shows is a control that lies on the frame, rather than part of the picture behind it.
func _on_frame() -> bool:
	return _view_node != null and _view_node.get_parent() == _frame


func _in_frame(f: Control) -> bool:
	return f != null and (f == _frame or _frame.is_ancestor_of(f))


## Puts what there is to the selected item in the frame and the bar.
func _show_item() -> void:
	var view: Dictionary = _items[_item].view
	_show_view(view)
	_put_bar()
	var stop := _frame in _centre_stops()
	_frame.focus_mode = Control.FOCUS_ALL if stop else Control.FOCUS_NONE
	_frame.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if stop else Control.CURSOR_ARROW
	_boards[0].skin = view.get("skin", {})
	_boards[0].queue_redraw()
	_deep.modulate.a = 0.16 if _view_kind() == "credit" else 1.0
	_place_boards()
	_apply_parallax()


func _put_bar() -> void:
	if _item < _items.size():
		_under.put(_page + "/" + str(_items[_item].id), _items[_item].control, _enter_act())


## Which of the selected item's acts Enter does, or -1 when it does none of them.
func _enter_act() -> int:
	var it: Dictionary = _items[_item]
	if it.control.type != "acts" or it.careful or it.inside:
		return -1
	var acts: Array = it.control.acts
	var at := acts.find_custom(func(act: Dictionary) -> bool: return not act.get("quiet", false))
	return -1 if at < 0 or acts[at].get("off", false) else at


## Shows `view`. Its node is only made again for another board or file, so that a board goes on while settings change.
func _show_view(view: Dictionary) -> void:
	var kind: String = view.kind
	var id := kind
	match kind:
		"try": id += ":" + str(view.board)
		"replay": id += ":" + str(view.file)
		"lesson": id += ":" + str(view.name)
		"map": id += ":fixed" if view.get("fixed", false) else ":draw"
	if id != _view_id:
		_drop_view()
		_view_id = id
		_view_node = _new_view(view)
	match kind:
		"map":
			(_view_node as Painter).load_map(view.map)
		"info":
			(_view_node as Notes).tell(view)
		"try":
			(_view_node as LiveBoard).hud = bool(view.get("hud", false))
			_view_node.queue_redraw()
		"devices":
			for d in _view_node.get_children():
				(d as InputDiagram).set_focus_action(view.action)
				(d as InputDiagram).queue_redraw()


func _new_view(view: Dictionary) -> Control:
	match str(view.kind):
		"map":
			var painter := Painter.new(app, view.map, view.get("fixed", false))
			painter.changed.connect(func(text: String) -> void: (_items[_item].view.write as Callable).call(text))
			painter.left.connect(func() -> void: _focus(_under.stops[0]))
			_frame.add_child(painter)
			return painter
		"info":
			var notes := Notes.new()
			_frame.add_child(notes)
			return notes
	var node: Control
	match str(view.kind):
		"try":
			node = LiveBoard.new(app, view.board)
		"replay":
			node = LiveBoard.new(app, "replay", view.text)
		"lesson":
			var lesson := Lesson.new(app)
			lesson.teach(view.name, view.sent)
			node = lesson
		"devices":
			node = Control.new()
			for pad: bool in [false, true]:
				var d := InputDiagram.new(pad)
				d.draw.connect(_refresh_boards)
				node.add_child(d)
		_:
			return null
	node.draw.connect(_refresh_boards)
	_bart.add_child(node)
	return node


func _drop_view() -> void:
	_trying = false
	if _view_node != null:
		_view_node.get_parent().remove_child(_view_node)
		_view_node.queue_free()
	_view_node = null
	_view_id = ""


func _place_view() -> void:
	if _view_node == null:
		return
	var pad := 20.0 if fitted else 10.0
	var r := _boards_box().grow_individual(-pad, 0, -pad, 0)
	if _view_kind() == "info":
		var w := minf(560.0, r.size.x)
		r = Rect2(r.get_center().x - w / 2.0, r.position.y, w, r.size.y)
	_view_node.position = r.position
	_view_node.size = r.size
	if _view_kind() != "devices":
		return
	# The keyboard over the controller, as wide as both fit.
	var shapes: Array[Vector2] = [InputDiagram.KB_SIZE, InputDiagram.PAD_SIZE]
	var tall := shapes[0].y / shapes[0].x + shapes[1].y / shapes[1].x
	var across := minf(minf(570.0, r.size.x), (r.size.y - 16.0) / tall)
	var y := (r.size.y - across * tall - 16.0) / 2.0
	for i in 2:
		var d := _view_node.get_child(i) as Control
		d.position = Vector2((r.size.x - across) / 2.0, y)
		d.size = Vector2(across, across * shapes[i].y / shapes[i].x)
		y += d.size.y + 16.0


func _start_trying() -> void:
	_aimed = null
	_frame.grab_focus()
	_trying = true
	(_view_node as LiveBoard).playing = true
	_face.queue_redraw()


func _stop_trying() -> void:
	if not _trying:
		return
	_trying = false
	(_view_node as LiveBoard).playing = false
	_face.queue_redraw()


## What a click on the frame does.
func _activate_frame() -> void:
	if _page == "":
		if _viewing >= 0:
			_tile_nodes[_viewing].pressed.emit()
		else:
			app.start_mode(selected)
	elif _can_try():
		if not _trying:
			_start_trying()
	elif _prompt() != "":
		_work()


## Selects an item of the page.
func _pick(i: int) -> void:
	if i == _item or i >= _items.size():
		return
	_stop_trying()
	if pages.capture_action != "":
		pages.capture("", pages.capture_kind)
	var was := _item
	_item = i
	pages.picked[_page] = _items[i].id
	_repaint(_reel_cards[was])
	_repaint(_reel_cards[i])
	_center_item(true)
	_place_reel()
	_place_pills()
	_show_item()
	if _scene.sweeps:
		sweep()
	else:
		app.play_cue("menu", 0)


## Works the selected item, for a second click on it or for Enter. The arrows already change a value, so with
## `by_key` the way leads into the frame first if there is anything to use there.
func _work(by_key := false) -> void:
	var it: Dictionary = _items[_item]
	var c: Dictionary = it.control
	match str(c.type):
		"acts":
			var at := _enter_act()
			if it.inside:
				_go_in()
			elif at >= 0:
				(c.acts[at].run as Callable).call()
		"text":
			_under.edit()
		"pick":
			if not (by_key and _go_in()):
				(c.pick as Callable).call((int(c.current) + 1) % int(c.labels.size()))
		"step":
			if not (by_key and _go_in()):
				_under.edit()
		_:
			if by_key:
				_go_in()


## Left and right on the selected item. Returns false when it has no value to change.
func _adjust(d: int, echo: bool) -> bool:
	var c: Dictionary = _items[_item].control
	match str(c.type):
		"pick":
			var to := clampi(int(c.current) + d, 0, int(c.labels.size()) - 1)
			if not echo and to != int(c.current):
				(c.pick as Callable).call(to)
			return true
		"step":
			if not echo:
				_under.hold(d, _reel_cards[_item])
			return true
	return false


func _build_badge() -> void:
	_badge = _child(Control.new())
	_badge.draw.connect(func() -> void:
		if Style.light:
			Light.badge(_badge, app, _badge.size)
			return
		var w := _badge.size.x
		var h := _badge.size.y
		var pts := PackedVector2Array([Vector2.ZERO, Vector2(w - 22, 0), Vector2(w, 22), Vector2(w, h), Vector2(0, h)])
		_fill(_badge, pts, PANEL)
		_badge.draw_polyline(pts + PackedVector2Array([pts[0]]), EDGE, 1.0)
		var av := Rect2(18, (h - 64) / 2.0, 64, 64)
		_badge.draw_rect(av, Color("0c0d0f"))
		_badge.draw_rect(av.grow(-0.5), Color("4a4d55"), false, 1.0)
		var cells := RiceltrisGame.piece_cells(6)
		for k in range(0, cells.size(), 2):
			app.draw_block(_badge, Rect2(av.position + Vector2(8 + cells[k] * 12, 20 + cells[k + 1] * 12), Vector2(12, 12)), 6)
		Style.text(_badge, Vector2(96, av.position.y + 14), "PLAYER", 10, DIM, Style.MONO, 500, 0.16)
		_badge.draw_rect(Rect2(96, av.position.y + 56, (w - 96 - 18) * 0.7, 3), Style.YELLOW))
	_name = LineEdit.new()
	_name.text = app.player_name()
	_name.max_length = 16
	_name.flat = true
	_name.add_theme_font_override("font", Style.font(Style.DISPLAY, 700, Style.em(28, 0.04)))
	_name.add_theme_font_size_override("font_size", 28)
	var plain := StyleBoxEmpty.new()
	_name.add_theme_stylebox_override("normal", plain)
	_style_name()
	_name.text_submitted.connect(func(_t: String) -> void: _name.release_focus())
	_name.focus_exited.connect(func() -> void:
		var t := _name.text.strip_edges()
		if t != "":
			app.set_setting("name", t)
		_name.text = app.player_name()
		_face.queue_redraw())
	_badge.add_child(_name)


func _style_name() -> void:
	var ink := Style.INK if Style.light else Style.YELLOW
	_name.add_theme_color_override("font_color", Color.BLACK if Style.light else Color.WHITE)
	_name.add_theme_color_override("caret_color", ink)
	_name.add_theme_color_override("selection_color", Color(Style.YELLOW, 0.4))
	var under := StyleBoxFlat.new()
	under.bg_color = Color(0, 0, 0, 0)
	under.border_color = ink
	under.border_width_bottom = 2
	_name.add_theme_stylebox_override("focus", under)


func _select(i: int) -> void:
	var first := not _picked
	_picked = true
	var changed: bool = i != selected or first
	var swept: bool = i != selected and not first
	selected = i
	pages.home_selected = i
	for b in _cards:
		_repaint(b)
	_repaint(_start)
	_pills.queue_redraw()
	if changed:
		var m: Dictionary = app.MODES[i]
		for k in 2:
			_boards[k].deal(7 if k == 0 and m.art == "cheese" else 0)
	_resize_frame(not first)
	if swept:
		sweep()
	_place_boards()


func _resize_frame(animate: bool) -> void:
	var want := _frame_width()
	if _fw_tween:
		_fw_tween.kill()
	if animate and fitted and not app.reduced_motion and want != _fw:
		_fw_tween = create_tween().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
		_fw_tween.tween_method(_set_frame_width, _fw, want, 0.5)
	else:
		_set_frame_width(want)


func _set_frame_width(v: float) -> void:
	_fw = v
	if fitted:
		_place_hug()
		_place_boards()


func _frame_width() -> float:
	if _page != "":
		return _scene.width
	return 740.0 if app.MODES[selected].key == "versus" or _viewing >= 0 else 380.0


func _place_hug() -> void:
	_frame.position.x = STAGE.x / 2.0 - _fw / 2.0
	_frame.size.x = _fw
	_frame.pivot_offset = _frame.size / 2.0
	for i in _cards.size():
		_cards[i].position.x = 410.0 - _fw / 2.0 + _card_left(i)
	_reel.position.x = 360.0 - _fw / 2.0
	_tiles.position.x = 822.0 + _fw / 2.0
	var uw := maxf(580.0, _fw - 100.0)
	var bw := (uw - 6.0) / 2.0
	_start.position = Vector2(STAGE.x / 2.0 - uw / 2.0, 734)
	_start.size = Vector2(bw, 76)
	_lan.position = Vector2(STAGE.x / 2.0 - uw / 2.0 + bw + 6.0, 734)
	_lan.size = Vector2(bw, 76)
	_repaint(_start)
	_repaint(_lan)
	# At once as wide as it will be: what fits on it is worked out from that.
	uw = maxf(580.0, _frame_width() - 100.0)
	_under.position = Vector2(STAGE.x / 2.0 - uw / 2.0, 734)
	_under.size = Vector2(uw, 76)


## Runs the light over the frame.
func sweep() -> void:
	if app.reduced_motion or (_fx_t >= 0.0 and _fx_t < 0.05):
		return
	_fx_t = 0.0
	app.play_cue("menu", 0)


func _place_boards() -> void:
	var rects := _board_rects()
	for k in 2:
		_boards[k].visible = k < rects.size() and not (k == 0 and _live != null)
		if k < rects.size():
			var r: Rect2 = rects[k]
			var room := 0.0
			if rects.size() == 1 and _viewing < 0:
				room = clampf(minf(r.position.x, _frame.size.x - r.end.x) - 14.0, 0.0, r.size.x * 0.45)
			_boards[k].side = room
			_boards[k].position = r.position - Vector2(room, 0)
			_boards[k].size = r.size + Vector2(room * 2.0, 0)
	if _live and not rects.is_empty():
		_live.position = (rects[0] as Rect2).position
		_live.size = (rects[0] as Rect2).size
	_place_view()
	for c: Control in [_deep, _words, _fx, _bart]:
		c.size = _frame.size
	var k := clampf(_frame.get_global_transform_with_canvas().get_scale().x, 0.5, 3.0)
	_bv.size = Vector2i((_frame.size * k).ceil()).max(Vector2i.ONE)
	_bart.scale = Vector2(k, k)
	_sync_boards_view()
	_bart.queue_redraw()
	_deep.queue_redraw()
	_face.queue_redraw()


func _sync_boards_view() -> void:
	if _bv == null:
		return
	var on := _viewing < 0 or _view_has_board()
	if _page != "":
		on = not _on_frame() and _view_kind() != "combo"
	on = on and is_visible_in_tree()
	_bart.visible = on
	if on:
		_refresh_boards()


## The part of the frame between its heading and what is written along its lower edge.
func _boards_box() -> Rect2:
	var top := 48.0
	var bottom := 54.0
	if _page != "":
		var plain: bool = _scene.plain
		if fitted:
			top = 60.0 if plain else (84.0 if _wide_frame() else 112.0)
			bottom = 64.0
		else:
			top = 24.0 if plain else 92.0
			bottom = 36.0
	elif fitted:
		top = 64.0 if _wide_frame() else 92.0
		bottom = 58.0
	return Rect2(0, top, _frame.size.x, maxf(40.0, _frame.size.y - top - bottom))


## Renders the boards behind the frame once more. Between changes the last picture is kept.
func _refresh_boards() -> void:
	_bv.render_target_update_mode = SubViewport.UPDATE_ONCE


func _prect(ci: CanvasItem, r: Rect2, col: Color, filled := true, width := 1.0) -> void:
	if filled:
		ci.draw_rect(r, col)
	else:
		ci.draw_polyline(PackedVector2Array([r.position, Vector2(r.end.x, r.position.y), r.end, Vector2(r.position.x, r.end.y), r.position]),
			col, width)


func _ptext(pos: Vector2, text: String, fs: int, col: Color, family: int, weight: int, tracking := 0.0) -> void:
	if _text_at.size() == _texts.size():
		_texts.append(DrawLayer.under(_words))
	_texts[_text_at.size()].put(Style.text, [Vector2.ZERO, text, fs, col, family, weight, tracking])
	_text_at.append(pos)


## Moves the boards behind the frame the other way, and the lines of text on the frame to where they start. The frame
## turns with all of it on its plane (_apply_parallax).
func _place_tilt() -> void:
	# They show only through the frame's window.
	_tell(_deep_tilt, "window", _window(_frame, Rect2(Vector2(2, 2), _frame.size - Vector2(4, 4))))
	_tell(_deep_tilt, "far_shift", (FAR_Z - FRAME_Z) * _par * SHIFT)
	for i in _text_at.size():
		# Placing them where they are already would still have the whole window drawn again.
		if _texts[i].position != _text_at[i]:
			_texts[i].position = _text_at[i]


## The names under the boards, as [board, name, whether it is the opponent's].
func _board_tags(rects: Array) -> Array:
	var me: String = app.player_name().to_upper()
	if rects.size() == 2:
		return [[rects[0], me, false], [rects[1], "FRIEND" if _page != "" else "COLD CLEAR", true]]
	if rects.size() == 1 and _viewing >= 0:
		return [[rects[0], _view_tag(), _viewing == 6]]
	return []


func _draw_boards_art() -> void:
	var rects := _board_rects()
	if Style.light:
		for r: Rect2 in rects:
			Light.slot(_bart, r)
		if rects.size() == 2:
			Light.versus(_bart, ((rects[0] as Rect2).get_center() + (rects[1] as Rect2).get_center()) / 2.0, fitted)
		for t: Array in _board_tags(rects):
			Light.board_tag(_bart, t[0], t[1], t[2])
		return
	for r: Rect2 in rects:
		_bart.draw_rect(r, Color(0, 0, 0, 0.5))
		_bart.draw_rect(r.grow(0.5), Color("33373e"), false, 1.0)
	if rects.size() == 2:
		var a: Rect2 = rects[0]
		var b: Rect2 = rects[1]
		var vfs := 44 if fitted else 28
		Style.text(_bart, Vector2((a.end.x + b.position.x) / 2.0 - 60, a.get_center().y + Style.baseline(vfs, Style.DISPLAY, 700)), "VS", vfs, Style.YELLOW,
			Style.DISPLAY, 700, 0.06, HORIZONTAL_ALIGNMENT_CENTER, 120)
	for t: Array in _board_tags(rects):
		var r: Rect2 = t[0]
		var label: String = t[1]
		var tw := Style.text_width(label, 12, Style.DISPLAY, 700, 0.14) + 20
		_bart.draw_rect(Rect2(r.position.x - 1, r.end.y + 6, tw, 20), Style.YELLOW if t[2] else Color("eceae4"))
		Style.text(_bart, Vector2(r.position.x + 9, r.end.y + 16 + Style.baseline(12, Style.DISPLAY, 700)), label, 12, Style.INK, Style.DISPLAY, 700, 0.14)


func _draw_deep() -> void:
	if not _bart.visible:
		return
	var s := _deep.size
	if s.x <= 0 or s.y <= 0:
		return
	var n := 6
	var uvs := PackedVector2Array()
	var pts := PackedVector2Array()
	var tris := PackedInt32Array()
	for j in n + 1:
		for i in n + 1:
			uvs.append(Vector2(i, j) / n)
			pts.append(uvs[-1] * s)
			if i < n and j < n:
				var a := j * (n + 1) + i
				var b := a + n + 1
				tris.append_array([b, a, a + 1, a + 1, b + 1, b])
	RenderingServer.canvas_item_add_triangle_array(_deep.get_canvas_item(), tris, pts, PackedColorArray([Color.WHITE]), uvs,
		PackedInt32Array(), PackedFloat32Array(), _bv.get_texture().get_rid())


func focus_name() -> void:
	_name.grab_focus()
	_name.select_all()


## Back to the button last used here, or the selected mode.
func focus_spot() -> void:
	var spot: int = pages.home_spot
	if spot >= 0 and spot < _hoverables.size() and not (_hoverables[spot] in _cards) and _hoverables[spot].is_visible_in_tree():
		_hoverables[spot].grab_focus()
		return
	_cards[selected].grab_focus()
	var wrap := get_parent() as ScrollContainer
	if wrap and not fitted:
		wrap.set_deferred("scroll_vertical", 0)


func handle_key(e: InputEventKey) -> bool:
	if _page != "" or _name.has_focus():
		return false
	match e.physical_keycode:
		KEY_ENTER, KEY_KP_ENTER:
			var f := get_viewport().gui_get_focus_owner()
			if f == null or f in _cards or f == _frame:
				app.start_mode(selected)
				return true
		KEY_L:
			pages.open_scene("lan")
			return true
		KEY_1, KEY_2, KEY_3, KEY_4, KEY_5, KEY_6, KEY_7, KEY_8, KEY_9:
			var n: int = e.physical_keycode - KEY_1
			if n < _cards.size():
				_focus(_cards[n])
				return true
	return false


func _layout() -> void:
	# The window is the scroll container around this: this one's own height follows from the layout.
	var win := (get_parent() as Control).size
	if size.x <= 0 or win.x <= 0:
		return
	var page := _page != ""
	var was := fitted
	fitted = win.x >= 900 and win.x / maxf(1.0, win.y) >= 1.15
	if was != fitted:
		_under.clear()
	_under.small = not fitted
	for c: Control in [_start, _lan, _bag] + _cards:
		c.visible = not page
	for c: Control in [_reel, _under, _back]:
		c.visible = page
	for c: Control in [_tiles, _notice, _badge, _foot]:
		c.visible = fitted or not page
	if fitted:
		_layout_fitted()
		var s := minf(win.x / STAGE.x, win.y / STAGE.y)
		_stage.size = STAGE
		_stage.scale = Vector2(s, s)
		_stage.position = ((win - STAGE * s) / 2.0).floor()
		custom_minimum_size.y = 0
	else:
		var w := minf(size.x, win.x)
		var total := _layout_page(w, win.y) if page else _layout_stacked(w)
		_stage.scale = Vector2.ONE
		_stage.position = Vector2.ZERO
		_stage.size = Vector2(w, total)
		custom_minimum_size.y = total if total > win.y else 0.0
		_par = Vector2.ZERO
		_par_v = Vector2.ZERO
	for l in [_deco, _side, _mid, _hud, _ring]:
		(l as Control).size = _stage.size
	if page:
		_measure_reel()
		_center_item(false)
		_place_reel()
		_put_bar()
	_apply_parallax()
	_place_boards()
	queue_redraw()
	_stage.queue_redraw()
	for c in [_stage] + _stage.find_children("*", "Control", true, false):
		(c as CanvasItem).queue_redraw()


func _layout_fitted() -> void:
	_brand.position = Vector2(44, 30)
	_brand.size = Vector2(_brand_width(), 52)
	var qx := 44 + _brand_width() + 34
	for i in _quick.size():
		_quick[i].position = Vector2(qx + i * 66, 30)
		_quick[i].size = Vector2(52, 52)
	_pills.position = Vector2(520, 34)
	_pills.size = Vector2(560, 40)
	if _page == "":
		_pills.size.y = _pills_height()
	_place_pills()
	_notice.position = Vector2(STAGE.x - 46 - 360, 32)
	_notice.size = Vector2(360, 94)
	for i in _cards.size():
		_cards[i].position.y = 140 + i * 112
		_cards[i].size = Vector2(290, 100)
	_reel.position.y = 140
	_reel.size = Vector2(460, REEL_ROOM)
	_frame.position.y = FRAME.position.y
	_frame.size.y = FRAME.size.y
	_tiles.position.y = 140
	_tiles.size = Vector2(340, 560)
	_place_hug()
	for i in _tile_nodes.size():
		var r := i >> 1
		var c := i & 1
		_tile_nodes[i].position = Vector2(c * 152 + 44 - (r - 1.5) * (r - 1.5) * 19.5, r * 145)
		_tile_nodes[i].size = Vector2(140, 124)
	_badge.size = Vector2(380, 94)
	_badge.position = Vector2(44, STAGE.y - 50 - 94)
	_place_name()
	_foot.position = Vector2(46, STAGE.y - 18 - 18)
	_foot.size = Vector2(400, 18)


## A page in a narrow window: what the item shows on top, the bar along the bottom, and the list in what is left.
func _layout_page(w: float, h: float) -> float:
	var total := maxf(h, 620.0)
	_brand.position = Vector2(16, 18)
	_brand.size = Vector2(_brand_width(), 40)
	for i in _quick.size():
		_quick[i].size = Vector2(40, 40)
		_quick[i].position = Vector2(w - 16 - (_quick.size() - i) * 46 + 6, 18)
	_pills.position = Vector2(16, 72)
	_pills.size = Vector2(w - 32, 40)
	_place_pills()
	_frame.position = Vector2(28, 138)
	_frame.size = Vector2(w - 56, floorf(total * 0.44))
	_frame.pivot_offset = _frame.size / 2.0
	_under.position = Vector2(14, total - 14 - 58)
	_under.size = Vector2(w - 28, 58)
	var top := _frame.position.y + _frame.size.y + 26.0
	_reel.position = Vector2(16, top)
	_reel.size = Vector2(w - 32, _under.position.y - 12.0 - top)
	return total


func _layout_stacked(w: float) -> float:
	var inner := w - 32
	var y := 18.0
	_brand.position = Vector2(16, y)
	_brand.size = Vector2(_brand_width(), 40)
	for i in _quick.size():
		_quick[i].size = Vector2(40, 40)
		_quick[i].position = Vector2(w - 16 - (_quick.size() - i) * 46 + 6, y)
	y += 40 + 18 + 14 + 12
	var fw := w - 28
	_frame.position = Vector2(14, y)
	_frame.size = Vector2(fw - 28, (fw - 28) * 1.25)
	_frame.position.x = (w - _frame.size.x) / 2.0
	y += _frame.size.y + 22 + 4 + 18
	var bw := (fw - 6) / 2.0
	_start.position = Vector2(14, y)
	_start.size = Vector2(bw, 58)
	_lan.position = Vector2(14 + bw + 6, y)
	_lan.size = Vector2(bw, 58)
	y += 58 + 18
	var cw := (inner - 10) / 2.0
	for i in _cards.size():
		_cards[i].position = Vector2(16 + (i % 2) * (cw + 10), y + int(i / 2) * 76)
		_cards[i].size = Vector2(cw, 66)
	y += 3 * 76 - 10 + 18
	_pills.position = Vector2(16, y)
	_pills.size = Vector2(inner, 40)
	_pills.size.y = _pills_height()
	_place_bag()
	y += _pills.size.y + 18
	var cols := 2 if w < 560 else 4
	var th := 92.0 if w < 560 else 116.0
	var tw := minf(inner, 740)
	var tcw := (tw - 10 * (cols - 1)) / cols
	_tiles.position = Vector2((w - tw) / 2.0, y)
	_tiles.size = Vector2(tw, 0)
	for i in _tile_nodes.size():
		_tile_nodes[i].position = Vector2((i % cols) * (tcw + 10), int(i / cols) * (th + 10))
		_tile_nodes[i].size = Vector2(tcw, th)
	y += (8.0 / cols) * (th + 10) - 10 + 18
	var nw := minf(inner, 380)
	_notice.position = Vector2((w - nw) / 2.0, y)
	_notice.size = Vector2(nw, 94)
	y += 94 + 18
	_badge.size = Vector2(nw, 94)
	_badge.position = Vector2((w - nw) / 2.0, y)
	_place_name()
	y += 94 + 18
	_foot.position = Vector2((w - 330) / 2.0, y)
	_foot.size = Vector2(330, 18)
	return y + 18 + 40


func _place_bag() -> void:
	for p in _pill_rects():
		if p[1] == "BAG":
			var r: Rect2 = p[0]
			var bs := _bag.get_combined_minimum_size()
			_bag.size = bs
			_bag.position = Vector2(r.position.x + 12 + Style.text_width("BAG", 11, Style.MONO, 600, 0.16) + 10, r.get_center().y - bs.y / 2.0)


func _place_name() -> void:
	var h := _name.get_combined_minimum_size().y
	_name.size = Vector2(_badge.size.x - 96 - 18, h)
	_name.position = Vector2(96, (_badge.size.y - 64) / 2.0 + 37 - h / 2.0)


func _enter() -> void:
	if app.reduced_motion or not fitted:
		return
	var fade := func(node: Control, delay: float, dur: float, from: Vector2) -> void:
		node.modulate.a = 0.0
		var target := node.position
		node.position = target + from
		var t := create_tween().set_parallel().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
		t.tween_property(node, "modulate:a", 1.0, dur).set_delay(delay)
		t.tween_property(node, "position", target, dur).set_delay(delay)
	for i in _cards.size():
		fade.call(_cards[i], 0.18 + i * 0.05, 0.45, Vector2(-60, 0))
	for i in _tile_nodes.size():
		fade.call(_tile_nodes[i], 0.22 + (i >> 1) * 0.06, 0.45, Vector2(40, 30))
	for n in [_start, _lan, _pills, _notice, _badge]:
		fade.call(n, 0.3, 0.4, Vector2.ZERO)
	_frame.modulate.a = 0.0
	_frame.pivot_offset = _frame.size / 2.0
	_frame.scale = Vector2(0.94, 0.94)
	var t := create_tween().set_parallel().set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
	t.tween_property(_frame, "modulate:a", 1.0, 0.5)
	t.tween_property(_frame, "scale", Vector2.ONE, 0.5)


func _input(e: InputEvent) -> void:
	if not is_visible_in_tree() or pages.search_open() or pages.capture_action != "":
		return
	var taken := false
	if e is InputEventMouse and not _unturning:
		# The controls find what is under the mouse where the menu is laid out flat, so where it is turned they are
		# sent the point there that is drawn under it instead.
		var mouse := e as InputEventMouse
		_raw_mouse = mouse.position
		var at := _unturn(mouse.position)
		if at != mouse.position:
			var flat := mouse.duplicate() as InputEventMouse
			flat.position = at
			flat.global_position = at
			_unturning = true
			get_viewport().push_input(flat, true)
			_unturning = false
			if is_inside_tree():
				get_viewport().set_input_as_handled()
			return
	if e is InputEventMouse:
		taken = _mouse_input(e as InputEventMouse)
	elif e is InputEventPanGesture:
		var at := _unturn((e as InputEventPanGesture).position)
		taken = true
		if _over_volume(at):
			app.volume.turn(e)
		elif not _over_reel(at):
			taken = false
		else:
			_scroll_by((e as InputEventPanGesture).delta.y * 14.0)
	elif _trying:
		taken = _try_input(e)
	else:
		taken = _key_input(e, get_viewport().gui_get_focus_owner())
	if taken and is_inside_tree():
		get_viewport().set_input_as_handled()


func _has(c: Control, at: Vector2) -> bool:
	return Rect2(Vector2.ZERO, c.size).has_point(c.get_global_transform_with_canvas().affine_inverse() * at)


func _over_reel(at: Vector2) -> bool:
	return _page != "" and _scroll_max > 0.0 and _has(_reel, at)


func _mouse_input(e: InputEventMouse) -> bool:
	if e is InputEventMouseMotion:
		if _drag_y == INF:
			_point_at(e as InputEventMouseMotion)
			return false
		var d := (e.position.y - _drag_y) / maxf(0.01, _reel.get_global_transform_with_canvas().get_scale().y)
		if absf(d) > NUDGE:
			_dragged = true
		if _dragged:
			_scroll_to = clampf(_drag_scroll - d, 0.0, _scroll_max)
			_scroll = _scroll_to
			_place_reel()
			_aim_beneath()
		return false
	var b := e as InputEventMouseButton
	if b == null:
		return false
	if Volume.is_scroll(b) and _over_volume(b.position):
		app.volume.turn(b)
		return true
	if b.pressed and b.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN] and _over_reel(b.position):
		_scroll_by((_row.y + _row_gap) * (-1.0 if b.button_index == MOUSE_BUTTON_WHEEL_UP else 1.0))
		return true
	if b.button_index != MOUSE_BUTTON_LEFT:
		return false
	_drag_y = INF
	if b.pressed:
		var finger := b.device == InputEvent.DEVICE_ID_EMULATION
		_opens = finger and not _slider.visible
		_tapped = finger and _over_volume(b.position)
		_before = _item
		_dragged = false
		if _over_reel(b.position) and not _over_volume(b.position):
			_drag_y = b.position.y
			_drag_scroll = _scroll
		if _trying and not _has(_frame, b.position):
			_stop_trying()
	return false


## What the mouse moves onto is current, once it has really moved.
func _point_at(e: InputEventMouseMotion) -> void:
	if _rest != Vector2.INF and _raw_mouse.distance_to(_rest) < NUDGE:
		return
	_set_rest(Vector2.INF)
	if _trying or e.button_mask != 0 or get_viewport().gui_get_focus_owner() is LineEdit:
		return
	var over := _hover_at(e.position)
	if over == null or over == _hovered:
		return
	_hovered = over
	_frame_ref = INF
	if _is_item(over):
		_aimed = over as Button
	else:
		_aimed = null
		over.grab_focus()


func _hover_at(at: Vector2) -> Control:
	if _over_volume(at):
		return _loud
	for b in _cards if _page == "" else _reel_cards:
		if b.is_visible_in_tree() and b.mouse_filter == Control.MOUSE_FILTER_STOP and _has(b, at):
			return b
	var zones := _zones()
	for z: String in zones:
		for c: Control in zones[z]:
			if c is Button and z != "list" and _has(c, at):
				return c
	return null


## While a board is played it has the keys, all but the one that leaves it.
func _try_input(e: InputEvent) -> bool:
	if e.is_action_pressed("menu"):
		return step_back()
	var key := e as InputEventKey
	if key != null and key.pressed and key.physical_keycode == KEY_TAB \
			and not app.ACTION_ORDER.any(func(a: String) -> bool: return e.is_action(a)):
		_stop_trying()
		_tab(-1 if key.shift_pressed else 1)
		return true
	if (_view_node as LiveBoard).key(e):
		return true
	return ["ui_left", "ui_right", "ui_up", "ui_down", "ui_accept", "ui_cancel"].any(func(a: String) -> bool: return e.is_action(a))


## Whether the controllers move about in here: not while the try board has them.
func steering() -> bool:
	return not _trying and is_visible_in_tree()


## A direction of a controller, `again` while it is held.
func steer(way: Vector2, again: bool) -> void:
	var f := get_viewport().gui_get_focus_owner()
	if f is Painter:
		(f as Painter).step(Vector2i(way))
	else:
		_move(way, again)


func _key_input(e: InputEvent, f: Control) -> bool:
	var key := e as InputEventKey
	var typing := f is LineEdit
	if key != null and key.pressed:
		if key.ctrl_pressed or key.alt_pressed or key.meta_pressed:
			return false
		if key.physical_keycode == KEY_TAB:
			_tab(-1 if key.shift_pressed else 1)
			return true
	# Those of a controller come in through steer().
	if app.is_pad(e) and ARROWS.keys().any(func(a: String) -> bool: return e.is_action(a)):
		return true
	if f is Painter:
		return false
	for action: String in ARROWS:
		if e.is_action_pressed(action, true):
			var dir: Vector2 = ARROWS[action]
			# A line of text has no up or down of its own.
			if typing and key != null and dir.x != 0:
				return false
			_move(dir, e.is_echo())
			return true
	if typing:
		return _in_frame(f) and e.is_action_pressed("ui_cancel") and step_back()
	if _page == "":
		return false
	if f is Stepper and _aimed == null and e.is_action_pressed("ui_accept"):
		_under.edit()
		return true
	var card := _aimed if _aimed != null else f
	if e.is_action("ui_accept") and (card == null or card == _frame or _is_item(card)):
		if e.is_action_pressed("ui_accept"):
			_press(card)
		return true
	if key == null or not key.pressed or key.echo or key.unicode <= 32 or _items[_item].control.type != "step":
		return false
	# A digit starts typing the exact value.
	var typed := char(key.unicode)
	if not typed in "0123456789.":
		return false
	_under.edit(typed)
	return true


## Enter on the frame or a card: the same as a click there, except that the selected card leads into the frame first.
func _press(c: Control) -> void:
	var at := _reel_cards.find(c)
	if c == _frame:
		_activate_frame()
	elif at < 0 or at == _item:
		_work(true)
	else:
		_pick(at)
		_focus_card()


func _gap(lo: float, hi: float, v: float) -> float:
	return lo - v if v < lo else (v - hi if v > hi else 0.0)


## What there is to focus, zone by zone, in the order of Tab. The list is one stop, the selected card; the frame is one
## where a click on it does something, unless it has controls of its own in it.
func _zones() -> Dictionary:
	var top: Array = [_brand] + _quick.slice(0, 3) + [_slider] + _quick.slice(3) + [_back] + _bag.get_child(0).get_children() + [_notice]
	var bar: Array = _under.stops if _page != "" else [_start, _lan]
	var out := {"top": top, "list": [_card()], "centre": _centre_stops(), "bar": bar, "tiles": _tile_nodes, "badge": [_name]}
	for z: String in out:
		var stops: Array = []
		for c: Control in out[z]:
			if c.focus_mode != Control.FOCUS_NONE and c.is_visible_in_tree():
				stops.append(c)
		out[z] = stops
	return out


## Asked of the parent, because an array of buttons complains when it is searched for anything else.
func _is_item(c: Control) -> bool:
	return c != null and c.get_parent() == _reel


func _card() -> Control:
	return _reel_cards[_item] if _page != "" else _cards[selected]


func _centre_stops() -> Array:
	if _page == "":
		return [_frame]
	if _view_node is Notes:
		return (_view_node as Notes).places()
	if _view_node is Painter:
		return [] if (_view_node as Painter).fixed else [_view_node]
	return [_frame] if _can_try() or _prompt() != "" else []


## The control that is current: the card the mouse is on, or what has the focus. A value with a field in it is one.
func _current() -> Control:
	if _aimed != null:
		return _aimed
	var f := get_viewport().gui_get_focus_owner()
	return f.get_parent() as Control if f != null and f.get_parent() is Stepper else f


## Gives `c` the focus by key. The mouse has to move again before it counts.
func _focus(c: Control) -> void:
	_hovered = null
	_aimed = null
	_frame_ref = INF
	_set_rest(get_viewport().get_mouse_position())
	c.grab_focus()
	if c is LineEdit:
		(c as LineEdit).edit()


func _focus_card() -> void:
	if _page != "" and _items.is_empty():
		return
	if _page != "":
		_center_item(true)
	_focus(_card())


func _tab(d: int) -> void:
	var zones := _zones()
	var all: Array = []
	for z: String in zones:
		all.append_array(zones[z])
	var at := all.find(_current())
	if at < 0:
		at = all.find(_card())
	if not all.is_empty():
		_focus(all[posmod(at + d, all.size())])


## Into the frame, to the first thing there is to use. False where there is none. `lane` is the height it is entered at
## from the side, to leave it at on the other.
func _go_in(lane := INF) -> bool:
	if _page != "" and _can_try():
		_start_trying()
		return true
	var stops := _centre_stops()
	if stops.is_empty():
		return false
	_focus(stops[0])
	if stops[0] == _frame:
		_frame_ref = lane
	return true


func _step_card(d: int, from := -1) -> void:
	if _page == "":
		_focus(_cards[posmod(selected + d, _cards.size())])
		return
	_pick(posmod((from if from >= 0 else _item) + d, _items.size()))
	_focus_card()


## The nearest of `places`, each [rect, control], from `from` in `dir`; with `row`, only those level with it.
func _nearest(places: Array, from: Rect2, dir: Vector2, row: bool) -> Control:
	var c := from.get_center()
	var edge := from.end if dir.x + dir.y > 0 else from.position
	var best: Control = null
	var least := INF
	for p: Array in places:
		var r: Rect2 = p[0]
		if (r.get_center() - edge).dot(dir) <= 0.0:
			continue
		var along := _gap(r.position.x, r.end.x, c.x) if dir.x != 0 else _gap(r.position.y, r.end.y, c.y)
		var aside := _gap(r.position.y, r.end.y, c.y) if dir.x != 0 else _gap(r.position.x, r.end.x, c.x)
		if row and aside > 0.0:
			continue
		var score := along + 2.5 * aside
		if score < least:
			least = score
			best = p[1]
	return best


## An arrow. Over what is in the zone first, then to what is left to read of it, then to the nearest place elsewhere.
func _move(dir: Vector2, echo := false) -> void:
	var zones := _zones()
	var cur := _current()
	var zone := "list"
	for z: String in zones:
		if cur in (zones[z] as Array):
			zone = z
	if zone == "list":
		# The card that is pointed at may not be the one that is selected, and the arrows go on from there.
		var at := _reel_cards.find(_aimed) if _aimed != null else -1
		if dir.x == 0:
			_step_card(int(dir.y), at)
			return
		if at >= 0 and at != _item:
			_pick(at)
			_focus_card()
			return
		cur = _card()
		if _page != "" and _adjust(int(dir.x), echo):
			return
		# In a narrow window the frame is over the list, not beside it.
		if not fitted and dir.x > 0 and _go_in():
			return
	elif dir.x != 0 and cur is Stepper:
		if not echo:
			_under.hold(int(dir.x), cur)
		return
	elif cur == _slider:
		if dir.y != 0:
			app.volume.step(-int(dir.y))
			return
		cur = _loud
	var from := _stage_rect(cur)
	if cur == _frame and dir.x != 0 and _frame_ref != INF:
		from = Rect2(from.position.x, _frame_ref, from.size.x, 0)
	var near: Array = []
	for c: Control in zones[zone]:
		if c != cur:
			near.append([_stage_rect(c), c])
	var here := _nearest(near, from, dir, dir.x != 0)
	if here != null:
		_focus(here)
		return
	if dir.x == 0 and zone == "centre" and _view_node is Notes and (_view_node as Notes).scroll_by(dir.y * 80.0):
		return
	_cross(zones, zone, from, dir)


## To the nearest place outside `zone`. The list and the frame are entered as a whole, wherever in them is nearest.
func _cross(zones: Dictionary, zone: String, from: Rect2, dir: Vector2) -> void:
	var places: Array = []
	for z: String in zones:
		var stops: Array = zones[z]
		if z == zone or stops.is_empty():
			continue
		if z == "list":
			places.append([_list_rect(), _card()])
		elif z == "centre":
			places.append([_stage_rect(_frame), _frame])
		else:
			for c: Control in stops:
				places.append([_stage_rect(c), c])
	var best := _nearest(places, from, dir, false)
	if best == null:
		return
	if best == _frame:
		_go_in(from.get_center().y if dir.x != 0 else INF)
	elif best == _card():
		_focus_card()
	else:
		_focus(best)


func _list_rect() -> Rect2:
	if _page != "":
		return _stage_rect(_reel)
	var box := _stage_rect(_cards[0])
	for c in _cards:
		box = box.merge(_stage_rect(c))
	return box


func _stage_rect(t: Control) -> Rect2:
	var xf := _stage.get_global_transform().affine_inverse() * t.get_global_transform()
	return xf * Rect2(Vector2.ZERO, t.size)


func _set_view(i: int) -> void:
	if i == _viewing:
		return
	_viewing = i
	_view = _view_data(i) if i >= 0 else {}
	_enter_view()
	sweep()
	_resize_frame(true)
	_place_boards()


func _view_data(i: int) -> Dictionary:
	var c: Dictionary = app.cfg
	match i:
		0:
			var sdf := "Instant" if float(c.sdf) >= app.SDF_INSTANT else "%s×" % str(c.sdf)
			return {"desc": "How pieces move when you hold a direction.",
				"rows": [["DAS", "%d ms" % int(c.das)], ["ARR", "%d ms" % int(c.arr)], ["Soft drop", sdf]]}
		1:
			var rows := []
			for a in app.ACTION_ORDER:
				var keys: Array[String] = []
				for ev in InputMap.action_get_events(a):
					if not app.is_pad(ev):
						keys.append(app.event_label(ev))
				rows.append([app.ACTION_LABELS[a], "  ".join(keys) if not keys.is_empty() else "—"])
			return {"desc": "Keyboard and controller bindings.", "rows": rows}
		2:
			_skins = app.skin_choices()
			_skin_data = []
			for v in _skins:
				_skin_data.append(app.skin_data(str(v)))
			return {"desc": "Block style for every board.", "rows": []}
		3:
			var pack: String = c.sound_pack
			return {"desc": "Sound pack, voice and volume.", "rows": [["Volume", "%d%%" % int(c.volume)], ["Voice", app.voice],
				["Pack", "Built in" if pack == "" or pack.begins_with("voice:") else pack]]}
		4:
			_replays = app.replay_entries()
			if _replays.is_empty():
				return {"desc": "Watch, export or delete your recent rounds.", "rows": [["Saved", "0"]],
					"note": "No replays saved yet. Finish a round and it shows up here."}
			var info: Dictionary = _replays[0].info
			var when := int(info.get("date", 0))
			return {"desc": "Watch, export or delete your recent rounds.", "rows": [
				["Played", Time.get_datetime_string_from_unix_time(when, true) if when > 0 else "—"],
				["Mode", str(info.mode)], ["Result", str(info.result) if str(info.result) != "" else "—"],
				["Length", "%.1f s" % (float(info.duration_ms) / 1000.0)], ["Saved", str(_replays.size())]]}
		5:
			var rows := []
			var sc: Dictionary = RiceltrisGame.scoring()
			for r in sc.rows:
				rows.append([r[0], str(r[1])])
			rows.append(["Back-to-back", "+%d" % int(sc.b2b)])
			rows.append(["All clear", "+%d" % int(sc.all_clear)])
			return {"desc": "How lines turn into attack.", "rows": rows}
		6:
			return {"desc": "How the versus bot plays.", "rows": [["Pace", "Turn-based" if c.bot_turn_based else "Real-time"],
				["Speed", "%.1f pps" % float(c.bot_pps)], ["Think", "%d ms" % int(c.bot_think)]]}
	var a: Dictionary = RiceltrisGame.about()
	var rows := [["License", a.license], ["Source", a.repository], ["Bot", "%s · %s" % [a.bot.name, a.bot.license]],
		["Built with", ", ".join(a.languages)]]
	for lib in a.libraries:
		rows.append([lib.name, lib.license])
	return {"desc": "%s v%s" % [a.name, a.version], "rows": rows}


func _draw_view(ci: Control, b: Button) -> void:
	var w := b.size.x
	var hx := 22.0 if fitted else 14.0
	var rects := _board_rects()
	var x0 := (rects[0] as Rect2).end.x + (40.0 if fitted else 18.0) if not rects.is_empty() else hx
	var x1 := w - hx
	var y := _boards_box().position.y + 4.0
	var bottom := b.size.y - 58.0
	if _viewing == 2:
		for i in _skins.size():
			if y + 22 > bottom:
				break
			var on := i == _skin_i
			var label := Style.fit(str(_skin_data[i].name).to_upper(), 14, x1 - x0 - 90, Style.DISPLAY, 600, 0.12)
			if on:
				_prect(ci, Rect2(x0, y, 4, 20), Style.YELLOW)
			_ptext(Vector2(x0 + 14, y + 15), label, 14, Style.YELLOW if on else Color("eceae4"), Style.DISPLAY, 600, 0.12)
			if str(_skins[i]) == str(app.cfg.skin):
				var tw := Style.text_width("SAVED", 10, Style.MONO, 600, 0.14) + 14
				_prect(ci, Rect2(x1 - tw, y + 1, tw, 18), Color("2c2f35"))
				_ptext(Vector2(x1 - tw + 7, y + 14), "SAVED", 10, Style.YELLOW, Style.MONO, 600, 0.14)
			y += 28
		return
	if _view.has("note"):
		for line in Style.wrap(str(_view.note), 12, x1 - x0, Style.MONO, 600, 0.04):
			_ptext(Vector2(x0, y + 14), line, 12, Style.YELLOW, Style.MONO, 600, 0.04)
			y += 18
		y += 12
	for row in _view.rows:
		if y + 22 > bottom:
			break
		var k := str(row[0]).to_upper()
		_ptext(Vector2(x0, y + 14), k, 13, DIM, Style.DISPLAY, 600, 0.14)
		var kw := Style.text_width(k, 13, Style.DISPLAY, 600, 0.14) + 18
		var v := Style.fit(str(row[1]), 14, x1 - x0 - kw, Style.MONO, 600)
		_ptext(Vector2(x1 - Style.text_width(v, 14, Style.MONO, 600), y + 14), v, 14, Color("eceae4"), Style.MONO, 600)
		y += 26


func _process(dt: float) -> void:
	if not is_visible_in_tree() or _ring == null:
		return
	if _dirty:
		_load()
	var live: bool = app.has_game_to_resume()
	# A game going on behind the menu counts its seconds on the notice.
	var said: String = app.resume_summary() if live else ""
	if live != _notice_live or said != _notice_said:
		_notice_live = live
		_notice_said = said
		_repaint(_notice)
	if app.updater.state == Updater.State.DOWNLOADING:
		_repaint(_notice)
	_keep_focus()
	_run_slider(dt)
	if _page == "":
		_preview(dt)
	else:
		_run_reel(dt)
		_write_tally(dt)
	var want := _aim() if fitted and not app.reduced_motion and app.cfg.get("parallax", true) else Vector2.ZERO
	if _par != want or _par_v != Vector2.ZERO:
		if app.reduced_motion or not fitted:
			_par = want
			_par_v = Vector2.ZERO
		else:
			var x := _swing(_par.x, _par_v.x, want.x, dt)
			var y := _swing(_par.y, _par_v.y, want.y, dt)
			_par = Vector2(x.x, y.x)
			_par_v = Vector2(x.y, y.y)
			if _par.distance_to(want) < 0.0003 * 1.5 and _par_v.length() < 0.003:
				_par = want
				_par_v = Vector2.ZERO
	# Every frame while fitted, since what the planes turn about moves too: the frame as it widens, the list as it fills.
	if fitted:
		_apply_parallax()
	_follow_ring(dt)
	if _fx_t >= 0.0:
		_fx_t += dt
		if _fx_t > 0.8:
			_fx_t = -1.0
		_fx.queue_redraw()


## A page always has something in focus. When what had it goes, as a field does when its room closes, what is left
## beside it has it next, or else the selected card.
func _keep_focus() -> void:
	if _aimed != null and not (_aimed.visible and _in_view(_aimed)):
		_aimed = null
	var f := get_viewport().gui_get_focus_owner()
	var typing := f is LineEdit
	if _was_typing and not typing:
		# The card shows what was typed now.
		reload()
	_was_typing = typing
	if _trying and f != _frame:
		_stop_trying()
	if f != null:
		_was_inside = _in_frame(f)
	elif _page != "" and not pages.search_open():
		var inside := _was_inside and _view_node is Notes and not _centre_stops().is_empty()
		_was_inside = false
		if inside:
			_focus(_centre_stops()[0])
		else:
			_focus_card()


## The frame shows what is behind the tile in focus.
func _preview(dt: float) -> void:
	var target := _ring_target()
	if target.get_parent() == _tiles:
		_set_view(target.get_index())
	elif target != _frame:
		_set_view(-1)
	if _viewing != 2 or _skin_data.size() < 2:
		return
	_skin_t += dt
	if _skin_t >= 1.5:
		_skin_t = 0.0
		_skin_i = (_skin_i + 1) % _skin_data.size()
		_boards[0].skin = _skin_data[_skin_i]
		_boards[0].queue_redraw()
		_bart.queue_redraw()
		_face.queue_redraw()


## Writes how it is going on the board being tried, a few times a second.
func _write_tally(dt: float) -> void:
	_tally_at -= dt
	if _tally_at > 0.0:
		return
	_tally_at = 0.25
	var said := (_view_node as LiveBoard).tally() if _view_kind() == "try" else ""
	if said != _tally:
		_tally = said
		_face.queue_redraw()


func _aim() -> Vector2:
	var t := _ring_target()
	var c := _stage_rect(t).get_center()
	if t == _frame and _frame_ref != INF:
		c.y = _frame_ref
	return (c / STAGE - Vector2(0.5, 0.5)).clamp(Vector2(-0.5, -0.5), Vector2(0.5, 0.5))


## One step of `dt` along a damped spring from `x`, moving at `v`, toward `to`: the new [x, v]. The website's menu swings
## on the same one, which keeps its speed when the target changes on the way.
func _swing(x: float, v: float, to: float, dt: float) -> Vector2:
	var x0 := x - to
	var d := SWING_W * sqrt(1.0 - SWING_Z * SWING_Z)
	var b := (v + SWING_Z * SWING_W * x0) / d
	var e := exp(-SWING_Z * SWING_W * dt)
	var c := cos(d * dt)
	var s := sin(d * dt)
	return Vector2(to + e * (x0 * c + b * s), e * (v * c - (x0 * d + SWING_Z * SWING_W * b) * s))


static func _rows(a: Vector3, b: Vector3, c: Vector3) -> Basis:
	return Basis(a, b, c).transposed()


static func _map(h: Basis, p: Vector2) -> Vector2:
	var q := h * Vector3(p.x, p.y, 1.0)
	return Vector2(q.x, q.y) / q.z


## Turns each plane of the menu to `_par`: about its own middle by the same angles, slid by its depth, and seen in
## perspective from the middle of the stage, as the website's transforms do with its stage's perspective.
func _apply_parallax() -> void:
	var on := fitted and _par != Vector2.ZERO
	var ay := deg_to_rad(_par.x * TURN.x)
	var ax := deg_to_rad(_par.y * TURN.y)
	var m := STAGE / 2.0
	var xf := _stage.get_global_transform()
	var to_canvas := _rows(Vector3(xf.x.x, xf.y.x, xf.origin.x), Vector3(xf.x.y, xf.y.y, xf.origin.y), Vector3(0, 0, 1))
	var to_stage := to_canvas.inverse()
	for p in _planes:
		var h := Basis.IDENTITY
		if on:
			var c := _plane_rect(p).get_center()
			var t: Vector2 = p.z * _par * SHIFT
			var w := Vector3(sin(ay) / EYE, -sin(ax) * cos(ay) / EYE, 1.0)
			var turn := _rows(w * m.x + Vector3(cos(ay), sin(ax) * sin(ay), c.x + t.x - m.x),
				w * m.y + Vector3(0, cos(ax), c.y + t.y - m.y), w)
			h = turn * _rows(Vector3(1, 0, -c.x), Vector3(0, 1, -c.y), Vector3(0, 0, 1))
		p.h = h
		p.inv = h.inverse()
		var k := (to_canvas * h * to_stage).transposed() if on else Basis.IDENTITY
		if k == p.get("k", Basis.IDENTITY) and p.has("k"):
			continue
		p.k = k
		var mats: Array[ShaderMaterial] = [p.mat]
		if _frame in p.roots:
			mats.append(_deep_tilt)
		for mat in mats:
			_tell(mat, "hx", k.x)
			_tell(mat, "hy", k.y)
			_tell(mat, "hw", k.z)
	# The list is cut where its room ends, on its plane.
	var list: ShaderMaterial = _plane_of(_reel).mat
	_tell(list, "window", _window(_reel, Rect2(Vector2.ZERO, _reel.size)) if _page != "" else NOWHERE)
	_place_tilt()


## Sets a shader's parameter if it is not already `value`: setting it at all has the whole window drawn again.
func _tell(mat: ShaderMaterial, param: StringName, value: Variant) -> void:
	if mat.get_shader_parameter(param) != value:
		mat.set_shader_parameter(param, value)


## `r`, in `c`, as a box on the canvas for the shader's window.
func _window(c: Control, r: Rect2) -> Vector4:
	var box := c.get_global_transform() * r
	return Vector4(box.position.x, box.position.y, box.end.x, box.end.y)


## What a plane turns about: the box around what is shown on it, laid out flat.
func _plane_rect(p: Dictionary) -> Rect2:
	var box := Rect2()
	for r: Control in p.roots:
		if r.visible:
			box = _stage_rect(r) if box.size == Vector2.ZERO else box.merge(_stage_rect(r))
	return box


func _plane_of(c: Control) -> Dictionary:
	for p in _planes:
		for r: Control in p.roots:
			if r == c or r.is_ancestor_of(c):
				return p
	return {}


## Where `c` is drawn on the stage, through its plane's turn: the box around its corners.
func _turned_rect(c: Control) -> Rect2:
	var r := _stage_rect(c)
	var p := _plane_of(c)
	if p.is_empty() or not fitted:
		return r
	var h: Basis = p.h
	var a := _map(h, r.position)
	var box := Rect2(a, Vector2.ZERO)
	for q in [Vector2(r.end.x, r.position.y), r.end, Vector2(r.position.x, r.end.y)]:
		box = box.expand(_map(h, q))
	return box


## The point on the menu laid out flat that is drawn where `at` is, in the viewport, on the frontmost plane with
## something there: the mouse works the menu as it is drawn.
func _unturn(at: Vector2) -> Vector2:
	if not fitted or _par == Vector2.ZERO or _planes.is_empty():
		return at
	var xf := _stage.get_global_transform_with_canvas()
	var s := xf.affine_inverse() * at
	if _slider.dragging:
		return xf * _map(_plane_of(_loud).inv, s)
	for p in _planes:
		if p.z == FAR_Z:
			continue
		var q := _map(p.inv, s)
		for r: Control in p.roots:
			if r.is_visible_in_tree() and (_stage_rect(r).has_point(q) or (r == _loud and _slider.visible and _stage_rect(_slider).has_point(q))):
				return xf * q
	return at


## What the selector goes around: what is current, or the frame for what is in it and can't be taken by itself.
func _ring_target() -> Control:
	var f := _current()
	# The slider is one with its button: turned to, it would move from under the mouse.
	if f == _slider:
		return _loud
	if _trying or f == null or not _stage.is_ancestor_of(f) or not f.is_visible_in_tree() or f is Painter or f is Notes:
		return _frame
	if _is_item(f) and not _in_view(f as Button):
		var near := _card_near(f.position.y + f.size.y / 2.0)
		return near if near != null else _frame
	if _on_frame() and _frame.is_ancestor_of(f) and not _stage_rect(_view_node).intersects(_stage_rect(f)):
		return _frame
	return f


## The selector is where its target is on this frame, however that moves. Only the way over from the last target is
## made up, and it shrinks to nothing.
func _follow_ring(dt: float) -> void:
	if not fitted:
		return
	var t := _ring_target()
	var seen := t.get_child(0) as Control if t.has_meta("lift") else t
	var want := _turned_rect(seen).grow(22.0 if t == _frame else 9.0)
	var id := t.get_instance_id()
	if id != _ring_on:
		_ring_off = Rect2(_ring_rect.position - want.position, _ring_rect.size - want.size)
		if _ring_on == 0 or app.reduced_motion:
			_ring_off = Rect2()
		_ring_on = id
	var k := exp(-dt / 0.05)
	if _ring_off.position.length() + _ring_off.size.length() < 0.05:
		k = 0.0
	_ring_off = Rect2(_ring_off.position * k, _ring_off.size * k)
	var now := Rect2(want.position + _ring_off.position, want.size + _ring_off.size)
	if now != _ring_rect:
		_ring_rect = now
		_ring.queue_redraw()


func _draw_ring() -> void:
	if not fitted or _ring_rect.size == Vector2.ZERO:
		return
	var r := _ring_rect
	if Style.light:
		Light.selector(_ring, r)
		return
	for c in [r.position, Vector2(r.end.x - 24, r.position.y), Vector2(r.position.x, r.end.y - 24), r.end - Vector2(24, 24)]:
		var p: Vector2 = c
		var top := p.y == r.position.y
		var lft := p.x == r.position.x
		_ring.draw_rect(Rect2(p.x, p.y if top else p.y + 20, 24, 4), Style.YELLOW)
		_ring.draw_rect(Rect2(p.x if lft else p.x + 20, p.y, 4, 24), Style.YELLOW)


func _bezier(x1: float, y1: float, x2: float, y2: float, x: float) -> float:
	var lo := 0.0
	var hi := 1.0
	var t := x
	for _i in 24:
		t = (lo + hi) / 2.0
		var bx := 3.0 * x1 * t * (1 - t) * (1 - t) + 3.0 * x2 * t * t * (1 - t) + t * t * t
		if bx < x:
			lo = t
		else:
			hi = t
	return 3.0 * y1 * t * (1 - t) * (1 - t) + 3.0 * y2 * t * t * (1 - t) + t * t * t


func _well() -> Rect2:
	var box := _boards_box()
	var inset := 10.0 if fitted else 6.0
	return Rect2(inset, box.position.y, _frame.size.x - inset * 2.0, box.size.y)


func _draw_fx() -> void:
	if _fx_t < 0.0:
		return
	var well := _well()
	var clip := PackedVector2Array([well.position, Vector2(well.end.x, well.position.y), well.end, Vector2(well.position.x, well.end.y)])
	var s := well.size
	var widths: Array[float] = [90.0, 24.0, 8.0]
	var cols: Array[Color] = [Color(1, 0.871, 0, 0.16), Color(1, 0.871, 0, 0.45), Color(1, 1, 1, 0.5)]
	for k in 3:
		var t := (_fx_t - k * 0.06) / 0.62
		if t < 0.0 or t > 1.0:
			continue
		var e := _bezier(0.3, 0.6, 0.2, 1.0, t)
		var w := widths[k]
		var col := cols[k]
		col.a *= lerpf(1.0, 0.9, e)
		var xf := Transform2D(deg_to_rad(24), well.position + Vector2(lerpf(-0.2, 1.25, e) * s.x + w / 2.0, s.y * 0.5))
		var stripe := xf * PackedVector2Array([Vector2(-w / 2.0, -s.y * 0.9), Vector2(w / 2.0, -s.y * 0.9),
			Vector2(w / 2.0, s.y * 0.9), Vector2(-w / 2.0, s.y * 0.9)])
		for piece in Geometry2D.intersect_polygons(stripe, clip):
			_fill(_fx, piece, col)
	for k in 60:
		var c := k % 12
		var r := floori(k / 12.0)
		var t := (_fx_t - (absf(c - 5.5) * 0.035 + r * 0.02)) / 0.5
		if t <= 0.0 or t >= 1.0:
			continue
		var a := 0.0
		var sc := 1.0
		if t < 0.35:
			var u := ease(t / 0.35, -1.6)
			a = u
			sc = lerpf(0.3, 1.15, u)
		else:
			var u := ease((t - 0.35) / 0.65, -1.6)
			a = 1.0 - u
			sc = lerpf(1.15, 0.8, u)
		var centre := well.position + Vector2((0.05 + c * 0.082) * s.x + 7.5, (0.10 + r * 0.19) * s.y + 7.5)
		var col := Color(Style.YELLOW, a)
		_prect(_fx, Rect2(centre + Vector2(-0.5, -7.5) * sc, Vector2(1, 15) * sc).intersection(well), col)
		_prect(_fx, Rect2(centre + Vector2(-7.5, -0.5) * sc, Vector2(15, 1) * sc).intersection(well), col)


func _enter_view() -> void:
	if _live:
		_live.queue_free()
		_live = null
	_boards[0].skin = {}
	if _viewing == 2:
		_skin_i = maxi(0, _skins.find(str(app.cfg.skin)))
		_skin_t = 0.0
		_boards[0].skin = _skin_data[_skin_i]
	elif _viewing == 4 and not _replays.is_empty():
		_live = LiveBoard.new(app, "replay", _replays[0].text)
		_live.bare = true
		_live.draw.connect(_refresh_boards)
		_bart.add_child(_live)
	_boards[0].queue_redraw()


func _view_has_board() -> bool:
	return _viewing != 7


func _view_tag() -> String:
	match _viewing:
		2:
			return str(_skin_data[_skin_i].name).to_upper() if not _skin_data.is_empty() else "SKIN"
		4:
			return "LAST REPLAY" if _live else "DEMO"
		6:
			return "COLD CLEAR"
	return app.player_name().to_upper()


func _wide_frame() -> bool:
	return _frame_width() >= 600.0
