using System.Collections.Generic;
using Godot;

namespace Yio
{
    public sealed class GodotMirrorHost : IMirrorHost
    {
        internal readonly GodotMaterialCache Materials;
        internal readonly GodotSpriteResolver Sprites;
        internal readonly Rid WhiteTex;
        internal readonly GodotCompositeGroups Groups = new();
        // 纹理 RID 不持有资源引用，镜像宿主须保留并释放 ImageTexture。
        readonly ImageTexture _whiteTexOwner;

        /// <summary>同一视口内各舞台的绘制顺序偏移。</summary>
        internal int SortBase = 0;
        internal long MeshUploads;

        public GodotMirrorHost(GodotMaterialCache materials, GodotSpriteResolver sprites)
        {
            Materials = materials;
            Sprites = sprites;
            var img = Godot.Image.CreateFromData(1, 1, false, Godot.Image.Format.Rgba8,
                new byte[] { 255, 255, 255, 255 });
            _whiteTexOwner = ImageTexture.CreateFromImage(img);
            WhiteTex = _whiteTexOwner.GetRid();
        }

        public IMirrorObject CreateObject(object parent) =>
            new GodotMirrorObj(this, parent);

        public bool IsContainerAlive(object container) => container is Rid r && r.IsValid;

        public void PushClipEntries(uint clipContext, List<ClipEntryView> entries) =>
            Materials.SetClipEntries(clipContext, entries);

        public void SweepPages() => Sprites?.Sweep();
        public object UpdateCompositeGroup(FrameBlob blob,int row,object parent,ulong frame) =>
            Groups.Update(blob,row,(Rid)parent,frame);
        public void SweepCompositeGroups(ulong frame) => Groups.Sweep(frame);

        internal void Dispose()
        {
            _whiteTexOwner?.Dispose();
            Groups.Dispose();
        }
    }

    public sealed class GodotMirrorObj : IMirrorObject
    {
        readonly GodotMirrorHost _host;
        readonly Rid _item;
        readonly ArrayMesh _mesh;
        Rid _lastTex;
        Rid _parent;
        bool _visible = true;
        // 先读取帧头中的纹理和图集位置，上传网格时再用它们换算 UV。
        GodotSpriteLookup _look;
        (int AtlasIdx, int Page)? _boundPage;

        internal GodotMirrorObj(GodotMirrorHost host, object parent)
        {
            _host = host;
            _item = RenderingServer.CanvasItemCreate();
            _mesh = new ArrayMesh();
            SetParentRid((Rid)parent);
        }

        public bool VisuallyActive => _item.IsValid && _visible;

        public void StampPage()
        {
            if (_boundPage.HasValue && _host.Sprites != null)
                _host.Sprites.StampPage(_boundPage.Value);
        }

        public void SetActive(bool active)
        {
            if (_visible == active) return;
            _visible = active;
            RenderingServer.CanvasItemSetVisible(_item, active);
        }

