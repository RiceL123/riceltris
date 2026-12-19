shader_type canvas_item;
// The game waiting behind settings opened from it: what is on the screen under this, blurred a little and dimmed.

uniform sampler2D screen: hint_screen_texture, filter_linear;
uniform float dim = 0.75;
uniform float spread = 1.5;

void fragment() {
	vec2 px = SCREEN_PIXEL_SIZE * spread;
	vec3 sum = texture(screen, SCREEN_UV).rgb * 4.0;
	sum += (texture(screen, SCREEN_UV + vec2(px.x, 0.0)).rgb + texture(screen, SCREEN_UV - vec2(px.x, 0.0)).rgb
		+ texture(screen, SCREEN_UV + vec2(0.0, px.y)).rgb + texture(screen, SCREEN_UV - vec2(0.0, px.y)).rgb) * 2.0;
	sum += texture(screen, SCREEN_UV + px).rgb + texture(screen, SCREEN_UV - px).rgb
		+ texture(screen, SCREEN_UV + vec2(px.x, -px.y)).rgb + texture(screen, SCREEN_UV + vec2(-px.x, px.y)).rgb;
	COLOR = vec4(sum / 16.0 * dim, 1.0);
}
