using System;
using System.Buffers;
using System.Runtime.InteropServices;
using Godot;
using Yio.Bindings;

namespace Yio
{
    public sealed unsafe class GodotYioBackend : YioBackend, IDisposable
    {
        readonly MirrorPool _pool = new();
        readonly GodotMirrorHost _mirror;
        internal readonly GodotSpriteResolver Sprites = new();
        Rid _canvas;
        GodotInputCollector _input;
        byte[] _frameBuf;
        uint _lastFfiPanicCount;
        // 后端持有并释放字体页的 ImageTexture，解析器只保存 RID。
        readonly System.Collections.Generic.Dictionary<uint, ImageTexture> _fontPages = new();

        public GodotYioBackend(GodotMaterialCache materials)
        {
            _mirror = new GodotMirrorHost(materials, Sprites);
        }

        /// <summary>应在同步第一帧前设置舞台画布和输入源。</summary>
        public void SetRuntimeRoot(Rid canvas, GodotInputCollector input)
        {
            _canvas = canvas;
            _input = input;
        }

        public void InitSprites(System.Collections.Generic.List<AtlasManifest> atlases,
            Func<string, ImageTexture> loadPage) =>
            Sprites.Init(atlases, loadPage);

        public override void CollectInput(IntPtr stage)
        {
            _input?.Collect(stage);
        }

        public override void SyncFrame(IntPtr stage, IntPtr framePtr, int frameLen)
        {
            WarnOnNativePanic();
            if (framePtr == IntPtr.Zero || frameLen <= 0 || !_canvas.IsValid) return;
            StageHandle* h = (StageHandle*)stage.ToPointer();

            if (_frameBuf == null || _frameBuf.Length < frameLen)
            {
                if (_frameBuf != null) ArrayPool<byte>.Shared.Return(_frameBuf);
                _frameBuf = ArrayPool<byte>.Shared.Rent(frameLen);
            }
            Marshal.Copy(framePtr, _frameBuf, 0, frameLen);
            var blob = new FrameBlob(_frameBuf, frameLen);

            SyncFontAtlas(h);
            _pool.Sync(blob, _canvas, _mirror);
        }

        void WarnOnNativePanic()
        {
            uint count = Native.yio_ffi_panic_count();
            if (count == _lastFfiPanicCount) return;
            GD.PrintErr($"[Yio] native panic caught by FFI guard (total {count}); frame state may be inconsistent");
            _lastFfiPanicCount = count;
        }

        // 字形图集为单通道距离值，上传为 R8 纹理。
        unsafe void SyncFontAtlas(StageHandle* h)
        {
            FontAtlasSync.Pull(
                (buf, cap) => (int)Native.yio_stage_font_atlas_dirty_pages(h, buf, cap),
                (page, w, ph, buf, cap) => (int)Native.yio_stage_font_atlas_page(h, page, w, ph, buf, cap),
                () => Native.yio_stage_font_atlas_clear_dirty(h),
                (page, w, ph, buf, len) =>
                {
                    using var img = Godot.Image.CreateFromData((int)w, (int)ph, false, Godot.Image.Format.R8,
                        new ReadOnlySpan<byte>(buf, 0, len).ToArray());
                    if (_fontPages.TryGetValue(page, out var texture))
                    {
                        // 增量帧中的静态文字仍持有原 RID，新增字形必须更新同一纹理。
                        if (texture.GetWidth() == (int)w && texture.GetHeight() == (int)ph)
                            texture.Update(img);
                        else
                            texture.SetImage(img);
                    }
                    else
                    {
                        texture = ImageTexture.CreateFromImage(img);
                        _fontPages.Add(page, texture);
                        Sprites.RegisterFontAtlasPage(FontAtlasPath.Format(page), texture);
                    }
                },
                msg => GD.PrintErr($"[GodotYioBackend] {msg}"));
        }

        internal void SetCompositeTarget(Rid canvas, Rid viewport, Vector2 offset, float scale, Vector2I size) =>
            _mirror.Groups.SetTarget(canvas,viewport,offset,scale,size);

        internal void SetMount(uint slot, SubViewport view)
        {
            var canvas = view.World2D.Canvas;
            _pool.SetMountContainer(slot, canvas);
            SetCompositeTarget(canvas,view.GetViewportRid(),Vector2.Zero,1,view.Size);
        }
        internal void ClearMount(uint slot, Rid canvas)
        {
            _pool.ClearMountContainer(slot, _canvas, _mirror);
            _mirror.Groups.RemoveTarget(canvas);
        }

        public int ResidentAtlasPages => Sprites.PagesAlive;
        public int AtlasEvictions => Sprites.PagesEvictedTotal;
        public float AtlasIdleSeconds { get => Sprites.PageEvictionGraceSeconds; set => Sprites.PageEvictionGraceSeconds=value; }
        public int MirrorCount => _pool.Count;
        public long MeshUploads => _mirror.MeshUploads;
        public int VisibleMeshBatches => System.Linq.Enumerable.Count(_pool.Objs, o => ((IMirrorObject)o).VisuallyActive);

        public string DumpMirrorState()
        {
            var sb = new System.Text.StringBuilder();
            sb.AppendLine($"[MirrorPool] objs={_pool.Count} canvas={_canvas}");
            return sb.ToString();
        }

        public void Dispose()
        {
            _pool.Clear();
            _mirror.Dispose();
            Sprites.Clear();
            foreach (var kv in _fontPages) kv.Value?.Dispose();
            _fontPages.Clear();
            if (_frameBuf != null)
            {
                ArrayPool<byte>.Shared.Return(_frameBuf);
                _frameBuf = null;
            }
        }
    }
}
