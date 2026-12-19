class_name ThemeWipe
extends CanvasLayer
## A theme picked once the menu is drawn wipes in over the old one along a slanted edge, as on the website: the old is
## held as a picture of the screen, cut away from the left by the edge, which carries a bar in the accent across.

const TIME := 1.1
## The edge leans by a quarter of the width over the height, and its bar is 12 px wide on a 900 px high window.
const SLANT := 0.25
const BAR := 12.0 / 900.0

const SHADER := """
shader_type canvas_item;
uniform sampler2D old : filter_linear;
uniform float at;
uniform float slant;
uniform float bar;
uniform vec2 size;
uniform vec4 edge : source_color;

void fragment() {
	vec2 p = UV * size;
	float x = p.x - (at - slant * UV.y);
	if (x < -bar * 0.5) {
		discard;
	}
	COLOR = abs(x) <= bar * 0.5 ? edge : vec4(texture(old, UV).rgb, 1.0);
}
"""

var _rect := ColorRect.new()
var _mat := ShaderMaterial.new()
var _t := 0.0


## Holds what the screen shows now, before the theme changes under it.
static func over(parent: Node) -> void:
	var image := parent.get_viewport().get_texture().get_image()
	if image == null or image.is_empty():
		return
	var w := ThemeWipe.new()
	w.layer = 128
	parent.add_child(w)
	w._start(ImageTexture.create_from_image(image), parent.get_viewport().get_visible_rect().size)


func _start(old: Texture2D, size: Vector2) -> void:
	var shader := Shader.new()
	shader.code = SHADER
	_mat.shader = shader
	_mat.set_shader_parameter("old", old)
	_mat.set_shader_parameter("size", size)
	_mat.set_shader_parameter("slant", SLANT * size.x)
	_mat.set_shader_parameter("bar", BAR * size.y)
	_mat.set_shader_parameter("edge", Style.YELLOW)
	_mat.set_shader_parameter("at", 0.0)
	_rect.material = _mat
	_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_rect.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(_rect)


func _process(dt: float) -> void:
	_t += dt
	var size: Vector2 = _mat.get_shader_parameter("size")
	_mat.set_shader_parameter("at", _ease(clampf(_t / TIME, 0.0, 1.0)) * (1.0 + SLANT) * size.x)
	if _t >= TIME:
		queue_free()


## The website's cubic-bezier(0.6, 0, 0.3, 1).
static func _ease(x: float) -> float:
	var lo := 0.0
	var hi := 1.0
	for i in 14:
		var t := (lo + hi) / 2.0
		if _bez(0.6, 0.3, t) < x:
			lo = t
		else:
			hi = t
	return _bez(0.0, 1.0, (lo + hi) / 2.0)


static func _bez(a: float, b: float, t: float) -> float:
	var u := 1.0 - t
	return 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
