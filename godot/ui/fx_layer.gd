class_name FxLayer
extends MultiMeshInstance2D
## Draws one board's effects pool in a single instanced call. Quads move in the shader from their
## spawn data and a clock, so a frame only uploads quads spawned since the last one.

const SHADER := preload("res://ui/fx.gdshader")

var board := 0
var _mat := ShaderMaterial.new()


static func capacity() -> int:
	var mem: Dictionary = OS.get_memory_info()
	var physical: int = mem.get("physical", -1)
	var low := (physical > 0 and physical < 3 * 1024 * 1024 * 1024) or OS.get_processor_count() <= 2
	return 1024 if low else 2048


func _init(which: int, count: int) -> void:
	board = which
	var quad := ArrayMesh.new()
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = PackedVector2Array([Vector2(0, 0), Vector2(1, 0), Vector2(1, 1), Vector2(0, 1)])
	arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 0, 2, 3])
	quad.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, Mesh.ARRAY_FLAG_USE_2D_VERTICES)
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_2D
	mm.use_colors = true
	mm.use_custom_data = true
	mm.mesh = quad
	mm.instance_count = count
	mm.custom_aabb = AABB(Vector3(-1e5, -1e5, -1), Vector3(2e5, 2e5, 2))
	multimesh = mm
	_mat.shader = SHADER
	material = _mat
	visible = false


## Uploads new quads and advances the clock; hides the layer when nothing is on screen.
func step(game: RiceltrisGame, now_ms: float) -> void:
	game.fx_upload(board, multimesh.get_rid())
	var alive := game.fx_alive(board, now_ms)
	visible = alive
	if alive:
		_mat.set_shader_parameter("clock", game.fx_clock(board, now_ms))
		queue_redraw()


## Places the pool over a board field drawn at `f` (as returned by the board painter), moved by `shake` pixels.
func place(f: Dictionary, shake: Vector2) -> void:
	var cell: float = f.cell
	var x: float = f.x
	var y: float = f.y
	_mat.set_shader_parameter("origin", Vector2(x, y - RiceltrisGame.SHOWN_ABOVE * cell) + shake)
	_mat.set_shader_parameter("cell", cell)
	_mat.set_shader_parameter("clip", Vector4(x + shake.x, y + shake.y - RiceltrisGame.SHOWN_ABOVE * cell, x + shake.x + RiceltrisGame.BOARD_WIDTH * cell, y + shake.y + float(f.h) * cell))
