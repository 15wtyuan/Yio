shader_type canvas_item;
render_mode unshaded;

uniform vec4 ink : source_color = vec4(1.0);
uniform bool sample_source = false;

void fragment() {
    float phase = fract(UV.x * 2.0 + UV.y);
    float shine = step(0.45, phase) * (1.0 - step(0.62, phase));
    COLOR = sample_source ? texture(TEXTURE, UV) : vec4(mix(ink.rgb, vec3(1.0), shine * 0.42), ink.a);
}
