shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;

uniform sampler2D mask_texture : filter_linear_mipmap;
uniform vec4 tint : source_color;

void fragment() {
    // The sprite stores coverage in RGB. Its alpha channel is opaque.
    float coverage = texture(mask_texture, UV).r;
    ALBEDO = tint.rgb;
    ALPHA = smoothstep(0.035, 0.72, coverage) * COLOR.a;
}
