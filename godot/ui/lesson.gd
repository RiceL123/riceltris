extends Control
## The boards of the Scoring page. Yours makes one clear over and over: the piece turns in, the lines go, and the
## garbage they send comes up on the other board.

const W := 10
const H := 20
const KINDS := {"I": 1, "J": 2, "L": 3, "O": 4, "S": 5, "T": 6, "Z": 7, "#": 8}
const BASE := ["SS##.####Z", "#####.####"]
const RIVAL := ["..T.......", ".TTT...OO.", "LLLSS..OOJ", "L#SSZZ.JJJ", "####ZZ.###"]
const HOLE := 6
const PLACE_TIME := 0.8
const FLASH_TIME := 0.36
const CLEAR_TIME := 0.22
const ROW_TIME := 0.07
const REST_TIME := 2.0
const QUAD := ["#########*", "#########*", "#########*", "#########*"]
## How each clear looks just before it: the piece, and the stack with * where the piece goes, resting on BASE unless
## it says "bare". The stacks are real setups, and every piece gets in by moves the game allows. The minis are Neo
## T-spins (polymers), and the triple is a Lucy. The same tables are in site/src/lesson.js.
const PLAYS := {
	"Single": ["J", ["..TT......", "#######.**", "Z#######*S", "S#######*."]],
	"Double": ["O", ["########**", "########**"]],
	"Triple": ["J", ["########**", "########*#", "########*#"]],
	"Quad": ["I", QUAD],
	"Back-to-back": ["I", QUAD],
	"T-Spin Single": ["T", [".LLL......", "#L#***##..", "####*#####"]],
	"T-Spin Double": ["T", [".LLL......", "#L#***####", "####*#####"]],
	"T-Spin Triple": ["T", ["JJ........", "J.........", "J*########", "#**#######", "#*########"]],
	"T-Spin Mini Single": ["T", [".LLL......", ".L........", "#OO*......", "#OO**###..", "###*######"]],
	"T-Spin Mini Double": ["T", [".LLL......", ".L........", "#OO*......", "#OO**#####", "###*######"]],
	"Other spin Single": ["S", ["##LLL**...", "##L#**####"]],
	"Other spin Double": ["Z", ["###**JJJ##", "####**#J##"]],
	"Other spin Triple": ["Z", ["......T...", "######TT*J", "######T**J", "#######*JJ"]],
	"All clear": ["O", ["########**", "########**"], "bare"],
}
## Where each spin is just before the turn that puts it in, as [x, rows below the top of the setup].
const TURNS := {
	"T-Spin Single": [[5, 1], [4, 0], [4, 1], [4, 2]],
	"T-Spin Double": [[5, 1], [4, 0], [4, 1], [4, 2]],
	"T-Spin Triple": [[2, 0], [1, 1], [2, 1], [3, 1]],
	"T-Spin Mini Single": [[2, 1], [3, 1], [4, 1], [3, 2]],
	"T-Spin Mini Double": [[2, 1], [3, 1], [4, 1], [3, 2]],
	"Other spin Single": [[4, -2], [4, -1], [5, -1], [5, 0]],
	"Other spin Double": [[5, -2], [4, -1], [5, -1], [4, 0]],
	"Other spin Triple": [[6, -1], [7, -1], [7, 0], [8, 0]],
}

enum Step {TURN, PLACED, LIT, RISE, REST}

var app: Node
var _piece := 0
var _sent := 0
var _start := PackedInt32Array()
var _goal: Array[Vector2i] = []
var _before: Array[Vector2i] = []
var _mine := PackedInt32Array()
var _theirs := PackedInt32Array()
var _rows_lit: Array[int] = []
var _step := Step.TURN
var _left := 0.0
var _risen := 0


func _init(owner_app: Node) -> void:
	app = owner_app
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	resized.connect(queue_redraw)


static func _grid_of(rows: Array) -> PackedInt32Array:
	var g := PackedInt32Array()
	g.resize(W * H)
	for i in rows.size():
		var row: String = rows[i]
		for x in W:
			g[(H - rows.size() + i) * W + x] = int(KINDS.get(row[x], 0))
	return g


## Shows the clear called `clear_name`, worth `lines`.
func teach(clear_name: String, lines: int) -> void:
	var play: Array = PLAYS.get(clear_name, PLAYS["Double"])
	var rows: Array = (play[1] as Array).duplicate()
	if play.size() < 3:
		rows.append_array(BASE)
	var top := H - rows.size()
	_piece = KINDS[play[0]]
	_start = _grid_of(rows)
	_goal = []
	for i in rows.size():
		var row: String = rows[i]
		for x in W:
			if row[x] == "*":
				_goal.append(Vector2i(x, top + i))
	_before = []
	for c: Array in TURNS.get(clear_name, []):
		_before.append(Vector2i(int(c[0]), top + int(c[1])))
	_sent = lines
	_begin()


