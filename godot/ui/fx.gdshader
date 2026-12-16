shader_type canvas_item;
render_mode skip_vertex_transform, blend_mix, unshaded;

// Each instance is one quad from the core effects pool, uploaded raw: the first transform row holds
// x0 y0 vx vy, the second ay t0 life fade, the colour r g b a and the custom data w0 h0 dw dh. Positions
// and sizes are in board cells around the quad's centre; times are in milliseconds on the pool clock.
uniform vec2 origin;
uniform float cell;
uniform float clock;
uniform vec4 clip;

void vertex() {
	vec4 a = vec4(MODEL_MATRIX[0][0], MODEL_MATRIX[1][0], MODEL_MATRIX[2][0], MODEL_MATRIX[3][0]);
	vec4 b = vec4(MODEL_MATRIX[0][1], MODEL_MATRIX[1][1], MODEL_MATRIX[2][1], MODEL_MATRIX[3][1]);
	float age = clock - b.y;
	float life = b.z;
	float t = age * 0.001;
	vec2 size = max(INSTANCE_CUSTOM.xy + INSTANCE_CUSTOM.zw * t, vec2(0.0));
	vec2 centre = origin + (a.xy + a.zw * t + vec2(0.0, 0.5 * b.x * t * t)) * cell;
	vec2 lo = floor(centre - size * cell * 0.5 + 0.5);
	vec2 hi = max(floor(centre + size * cell * 0.5 + 0.5), lo + 1.0);
	lo = clamp(lo, clip.xy, clip.zw);
	hi = clamp(hi, clip.xy, clip.zw);
	float k = age / max(life, 1.0);
	float fade = b.w;
	float alpha = k < fade ? 1.0 : (1.0 - k) / max(1.0 - fade, 0.001);
	bool live = age >= 0.0 && age < life && size.x > 0.0 && size.y > 0.0;
	VERTEX = live ? mix(lo, hi, VERTEX) : vec2(0.0);
	COLOR.a *= clamp(alpha, 0.0, 1.0);
}
