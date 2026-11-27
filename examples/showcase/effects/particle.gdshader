shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;

uniform sampler2D mask_texture : filter_linear_mipmap;
uniform vec4 tint : source_color;

void fragment() {
    // The archived particle sprites store coverage in RGB over an opaque black field.
    float coverage = texture(mask_texture, UV).r;
    ALBEDO = tint.rgb;
    ALPHA = smoothstep(0.035, 0.72, coverage) * COLOR.a;
}
