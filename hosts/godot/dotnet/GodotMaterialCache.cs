using System.Collections.Generic;
using Godot;

namespace Yio
{
    public sealed class GodotMaterialCache
    {
        const int MaxEntries = 4;  // 与核心的 MAX_CLIP_CHAIN 和着色器数组长度一致。
        const int PolyVec4PerEntry = 8;  // 每个 vec4 容纳两个二维顶点。

        // 片元裁剪与核心命中测试都使用设计坐标。
        const string ClipUniforms = @"
varying vec4 yio_vertex_color;
varying vec2 yio_design_pos;
varying vec2 yio_local_pos;
void vertex() {
    yio_vertex_color = COLOR;
    yio_local_pos = VERTEX;
    yio_design_pos = (MODEL_MATRIX * vec4(VERTEX,0.0,1.0)).xy;
}
uniform vec4 clip_frame0[4];   // (A, C, Tx, shapeKind)
uniform vec4 clip_frame1[4];   // (B, D, Ty, rectKind)
uniform vec4 clip_rect[4];     // (w, h, poly_count, _)
uniform vec4 clip_radii0[4];   // (tl_rx, tl_ry, tr_rx, tr_ry)
uniform vec4 clip_radii1[4];   // (br_rx, br_ry, bl_rx, bl_ry)
uniform vec4 clip_circle[4];   // (cx, cy, r, _)
uniform vec4 clip_poly[32];    // 每个裁剪多边形占 8 个 vec4，每个 vec4 存两个顶点。
uniform float clip_count;
float edge_coverage(float distance_to_edge) {
    return clamp(0.5 - distance_to_edge / max(fwidth(distance_to_edge), 1e-4), 0.0, 1.0);
}
";
        const string ClipApply = @"
    vec2 design_pos = yio_design_pos;
    for (int e = 0; e < 4; e++) {
        if (e >= int(clip_count)) break;
        vec2 lp = vec2(dot(clip_frame0[e].xy, design_pos) + clip_frame0[e].z,
                       dot(clip_frame1[e].xy, design_pos) + clip_frame1[e].z);
        float shape_kind = clip_frame0[e].w;
        float rect_kind = clip_frame1[e].w;
        float keep = 1.0;
        if (rect_kind > 1.5) {
            vec2 half2 = clip_rect[e].xy * 0.5;
            vec2 rel = lp - half2;
            vec4 r_top = clip_radii0[e];
            vec4 r_bot = clip_radii1[e];
            vec2 r = (rel.y < 0.0)
                ? ((rel.x < 0.0) ? r_top.xy : r_top.zw)
                : ((rel.x < 0.0) ? r_bot.zw : r_bot.xy);
            r = max(r, vec2(1e-4));
            vec2 q = abs(rel) - (half2 - r);
            vec2 qn = q / r;
            float sdist = length(max(qn, vec2(0.0))) + min(max(qn.x, qn.y), 0.0) - 1.0;
            float sdf = sdist * min(r.x, r.y);
            keep = edge_coverage(sdf);
        } else if (rect_kind > 0.5) {
            vec2 edge = max(-lp, lp - clip_rect[e].xy);
            keep = edge_coverage(max(edge.x, edge.y));
        }
        if (shape_kind > 1.5) {
            int n = int(clip_rect[e].z);
            int pbase = e * 8;
            int inside = 0;
            float nearest2 = 1e20;
            int j = n - 1;
            for (int k = 0; k < 16; k++) {
                if (k >= n) break;
                vec4 seg_a = clip_poly[pbase + k / 2];
                vec2 a = ((k & 1) == 0) ? seg_a.xy : seg_a.zw;
                vec4 seg_b = clip_poly[pbase + j / 2];
                vec2 b = ((j & 1) == 0) ? seg_b.xy : seg_b.zw;
                vec2 ab = b - a;
                vec2 to_point = lp - a;
                vec2 delta = to_point - ab * clamp(dot(to_point, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
                nearest2 = min(nearest2, dot(delta, delta));
                if ((a.y > lp.y) != (b.y > lp.y)) {
                    float t = (lp.y - a.y) / (b.y - a.y);
                    if (lp.x < a.x + t * (b.x - a.x)) inside ^= 1;
                }
                j = k;
            }
            float sd = sqrt(nearest2) * ((inside != 0) ? -1.0 : 1.0);
            keep = min(keep, edge_coverage(sd));
        } else if (shape_kind > 0.5) {
            vec2 d_c = lp - clip_circle[e].xy;
            keep = min(keep, edge_coverage(length(d_c) - clip_circle[e].z));
        }
        COLOR.a *= keep;
    }
";

        // 每行的 w 分量是该颜色通道的偏置。
        const string CfUniforms = @"
uniform vec4 cf_m0 = vec4(1.0, 0.0, 0.0, 0.0);
uniform vec4 cf_m1 = vec4(0.0, 1.0, 0.0, 0.0);
uniform vec4 cf_m2 = vec4(0.0, 0.0, 1.0, 0.0);
";
        const string CfApply = @"
    COLOR.rgb = vec3(
        dot(cf_m0.xyz, COLOR.rgb) + cf_m0.w,
        dot(cf_m1.xyz, COLOR.rgb) + cf_m1.w,
        dot(cf_m2.xyz, COLOR.rgb) + cf_m2.w);
";

        const string RoundedFillCode = @"
shader_type canvas_item;
" + ClipUniforms + @"
void fragment() {
    COLOR = vec4(yio_vertex_color.rgb, yio_vertex_color.a * edge_coverage(length(UV) - 1.0));
" + ClipApply + @"
}
";

        const string UnlitCode = @"
shader_type canvas_item;
" + ClipUniforms + @"
void fragment() {
    COLOR = yio_vertex_color * texture(TEXTURE, UV);
" + ClipApply + @"
}
";

        const string SdfCode = @"
shader_type canvas_item;
" + ClipUniforms + GradCommon + @"
uniform bool glyph_background = false;
uniform float gradient_scale = 13.0;
uniform float face_dilate = 0.0;
uniform float outline_width = 0.0;
uniform vec4 outline_color = vec4(0.0);
uniform vec4 underlay_offset0 = vec4(0.0); uniform float underlay_softness0 = 0.0; uniform vec4 underlay_color0 = vec4(0.0);
uniform vec4 underlay_offset1 = vec4(0.0); uniform float underlay_softness1 = 0.0; uniform vec4 underlay_color1 = vec4(0.0);
uniform vec4 underlay_offset2 = vec4(0.0); uniform float underlay_softness2 = 0.0; uniform vec4 underlay_color2 = vec4(0.0);
uniform float glow_power = 0.0;
uniform vec4 glow_color = vec4(0.0);
uniform float blur_width = 0.0;
void fragment() {
    vec4 vcol = yio_vertex_color;
    if (glyph_background) {
        vec4 bg = grad_sample(yio_local_pos);
        float behind = bg.a * (1.0 - vcol.a);
        float alpha = vcol.a + behind;
        vcol = vec4((vcol.rgb * vcol.a + bg.rgb * behind) / max(alpha, 1e-6), alpha);
    }
    float d = texture(TEXTURE, UV).r;
    vec2 uv_dx = dFdx(UV);
    vec2 uv_dy = dFdy(UV);
    float px_size = inversesqrt(abs(uv_dx.x * uv_dy.y - uv_dx.y * uv_dx.x));
    float tex_w = 1.0 / TEXTURE_PIXEL_SIZE.x;
    float scale = px_size * (1.3333 * gradient_scale) / tex_w;
    float edge = (d - 0.5) * scale + face_dilate * 0.5 * scale;
    float face_soft = max(blur_width, 1.0);
    float face = clamp(edge / face_soft + 0.5, 0.0, 1.0);
    vec3 rgb = vcol.rgb;
    float a = face * vcol.a;
    // 在反向偏移处采样，阴影落在正偏移方向。
    if (underlay_color0.a > 0.001) {
        vec2 off_uv = underlay_offset0.x * uv_dx + underlay_offset0.y * uv_dy;
        float dd = texture(TEXTURE, UV - off_uv).r;
        float de = (dd - 0.5) * scale + face_dilate * 0.5 * scale;
        float usoft = max(underlay_softness0, 1.0);
        float um = clamp(de / usoft + 0.5, 0.0, 1.0);
        float ua = underlay_color0.a * um;
        rgb = mix(rgb, underlay_color0.rgb, ua * (1.0 - a));
        a += ua * (1.0 - a);
    }
    if (underlay_color1.a > 0.001) {
        vec2 off_uv = underlay_offset1.x * uv_dx + underlay_offset1.y * uv_dy;
        float dd = texture(TEXTURE, UV - off_uv).r;
        float de = (dd - 0.5) * scale + face_dilate * 0.5 * scale;
        float usoft = max(underlay_softness1, 1.0);
        float um = clamp(de / usoft + 0.5, 0.0, 1.0);
        float ua = underlay_color1.a * um;
        rgb = mix(rgb, underlay_color1.rgb, ua * (1.0 - a));
        a += ua * (1.0 - a);
    }
    if (underlay_color2.a > 0.001) {
        vec2 off_uv = underlay_offset2.x * uv_dx + underlay_offset2.y * uv_dy;
        float dd = texture(TEXTURE, UV - off_uv).r;
        float de = (dd - 0.5) * scale + face_dilate * 0.5 * scale;
        float usoft = max(underlay_softness2, 1.0);
        float um = clamp(de / usoft + 0.5, 0.0, 1.0);
        float ua = underlay_color2.a * um;
        rgb = mix(rgb, underlay_color2.rgb, ua * (1.0 - a));
        a += ua * (1.0 - a);
    }
    if (outline_width > 0.001) {
        float half_w = outline_width * 0.5;
        float cov = clamp(half_w + 0.5 - abs(edge), 0.0, 1.0);
        float oa = cov * outline_color.a;
        rgb = mix(rgb, outline_color.rgb, oa);
        rgb = mix(rgb, outline_color.rgb, oa * (1.0 - a));
        a += oa * (1.0 - a) * clamp(0.5 - edge, 0.0, 1.0);
    }
    if (glow_color.a > 0.001) {
        float out_dist = max(-edge, 0.0);
        float glow_ext = max(glow_power, 1.0);
        float gm = pow(clamp(1.0 - out_dist / glow_ext, 0.0, 1.0), 2.0);
        float ga = gm * glow_color.a;
        rgb = mix(rgb, glow_color.rgb, ga * (1.0 - a));
        a += ga * (1.0 - a);
    }
    COLOR = vec4(rgb, a);
" + ClipApply + @"
}
";

        const string BgCode = @"
shader_type canvas_item;
" + ClipUniforms + @"
void fragment() {
    vec4 vcol = yio_vertex_color;
    vec4 tex = texture(TEXTURE, UV);
    float bg_a = tex.a + vcol.a * (1.0 - tex.a);
    vec3 bg_rgb = (tex.rgb * tex.a + vcol.rgb * vcol.a * (1.0 - tex.a)) / max(bg_a, 1e-6);
    COLOR = vec4(bg_rgb, bg_a);
" + ClipApply + @"
}
";

        const string UnlitCfCode = @"
shader_type canvas_item;
" + ClipUniforms + CfUniforms + @"
void fragment() {
    COLOR = yio_vertex_color * texture(TEXTURE, UV);
" + CfApply + ClipApply + @"
}
";

        const string BgCfCode = @"
shader_type canvas_item;
" + ClipUniforms + CfUniforms + @"
void fragment() {
    vec4 vcol = yio_vertex_color;
    vec4 tex = texture(TEXTURE, UV);
    float bg_a = tex.a + vcol.a * (1.0 - tex.a);
    vec3 bg_rgb = (tex.rgb * tex.a + vcol.rgb * vcol.a * (1.0 - tex.a)) / max(bg_a, 1e-6);
    COLOR = vec4(bg_rgb, bg_a);
" + CfApply + ClipApply + @"
}
";

        // 阴影的 UV 表示顶点相对形状中心的像素偏移。
        const string ShadowCode = @"
shader_type canvas_item;
" + ClipUniforms + @"
uniform vec4 shadow_half_size = vec4(0.0);
uniform float shadow_radius = 0.0;
uniform float shadow_sigma = 0.0;
uniform float shadow_inset = 0.0;
float erfc_approx(float x) {
    float z = abs(x);
    float t = 1.0 / (1.0 + 0.3275911 * z);
    float r = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    float y = exp(-z * z) * r;
    return (x >= 0.0) ? y : 2.0 - y;
}
void fragment() {
    vec2 p = UV;
    float qx = abs(p.x) - shadow_half_size.x + shadow_radius;
    float qy = abs(p.y) - shadow_half_size.y + shadow_radius;
    float shadow_sdf = length(max(vec2(qx, qy), vec2(0.0))) + min(max(qx, qy), 0.0) - shadow_radius;
    float sig = max(shadow_sigma, 0.0001);
    float ind = 0.5 * erfc_approx(shadow_sdf / (sig * 1.41421356));
    float a_out = (shadow_inset > 0.5) ? (1.0 - ind) : ind;
    COLOR = vec4(COLOR.rgb, COLOR.a * a_out);
" + ClipApply + @"
}
";

        // 渐变的 UV 是盒内像素坐标。色标按预乘颜色插值，未用的槽填末色。
        const string GradCommon = @"
uniform float grad_kind = 0.0;
uniform vec4 grad_geom = vec4(1.0, 0.0, 0.0, 1.0);   // linear: (dir.xy, t0, inv_span)
uniform vec4 grad_geom2 = vec4(0.0, 0.0, 1.0, 1.0);  // radial: (center.xy, radii.xy)
uniform vec4 grad_stop0 = vec4(1.0); uniform float grad_pos0 = 0.0;
uniform vec4 grad_stop1 = vec4(1.0); uniform float grad_pos1 = 1.0;
uniform vec4 grad_stop2 = vec4(1.0); uniform float grad_pos2 = 1.0;
uniform vec4 grad_stop3 = vec4(1.0); uniform float grad_pos3 = 1.0;
uniform vec4 grad_stop4 = vec4(1.0); uniform float grad_pos4 = 1.0;
uniform vec4 grad_stop5 = vec4(1.0); uniform float grad_pos5 = 1.0;
uniform vec4 grad_stop6 = vec4(1.0); uniform float grad_pos6 = 1.0;
uniform vec4 grad_stop7 = vec4(1.0); uniform float grad_pos7 = 1.0;
vec4 grad_sample(vec2 p) {
    float gt;
    if (grad_kind > 0.5) {
        vec2 gd = (p - grad_geom2.xy) / max(grad_geom2.zw, vec2(1e-4, 1e-4));
        gt = length(gd);
    } else {
        gt = clamp((dot(p, grad_geom.xy) - grad_geom.z) * grad_geom.w, 0.0, 1.0);
    }
    vec4 stops[8];
    float poss[8];
    stops[0] = grad_stop0; poss[0] = grad_pos0;
    stops[1] = grad_stop1; poss[1] = grad_pos1;
    stops[2] = grad_stop2; poss[2] = grad_pos2;
    stops[3] = grad_stop3; poss[3] = grad_pos3;
    stops[4] = grad_stop4; poss[4] = grad_pos4;
    stops[5] = grad_stop5; poss[5] = grad_pos5;
    stops[6] = grad_stop6; poss[6] = grad_pos6;
    stops[7] = grad_stop7; poss[7] = grad_pos7;
    vec4 gv = stops[0];
    for (int s = 0; s < 7; s++) {
        if (gt >= poss[s] && gt < poss[s + 1]) {
            float gf = clamp((gt - poss[s]) / max(poss[s + 1] - poss[s], 1e-5), 0.0, 1.0);
            vec4 gpa = vec4(stops[s].rgb * stops[s].a, stops[s].a);
            vec4 gpb = vec4(stops[s + 1].rgb * stops[s + 1].a, stops[s + 1].a);
            vec4 gpm = mix(gpa, gpb, gf);
            gv = vec4(gpm.rgb / max(gpm.a, 1e-4), gpm.a);
        }
    }
    if (gt >= poss[7]) gv = stops[7];
    return gv;
}
";
        const string GradientCode = @"
shader_type canvas_item;
" + ClipUniforms + GradCommon + @"
void fragment() {
    vec4 vcol = yio_vertex_color;
    vec4 gv = grad_sample(UV);
    float g_a = gv.a + vcol.a * (1.0 - gv.a);
    vec3 g_rgb = (gv.rgb * gv.a + vcol.rgb * vcol.a * (1.0 - gv.a)) / max(g_a, 1e-6);
    COLOR = vec4(g_rgb, g_a);
" + ClipApply + @"
}
";
        const string GradientCfCode = @"
shader_type canvas_item;
" + ClipUniforms + GradCommon + CfUniforms + @"
void fragment() {
    vec4 vcol = yio_vertex_color;
    vec4 gv = grad_sample(UV);
    float g_a = gv.a + vcol.a * (1.0 - gv.a);
    vec3 g_rgb = (gv.rgb * gv.a + vcol.rgb * vcol.a * (1.0 - gv.a)) / max(g_a, 1e-6);
    COLOR = vec4(g_rgb, g_a);
" + CfApply + ClipApply + @"
}
";

        readonly Shader[] _shaders = new Shader[9];
        readonly Dictionary<(int prog, uint ctx), Rid> _cache = new();
        readonly Dictionary<uint, ClipArrays> _clipByCtx = new();
        // 节点独占的效果材质也要随祖先裁剪链和视口适配更新。
        readonly Dictionary<Rid, uint> _itemMats = new();

        sealed class ClipArrays
        {
            public Vector4[] F0 = new Vector4[MaxEntries];
            public Vector4[] F1 = new Vector4[MaxEntries];
            public Vector4[] Rect = new Vector4[MaxEntries];
            public Vector4[] R0 = new Vector4[MaxEntries];
            public Vector4[] R1 = new Vector4[MaxEntries];
            public Vector4[] Circ = new Vector4[MaxEntries];
            public Vector4[] Poly = new Vector4[MaxEntries * PolyVec4PerEntry];
            public int Count;
        }

        public GodotMaterialCache()
        {
            string[] codes = { UnlitCode, SdfCode, BgCode, UnlitCfCode, BgCfCode, ShadowCode, GradientCode, GradientCfCode, RoundedFillCode };
            for (int i = 0; i < codes.Length; i++)
                _shaders[i] = new Shader { Code = codes[i] };
        }

        public Shader GetShader(int program) =>
            (program >= 0 && program < _shaders.Length) ? _shaders[program] : _shaders[0];

        /// <summary>返回按着色程序和裁剪上下文共享的材质。上下文 0 表示没有裁剪。</summary>
        public Rid Get(int program, uint maskContext)
        {
            var key = (program, maskContext);
            if (_cache.TryGetValue(key, out var rid)) return rid;
            rid = RenderingServer.MaterialCreate();
            RenderingServer.MaterialSetShader(rid, GetShader(program).GetRid());
            if (maskContext > 0 && _clipByCtx.TryGetValue(maskContext, out var c))
                ApplyClip(rid, c);
            _cache[key] = rid;
            return rid;
        }

        /// <summary>创建独占效果材质，节点销毁或更换材质时应调用 ReleaseItemMaterial。</summary>
        public Rid CreateItemMaterial(int program, uint maskContext)
        {
            Rid rid = RenderingServer.MaterialCreate();
            RenderingServer.MaterialSetShader(rid, GetShader(program).GetRid());
            if (maskContext > 0 && _clipByCtx.TryGetValue(maskContext, out var c))
                ApplyClip(rid, c);
            _itemMats[rid] = maskContext;
            return rid;
        }

        public void ReleaseItemMaterial(Rid mat)
        {
            if (!mat.IsValid) return;
            _itemMats.Remove(mat);
            RenderingServer.FreeRid(mat);
        }

        public void SetClipEntries(uint maskContext, List<ClipEntryView> entries)
        {
            var c = new ClipArrays();
            int n = Mathf.Min(entries.Count, MaxEntries);
            for (int e = 0; e < n; e++)
            {
                var en = entries[e];
                // 两个 w 分量分别编码形状和矩形裁剪，两种裁剪可以同时生效。
                float shapeKind = !en.HasShape ? 0f : (en.ShapeKind == 1 ? 2f : 1f);
                float rectKind = !en.HasRect ? 0f : (en.HasRadii ? 2f : 1f);
                c.F0[e] = new Vector4(en.A, en.C, en.Tx, shapeKind);
                c.F1[e] = new Vector4(en.B, en.D, en.Ty, rectKind);
                c.Rect[e] = new Vector4(en.W, en.H, en.Poly.Length, 0f);
                // 每个角使用一对半径，从左上角开始顺时针排列。
                c.R0[e] = new Vector4(en.Radii[0].X, en.Radii[0].Y, en.Radii[1].X, en.Radii[1].Y);
                c.R1[e] = new Vector4(en.Radii[2].X, en.Radii[2].Y, en.Radii[3].X, en.Radii[3].Y);
                c.Circ[e] = new Vector4(en.CircleCx, en.CircleCy, en.CircleR, 0f);
                int slot = e * PolyVec4PerEntry;
                for (int k = 0; k + 1 < en.Poly.Length && k < PolyVec4PerEntry * 2; k += 2)
                    c.Poly[slot + k / 2] = new Vector4(en.Poly[k].X, en.Poly[k].Y, en.Poly[k + 1].X, en.Poly[k + 1].Y);
                // 补齐最后一对顶点，着色器按实际顶点数判定包含关系。
                if ((en.Poly.Length & 1) == 1 && en.Poly.Length <= PolyVec4PerEntry * 2)
                {
                    var last = en.Poly[en.Poly.Length - 1];
                    c.Poly[slot + (en.Poly.Length - 1) / 2] = new Vector4(last.X, last.Y, last.X, last.Y);
                }
            }
            c.Count = n;
            _clipByCtx[maskContext] = c;
            foreach (var kv in _cache)
                if (kv.Key.ctx == maskContext) ApplyClip(kv.Value, c);
            foreach (var kv in _itemMats)
                if (kv.Value == maskContext) ApplyClip(kv.Key, c);
        }

        void ApplyClip(Rid mat, ClipArrays c)
        {
            RenderingServer.MaterialSetParam(mat, "clip_frame0", c.F0);
            RenderingServer.MaterialSetParam(mat, "clip_frame1", c.F1);
            RenderingServer.MaterialSetParam(mat, "clip_rect", c.Rect);
            RenderingServer.MaterialSetParam(mat, "clip_radii0", c.R0);
            RenderingServer.MaterialSetParam(mat, "clip_radii1", c.R1);
            RenderingServer.MaterialSetParam(mat, "clip_circle", c.Circ);
            RenderingServer.MaterialSetParam(mat, "clip_poly", c.Poly);
            RenderingServer.MaterialSetParam(mat, "clip_count", (float)c.Count);
        }

        public void Clear()
        {
            foreach (var kv in _cache)
                if (kv.Value.IsValid) RenderingServer.FreeRid(kv.Value);
            _cache.Clear();
            foreach (var kv in _itemMats)
                if (kv.Key.IsValid) RenderingServer.FreeRid(kv.Key);
            _itemMats.Clear();
            _clipByCtx.Clear();
            for (int i = 0; i < _shaders.Length; i++)
            {
                _shaders[i]?.Dispose();
                _shaders[i] = null;
            }
        }
    }
}