        public void UpdateHeader(FrameBlob blob, int i, object parent)
        {
            var p = (Rid)parent;
            if (_parent != p) SetParentRid(p);

            // 局部顶点经此矩阵进入设计坐标。帧中的 (a,b)、(c,d) 对应 Godot 的两列基向量。
            RenderingServer.CanvasItemSetTransform(_item, new Transform2D(
                new Vector2(blob.Ma(i), blob.Mb(i)),
                new Vector2(blob.Mc(i), blob.Md(i)),
                new Vector2(blob.Mtx(i), blob.Mty(i))));
            RenderingServer.CanvasItemSetDrawIndex(_item, (int)blob.SortKey(i) + _host.SortBase);
            RenderingServer.CanvasItemSetModulate(_item, new Color(1f, 1f, 1f, blob.Alpha(i)));

            byte prog = blob.Program(i);
            uint maskCtx = blob.MaskContext(i);
            Rid mat;
            if (NeedsItemMaterial(blob, i, prog))
            {
                EnsureItemMaterial(prog, maskCtx);
                WriteItemParams(blob, i, prog);
                mat = _itemMat;
            }
            else
            {
                mat = _host.Materials.Get(prog, maskCtx);
            }
            RenderingServer.CanvasItemSetMaterial(_item, mat);

            _look = default;
            _boundPage = null;
            Rid tex = _host.WhiteTex;
            uint pathIdx = blob.PathIdx(i);
            if (pathIdx != 0)
            {
                string path = blob.ReadPath(pathIdx);
                if (!string.IsNullOrEmpty(path))
                {
                    _look = _host.Sprites.GetSprite(path);
                    if (_look.Found)
                    {
                        tex = _look.Tex;
                        _boundPage = _look.PageKey;
                    }
                }
            }

            // 绘制命令持有同一个网格 RID，只有更换绑定纹理才需要重建命令。
            if (_lastTex != tex)
            {
                RenderingServer.CanvasItemClear(_item);
                RenderingServer.CanvasItemAddMesh(_item, _mesh.GetRid(), null, null, tex);
                _lastTex = tex;
            }
        }


        Rid _itemMat;
        int _itemProgram;
        uint _itemClip;

        static bool NeedsItemMaterial(FrameBlob blob, int i, byte prog)
        {
            if (prog >= 3 && prog <= 7) return true;
            if (prog != 1) return false;
            float[] eb = blob.EffectBlock(i);
            for (int k = 0; k < eb.Length; k++)
                if (eb[k] != 0f) return true;
            return false;
        }

        void EnsureItemMaterial(int program, uint ctx)
        {
            if (_itemMat.IsValid && _itemProgram == program && _itemClip == ctx) return;
            if (_itemMat.IsValid) _host.Materials.ReleaseItemMaterial(_itemMat);
            _itemMat = _host.Materials.CreateItemMaterial(program, ctx);
            _itemProgram = program;
            _itemClip = ctx;
        }

        void WriteItemParams(FrameBlob blob, int i, byte prog)
        {
            Rid m = _itemMat;
            if (prog == 1)
            {
                float[] eb = blob.EffectBlock(i);
                RenderingServer.MaterialSetParam(m, "outline_width", eb[0]);
                RenderingServer.MaterialSetParam(m, "outline_color", new Color(eb[1], eb[2], eb[3], eb[4]));
                for (int s = 0; s < 3; s++)
                {
                    int b = 5 + s * 7;
                    RenderingServer.MaterialSetParam(m, $"underlay_offset{s}", new Vector4(eb[b], eb[b + 1], 0f, 0f));
                    RenderingServer.MaterialSetParam(m, $"underlay_softness{s}", eb[b + 2]);
                    RenderingServer.MaterialSetParam(m, $"underlay_color{s}", new Color(eb[b + 3], eb[b + 4], eb[b + 5], eb[b + 6]));
                }
                RenderingServer.MaterialSetParam(m, "glow_power", eb[26]);
                RenderingServer.MaterialSetParam(m, "glow_color", new Color(eb[27], eb[28], eb[29], eb[30]));
                RenderingServer.MaterialSetParam(m, "blur_width", eb[31]);
            }
            else if (prog == 3 || prog == 4)
            {
                // 每个 RGB 输出通道使用矩阵一行的 RGB 系数和第 5 项偏置。
                float[] cf = blob.ColorMatrix(i);
                RenderingServer.MaterialSetParam(m, "cf_m0", new Vector4(cf[0], cf[1], cf[2], cf[4]));
                RenderingServer.MaterialSetParam(m, "cf_m1", new Vector4(cf[5], cf[6], cf[7], cf[9]));
                RenderingServer.MaterialSetParam(m, "cf_m2", new Vector4(cf[10], cf[11], cf[12], cf[14]));
            }
            else if (prog == 5)
            {
                float[] sp = blob.ShadowParams(i);
                RenderingServer.MaterialSetParam(m, "shadow_half_size", new Vector4(sp[0], sp[1], 0f, 0f));
                RenderingServer.MaterialSetParam(m, "shadow_radius", sp[2]);
                RenderingServer.MaterialSetParam(m, "shadow_sigma", sp[3]);
                RenderingServer.MaterialSetParam(m, "shadow_inset", sp[4]);
            }
            else if (prog == 6 || prog == 7)
            {
                float[] gp = blob.GradParams(i);
                int n = Mathf.Min((int)gp[10], 8);
                if (n < 1) n = 1;
                RenderingServer.MaterialSetParam(m, "grad_kind", gp[0]);
                RenderingServer.MaterialSetParam(m, "grad_geom", new Vector4(gp[2], gp[3], gp[4], gp[5]));
                RenderingServer.MaterialSetParam(m, "grad_geom2", new Vector4(gp[6], gp[7], gp[8], gp[9]));
                int last = 12 + (n - 1) * 5;
                var lastCol = new Color(gp[last], gp[last + 1], gp[last + 2], gp[last + 3]);
                for (int s = 0; s < 8; s++)
                {
                    int b = 12 + s * 5;
                    bool used = s < n;
                    RenderingServer.MaterialSetParam(m, $"grad_stop{s}",
                        used ? new Color(gp[b], gp[b + 1], gp[b + 2], gp[b + 3]) : lastCol);
                    RenderingServer.MaterialSetParam(m, $"grad_pos{s}", used ? gp[b + 4] : 1f);
                }
            }
        }

