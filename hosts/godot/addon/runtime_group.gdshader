shader_type canvas_item;
render_mode unshaded, blend_premul_alpha;
uniform vec4 row_r;
uniform vec4 row_g;
uniform vec4 row_b;
uniform float group_alpha;
uniform int extra_ops = 0;
uniform sampler2D extra_rows : filter_nearest, repeat_disable;
varying vec4 tint;
void vertex() { tint = COLOR; }
void fragment() {
    vec4 pixel = texture(TEXTURE,UV);
    vec4 color = vec4(pixel.rgb / max(pixel.a, 0.00001), 1.0);
    float alpha = pixel.a * group_alpha * tint.a;
    color.rgb = clamp(vec3(dot(row_r,color), dot(row_g,color), dot(row_b,color)),0.0,1.0);
    for (int i = 0; i < extra_ops; i++) {
        ivec2 coord = ivec2((i / 256)*3, i % 256);
        color.rgb = clamp(vec3(dot(texelFetch(extra_rows,coord,0),color),
            dot(texelFetch(extra_rows,coord+ivec2(1,0),0),color),
            dot(texelFetch(extra_rows,coord+ivec2(2,0),0),color)),0.0,1.0);
    }
    COLOR = vec4(color.rgb * tint.rgb * alpha, alpha);
}
