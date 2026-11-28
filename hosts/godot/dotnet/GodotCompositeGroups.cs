using System;
using System.Collections.Generic;
using Godot;

namespace Yio
{
    internal sealed class GodotCompositeGroups
    {
        sealed class Surface
        {
            public Rid Canvas, Viewport, Quad, Material;
            public Rect2 Rect;
            public ulong Seen;
            public Rid Parent, ParentViewport;
            public Target Mapping;
            public int Sort = -1;
            public bool Visible = true;
            public float Alpha = -1;
            public Vector4[] Rows = System.Array.Empty<Vector4>();
            public ImageTexture Lookup;
        }
        readonly record struct Target(Rid Viewport, Vector2 Offset, float Scale, Vector2I Size);
        readonly Dictionary<ulong,Surface> surfaces = new();
        readonly Dictionary<Rid,Target> targets = new();
        readonly List<ulong> expired = new();
        Shader shader;

        public void SetTarget(Rid canvas, Rid viewport, Vector2 offset, float scale, Vector2I size)
            => targets[canvas] = new Target(viewport, offset, scale, size);
        public void RemoveTarget(Rid canvas) => targets.Remove(canvas);

        public Rid Update(FrameBlob blob, int index, Rid parent, ulong frame)
        {
            var target = targets[parent];
            var id = blob.GroupId(index);
            if (!surfaces.TryGetValue(id, out var s))
            {
                shader ??= new Shader { Code = ShaderCode };
                s = new Surface { Canvas = RenderingServer.CanvasCreate(), Viewport = RenderingServer.ViewportCreate(),
                    Quad = RenderingServer.CanvasItemCreate(), Material = RenderingServer.MaterialCreate() };
                surfaces.Add(id, s);
                RenderingServer.ViewportSetTransparentBackground(s.Viewport,true);
                RenderingServer.ViewportAttachCanvas(s.Viewport,s.Canvas);
                RenderingServer.ViewportSetUpdateMode(s.Viewport,RenderingServer.ViewportUpdateMode.Always);
                RenderingServer.ViewportSetActive(s.Viewport,true);
                RenderingServer.MaterialSetShader(s.Material,shader.GetRid());
                RenderingServer.CanvasItemSetMaterial(s.Quad,s.Material);
                RenderingServer.CanvasItemSetDefaultTextureFilter(s.Quad,RenderingServer.CanvasItemTextureFilter.Nearest);
            }
            s.Seen = frame;
            var scale = target.Scale;
            var min = ((new Vector2(blob.GroupBound(index,0),blob.GroupBound(index,1))*scale + target.Offset).Floor() - Vector2.One)
                .Clamp(Vector2.Zero,target.Size);
            var max = ((new Vector2(blob.GroupBound(index,2),blob.GroupBound(index,3))*scale + target.Offset).Ceil() + Vector2.One)
                .Clamp(Vector2.Zero,target.Size);
            var size = ((Vector2I)(max-min)).Max(Vector2I.One);
            var offset = target.Offset - min;
            var rect = new Rect2(-offset / scale,(Vector2)size / scale);
            if (s.ParentViewport != target.Viewport)
                RenderingServer.ViewportSetParentViewport(s.Viewport,s.ParentViewport = target.Viewport);
            if (s.Parent != parent) RenderingServer.CanvasItemSetParent(s.Quad,s.Parent = parent);
            bool visible = min.X < max.X && min.Y < max.Y;
            if (s.Visible != visible) RenderingServer.CanvasItemSetVisible(s.Quad,s.Visible = visible);
            int sort = (int)blob.GroupSort(index);
            if (s.Sort != sort) RenderingServer.CanvasItemSetDrawIndex(s.Quad,s.Sort = sort);
            var mapping = new Target(s.Viewport,offset,scale,size);
            if (s.Mapping != mapping)
            {
                if (s.Mapping.Size != size) RenderingServer.ViewportSetSize(s.Viewport,size.X,size.Y);
                RenderingServer.ViewportSetCanvasTransform(s.Viewport,s.Canvas,new Transform2D(
                    new Vector2(scale,0),new Vector2(0,scale),offset));
                targets[s.Canvas] = s.Mapping = mapping;
            }
            if (rect != s.Rect)
            {
                RenderingServer.CanvasItemClear(s.Quad);
                RenderingServer.CanvasItemAddTextureRect(s.Quad,rect,RenderingServer.ViewportGetTexture(s.Viewport));
                s.Rect = rect;
            }
            UpdateColor(s,blob,index);
            return s.Canvas;
        }