        public void UploadMesh(FrameBlob blob, int i)
        {
            var seg = blob.ReadMesh(i);
            int vc = seg.Verts.Length;
            if (vc == 0 || seg.Idx.Length == 0) { _mesh.ClearSurfaces(); return; }
            var verts = new Vector2[vc];
            var uvs = new Vector2[vc];
            var colors = new Color[vc];
            for (int v = 0; v < vc; v++)
            {
                verts[v] = new Vector2(seg.Verts[v].X, seg.Verts[v].Y);
                uvs[v] = new Vector2(seg.Uvs[v].X, seg.Uvs[v].Y);
                colors[v] = new Color(seg.Colors[v].R, seg.Colors[v].G, seg.Colors[v].B, seg.Colors[v].A);
            }
            if (_look.Found)
            {
                float u0 = _look.UvRect.X, v0 = _look.UvRect.Y;
                float du = _look.UvRect.Z - u0, dv = _look.UvRect.W - v0;
                for (int v = 0; v < vc; v++)
                    uvs[v] = new Vector2(u0 + uvs[v].X * du, v0 + uvs[v].Y * dv);
            }
            var idx = new int[seg.Idx.Length];
            for (int k = 0; k < idx.Length; k++) idx[k] = (int)seg.Idx[k];

            var arr = new Godot.Collections.Array();
            arr.Resize((int)Mesh.ArrayType.Max);
            arr[(int)Mesh.ArrayType.Vertex] = verts;
            arr[(int)Mesh.ArrayType.TexUV] = uvs;
            arr[(int)Mesh.ArrayType.Color] = colors;
            arr[(int)Mesh.ArrayType.Index] = idx;
            _mesh.ClearSurfaces();
            _mesh.AddSurfaceFromArrays(Mesh.PrimitiveType.Triangles, arr);
            _host.MeshUploads++;
        }

        /// <summary>此后端的 CanvasItem 无需额外扩展网格包围盒。</summary>
        public void CompensateBounds(FrameBlob blob, int i) { }

        public void ReparentIfUnder(object container, object root)
        {
            var c = (Rid)container;
            if (_parent == c) SetParentRid((Rid)root);
        }

        public void Destroy()
        {
            if (_itemMat.IsValid) _host.Materials.ReleaseItemMaterial(_itemMat);
            if (_item.IsValid) RenderingServer.FreeRid(_item);
            _mesh.Dispose();
        }

        void SetParentRid(Rid parent)
        {
            _parent = parent;
            RenderingServer.CanvasItemSetParent(_item, parent);
        }
    }
}
