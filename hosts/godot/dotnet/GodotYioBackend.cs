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
        Rid _canvas;                       // 屏幕 root canvas（driver 经 SetRuntimeRoot 注入）
        GodotInputCollector _input;        // Driver 注入（事件缓冲 + 帧消费）
        byte[] _frameBuf;                  // ArrayPool 复用（同 Unity 版）
        uint _lastFfiPanicCount;           // FFI panic 兜底计数上次采样
        // 字体页纹理拥有者（resolver 只存 RID）——Dispose 时统一释放。
        readonly System.Collections.Generic.Dictionary<uint, ImageTexture> _fontPages = new();

        public GodotYioBackend(GodotMaterialCache materials)
        {
            _mirror = new GodotMirrorHost(materials, Sprites);
        }

        /// <summary>driver 注入渲染根 canvas + 输入采集器（必须在第一次 SyncFrame 前）。</summary>
        public void SetRuntimeRoot(Rid canvas, GodotInputCollector input)
        {
            _canvas = canvas;
            _input = input;
        }

        /// <summary>图集页懒加载入口（driver 经 InitSprites 注入产物目录）。</summary>
        public void InitSprites(System.Collections.Generic.List<AtlasManifest> atlases,
            Func<string, ImageTexture> loadPage) =>
            Sprites.Init(atlases, loadPage);

        /// <summary>
        /// 输入采集帧消费：collector 缓冲的指针/键盘/滚轮/文本 → set_input 系 FFI
        ///（引擎中立，collector 内直调——对仗 Unity 版四段采集）。
        /// </summary>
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
            var blob = new FrameBlob(_frameBuf);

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

        // 字体 atlas 脏页：FontAtlasSync 协议（引擎无关）→ Image R8 → ImageTexture → resolver。
        // R8 单通道是 data 格式（无 sRGB 解码），直读 raw distance——对齐 Unity R8 linear 语义。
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

        /// <summary>当前镜像渲染对象数（CI smoke 树级/投影不分叉断言用——两引擎同量级）。</summary>
        internal void SetMount(uint slot, Rid canvas) => _pool.SetMountContainer(slot, canvas);
        internal void ClearMount(uint slot) => _pool.ClearMountContainer(slot, _canvas, _mirror);

        public int ResidentAtlasPages => Sprites.PagesAlive;
        public int AtlasEvictions => Sprites.PagesEvictedTotal;
        public float AtlasIdleSeconds { get => Sprites.PageEvictionGraceSeconds; set => Sprites.PageEvictionGraceSeconds=value; }
        public int MirrorCount => _pool.Count;
        public long MeshUploads => _mirror.MeshUploads;
        public int VisibleMeshBatches => System.Linq.Enumerable.Count(_pool.Objs, o => ((IMirrorObject)o).VisuallyActive);

        /// <summary>dump 当前镜像池状态（Godot 渲染视角，批 B 验收探针用）。</summary>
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