        static readonly StringName[] Rows = {"row_r","row_g","row_b"};
        static readonly Vector4[] Identity = {new(1,0,0,0),new(0,1,0,0),new(0,0,1,0)};

        static void UpdateColor(Surface s,FrameBlob blob,int index)
        {
            float alpha = blob.GroupOpacity(index);
            if (s.Alpha != alpha) RenderingServer.MaterialSetParam(s.Material,"group_alpha",s.Alpha = alpha);
            int count = blob.GroupMatrixCount(index);
            int rows = 3 * System.Math.Max(count,1);
            bool changed = s.Rows.Length != rows;
            if (changed) s.Rows = new Vector4[rows];
            for (int r = 0; r < rows; r++)
            {
                int op = r / 3, k = (r % 3) * 5;
                var color = count == 0 ? Identity[r] : new Vector4(blob.GroupMatrix(index,op,k),
                    blob.GroupMatrix(index,op,k+1),blob.GroupMatrix(index,op,k+2),blob.GroupMatrix(index,op,k+4));
                changed |= s.Rows[r] != color;
                s.Rows[r] = color;
            }
            if (!changed) return;
            for (int i=0;i<3;i++) RenderingServer.MaterialSetParam(s.Material,Rows[i],s.Rows[i]);
            RenderingServer.MaterialSetParam(s.Material,"extra_ops",System.Math.Max(count-1,0));
            if (count <= 1) return;
            // Sample each CSS function separately: clipping a bright intermediate channel changes the next result.
            int extra = count - 1, width = 3 * ((extra + 255) / 256), height = System.Math.Min(extra,256);
            var bytes = new byte[width*height*16];
            var values = System.Runtime.InteropServices.MemoryMarshal.Cast<byte,Vector4>(bytes.AsSpan());
            for(int i=0;i<extra;i++)
                s.Rows.AsSpan(3*(i+1),3).CopyTo(values.Slice((i%256)*width+(i/256)*3,3));
            using var image = Godot.Image.CreateFromData(width,height,false,Godot.Image.Format.Rgbaf,bytes);
            if (s.Lookup == null) s.Lookup = ImageTexture.CreateFromImage(image);
            else if (s.Lookup.GetWidth()==width && s.Lookup.GetHeight()==height) s.Lookup.Update(image);
            else s.Lookup.SetImage(image);
            RenderingServer.MaterialSetParam(s.Material,"extra_rows",s.Lookup.GetRid());
        }
        const string ShaderCode = @"
shader_type canvas_item;
render_mode unshaded, blend_premul_alpha;
uniform vec4 row_r;
uniform vec4 row_g;
uniform vec4 row_b;
uniform float group_alpha;
uniform int extra_ops = 0;
uniform sampler2D extra_rows : filter_nearest, repeat_disable;
void fragment() {
    vec4 pixel = texture(TEXTURE,UV);
    vec4 color = vec4(pixel.rgb / max(pixel.a, 0.00001), 1.0);
    float alpha = pixel.a * group_alpha;
    color.rgb = clamp(vec3(dot(row_r,color), dot(row_g,color), dot(row_b,color)),0.0,1.0);
    for (int i = 0; i < extra_ops; i++) {
        ivec2 coord = ivec2((i / 256)*3, i % 256);
        color.rgb = clamp(vec3(dot(texelFetch(extra_rows,coord,0),color),
            dot(texelFetch(extra_rows,coord+ivec2(1,0),0),color),
            dot(texelFetch(extra_rows,coord+ivec2(2,0),0),color)),0.0,1.0);
    }
    COLOR = vec4(color.rgb * alpha, alpha);
}";

        public void Sweep(ulong frame)
        {
            foreach (var entry in surfaces)
                if (entry.Value.Seen != frame) expired.Add(entry.Key);
            foreach (var key in expired)
            {
                surfaces.Remove(key,out var s);
                targets.Remove(s.Canvas);
                RenderingServer.FreeRid(s.Quad);
                RenderingServer.FreeRid(s.Material);
                RenderingServer.FreeRid(s.Canvas);
                RenderingServer.FreeRid(s.Viewport);
                s.Lookup?.Dispose();
            }
            expired.Clear();
        }
        public void Dispose() { Sweep(0); shader?.Dispose(); targets.Clear(); }
    }
}
