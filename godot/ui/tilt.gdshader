shader_type canvas_item;

// The menu frame's perspective: what is drawn flat turns about `centre` by `tilt` (radians about the
// vertical and horizontal axes). `far_*` turn and shift it first, for the boards behind the frame.
// Turning it here keeps the draw lists as they are while the menu moves.
uniform vec2 centre;
uniform vec2 tilt;
uniform vec2 far_centre;
uniform vec2 far_tilt;
uniform vec2 far_shift;

vec2 turn(vec2 p, vec2 c, vec2 angle, float eye) {
	vec2 d = p - c;
	float depth = d.y * sin(angle.y);
	float z = depth * cos(angle.x) - d.x * sin(angle.x);
	return c + vec2(d.x * cos(angle.x) + depth * sin(angle.x), d.y * cos(angle.y)) * (eye / (eye - z));
}

void vertex() {
	VERTEX = turn(turn(VERTEX, far_centre, far_tilt, 700.0) + far_shift, centre, tilt, 1600.0);
}