func _begin() -> void:
	_mine = _start.duplicate()
	_theirs = _grid_of(RIVAL)
	_rows_lit = []
	_risen = 0
	_to(Step.TURN, PLACE_TIME)


func _to(step: Step, time: float) -> void:
	_step = step
	_left = time
	queue_redraw()


func _process(dt: float) -> void:
	if not is_visible_in_tree() or _start.is_empty():
		return
	_left -= dt
	if _left > 0.0:
		return
	match _step:
		Step.TURN:
			for c in _goal:
				_mine[c.y * W + c.x] = _piece
			_to(Step.PLACED, FLASH_TIME)
		Step.PLACED:
			for y in H:
				if not _mine.slice(y * W, (y + 1) * W).has(0):
					_rows_lit.append(y)
			_to(Step.LIT, CLEAR_TIME)
		Step.LIT:
			var kept := PackedInt32Array()
			kept.resize(_rows_lit.size() * W)
			for y in H:
				if not y in _rows_lit:
					kept.append_array(_mine.slice(y * W, (y + 1) * W))
			_mine = kept
			_rows_lit = []
			_rise_or_rest()
		Step.RISE:
			var row := PackedInt32Array()
			row.resize(W)
			row.fill(KINDS["#"])
			row[HOLE] = 0
			_theirs = _theirs.slice(W)
			_theirs.append_array(row)
			_risen += 1
			_rise_or_rest()
		Step.REST:
			_begin()


func _rise_or_rest() -> void:
	if _risen < _sent:
		_to(Step.RISE, ROW_TIME)
	else:
		_to(Step.REST, REST_TIME)


func _draw() -> void:
	if _start.is_empty():
		return
	var k := minf(1.0, size.x / 660.0)
	var between := 170.0 * k
	var bh := minf(size.y - 30.0, (size.x - between - 8.0))
	if bh < H:
		return
	var bw := bh / 2.0
	var x := (size.x - bw * 2.0 - between) / 2.0
	var y := (size.y - bh - 30.0) / 2.0
	_board(Rect2(x, y, bw, bh), _mine, true, "YOU")
	_board(Rect2(x + bw + between, y, bw, bh), _theirs, false, "OPPONENT")
	var mid := y + bh / 2.0
	var big := int(76 * k)
	Style.text(self, Vector2(x + bw, mid + 10.0), "+%d" % _sent if _sent > 0 else "0", big, Style.YELLOW if _sent > 0 else Color("8a8d94"),
		Style.DISPLAY, 700, 0.0, HORIZONTAL_ALIGNMENT_CENTER, between)
	Style.text(self, Vector2(x + bw, mid + 32.0), "LINE" if _sent == 1 else "LINES", 12, Color("8a8d94"), Style.MONO, 600, 0.16,
		HORIZONTAL_ALIGNMENT_CENTER, between)


func _block(r: Rect2, c: Vector2i, s: float, kind: int, ghost := false) -> void:
	Blocks.draw(self, Rect2(r.position + Vector2(c) * s, Vector2(s, s)), kind, app.skin_style, app.skin_colors, ghost, false, app.skin_tex, app.skin_src)


func _board(r: Rect2, grid: PackedInt32Array, mine: bool, tag: String) -> void:
	var s := r.size.x / W
	draw_rect(r, Color(0, 0, 0, 0.5))
	draw_rect(r.grow(0.5), Color("33373e"), false, 1.0)
	for i in W * H:
		var c := Vector2i(i % W, floori(i / float(W)))
		if grid[i] == 0:
			draw_rect(Rect2(r.position + (Vector2(c) + Vector2(0.5, 0.5)) * s - Vector2.ONE, Vector2(2, 2)), Color(1, 1, 1, 0.07))
		else:
			_block(r, c, s, grid[i])
	if mine:
		if _step == Step.TURN:
			for c in _goal:
				_block(r, c, s, _piece, true)
			for c in _before:
				_block(r, c, s, _piece)
		for row in _rows_lit:
			draw_rect(Rect2(r.position.x, r.position.y + row * s, r.size.x, s), Color(1, 1, 1, 0.8))
	var tw := Style.text_width(tag, 12, Style.DISPLAY, 700, 0.14) + 20
	draw_rect(Rect2(r.position.x - 1, r.end.y + 6, tw, 20), Color("eceae4") if mine else Style.YELLOW)
	Style.text(self, Vector2(r.position.x + 9, r.end.y + 16 + Style.baseline(12, Style.DISPLAY, 700)), tag, 12, Style.INK, Style.DISPLAY, 700, 0.14)
