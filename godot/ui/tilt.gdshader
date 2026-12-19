shader_type canvas_item;
render_mode skip_vertex_transform;

// One plane of the menu, turned in perspective (console.gd's _planes). `hx`, `hy` and `hw` are the rows of the
// projective map that takes a point where it is laid out flat, on the canvas, to where the turned plane shows it.
// Turning it here keeps the draw lists as they are while the menu moves. The boards behind the frame move by
// `far_shift` on it first, in the drawing node's own coordinates. What is drawn shows only through `window`, a box
// on the canvas where the plane is laid out flat, so the cut turns with the plane.
uniform vec3 hx = vec3(1.0, 0.0, 0.0);
uniform vec3 hy = vec3(0.0, 1.0, 0.0);
uniform vec3 hw = vec3(0.0, 0.0, 1.0);
uniform vec2 far_shift;
uniform vec4 window = vec4(-1e6, -1e6, 1e6, 1e6);

varying vec2 at;

void vertex() {
	vec3 w = vec3((MODEL_MATRIX * vec4(VERTEX + far_shift, 0.0, 1.0)).xy, 1.0);
	at = w.xy;
	vec3 h = vec3(dot(hx, w), dot(hy, w), dot(hw, w));
	VERTEX = h.xy / h.z;
}

void fragment() {
	if (at.x < window.x || at.y < window.y || at.x > window.z || at.y > window.w) {
		discard;
	}
}
