shader_type canvas_item;
render_mode unshaded;

uniform int program;
varying vec4 vertex_color;

void vertex() {
	vertex_color = COLOR;
}

void fragment() {
	if (program == 1) {
		float area = abs(determinant(mat2(dFdx(UV), dFdy(UV))));
		// The runtime glyph atlas encodes the signed distance in the red channel.
		float scale = 1.3333 * 13.0 * TEXTURE_PIXEL_SIZE.x * inversesqrt(max(area, 1e-12));
		float face = clamp((texture(TEXTURE, UV).r - 0.5) * scale + 0.5, 0.0, 1.0);
		COLOR = vec4(vertex_color.rgb, vertex_color.a * face);
	} else if (program == 2) {
		vec4 image = texture(TEXTURE, UV);
		float behind = vertex_color.a * (1.0 - image.a);
		float alpha = image.a + behind;
		COLOR = vec4((image.rgb * image.a + vertex_color.rgb * behind) / max(alpha, 1e-6), alpha);
	} else {
		float edge = length(UV) - 1.0;
		COLOR = vec4(vertex_color.rgb, vertex_color.a * clamp(0.5 - edge / max(fwidth(edge), 1e-4), 0.0, 1.0));
	}
}
