using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using Yio.Bindings;

namespace Yio
{
    public sealed unsafe class YioHost : IDisposable
    {
        StageHandle* _stage;
        readonly UIContext _ctx;
        readonly YioBackend _backend;

        public bool IsDisposed { get; private set; }

        /// <summary>创建拥有独立资源的舞台，尺寸以设计像素计。</summary>
        public YioHost(float designW, float designH, YioBackend backend)
            : this(designW, designH, backend, IntPtr.Zero) { }

        /// <summary>使用已有资源宿主。多个舞台可共用字体及字形图集。</summary>
        public YioHost(float designW, float designH, YioBackend backend, IntPtr resourceHostHandle)
        {
            _backend = backend ?? throw new ArgumentNullException(nameof(backend));
            _stage = resourceHostHandle != IntPtr.Zero
                ? Native.yio_stage_new_bound((HostHandle*)resourceHostHandle, designW, designH)
                : Native.yio_stage_new(designW, designH);
            if (_stage == null)
                throw new InvalidOperationException(
                    $"yio_stage_new({designW},{designH}, host={resourceHostHandle != IntPtr.Zero}) returned null");
            _ctx = new UIContext((IntPtr)_stage);
        }

        public UIContext Context => _ctx;

        /// <summary>光标意图由最近一次舞台更新确定。0 为箭头，1 为手型，2 为隐藏。</summary>
        public uint CursorIntent { get; private set; }

        /// <summary>首帧回放当前光标，之后只通知变化。</summary>
        public event Action<uint> CursorIntentChanged;
        uint _lastCursorIntent = uint.MaxValue;

        /// <summary>尺寸以设计像素计，在下次布局时生效。非正或非有限值返回 false。</summary>
        public bool SetRootSize(float w, float h)
        {
            if (_stage == null) return false;
            return Native.yio_stage_set_root_size(_stage, w, h) == 0;
        }

        /// <summary>安全区和偏移以左上原点的屏幕像素计。舞台据此计算 CSS 安全区变量。</summary>
        public bool SetSafeArea(float scale, float offX, float offY, float safeX, float safeY, float safeW, float safeH)
        {
            if (_stage == null) return false;
            return Native.yio_stage_set_safe_area(_stage, scale, offX, offY, safeX, safeY, safeW, safeH) == 0;
        }

        internal bool HasModalInput => _stage != null && Native.yio_stage_modal_scope(_stage, ulong.MaxValue) != ulong.MaxValue;

        internal IntPtr StagePtr => (IntPtr)_stage;

        /// <summary>只切换节点绘制行的可见性，布局和命中仍然有效。</summary>
        internal int SetNodeRenderVisible(ulong nodeId, bool visible)
        {
            if (_stage == null) return -1;
            return Native.yio_stage_set_node_visible(_stage, nodeId, visible ? (byte)1 : (byte)0);
        }

        /// <summary>非零槽位将子树交给对应挂载容器，0 恢复屏幕空间。</summary>
        internal int SetNodeMount(ulong nodeId, uint slot)
        {
            if (_stage == null) return -1;
            return Native.yio_stage_set_node_mount(_stage, nodeId, slot);
        }

        public YioBackend Backend => _backend;

        internal int SetImageTexture(ulong node, ulong texture) =>
            _stage == null ? -1 : Native.yio_stage_set_image_texture(_stage, node, texture);

        /// <summary>每个字体族和缺失字符的组合只报告一次。</summary>
        public event Action<string> MissingGlyphReport;

        public event Action<string> RuntimeWarning;

        /// <summary>推进舞台一帧。dt 以秒计，逻辑回调的样式写入先于本帧布局。</summary>
        public void Step(float dt)
        {
            if (_stage == null) return;

            _backend.CollectInput((IntPtr)_stage);

            // 清理上帧销毁的节点，避免下一次逻辑回调访问已过期的句柄。
            _ctx.PumpRemovedNodes();

            _ctx.PumpLogic(dt);

            _ctx.FlushPendingWrites();

            // 在布局前绑定新出现的行，新内容可参与同一帧的尺寸计算。
            _ctx.DrainPendingBinds();
            if (_stage == null) return;

            Native.yio_stage_tick(_stage, dt);

            _ctx.PumpAfterLayout();

            uint ci = Native.yio_stage_cursor_query(_stage);
            if (ci != _lastCursorIntent)
            {
                _lastCursorIntent = ci;
                CursorIntent = ci;
                CursorIntentChanged?.Invoke(ci);
            }

            nuint mgLen = 0;
            byte* mgPtr = Native.yio_stage_take_missing_glyphs(_stage, &mgLen);
            if (mgPtr != null)
            {
                try
                {
                    int n = checked((int)mgLen);
                    if (n > 0 && mgPtr[n - 1] == 0) n--;
                    MissingGlyphReport?.Invoke(Encoding.UTF8.GetString(mgPtr, n));
                }
                finally
                {
                    Native.yio_bytes_free(mgPtr, mgLen);
                }
            }

            nuint warnLen = 0;
            byte* warnPtr = Native.yio_stage_take_warnings(_stage, &warnLen);
            if (warnPtr != null && warnLen > 0)
            {
                int n = (int)warnLen;
                if (n > 0 && warnPtr[n - 1] == 0) n--;
                string joined = Encoding.UTF8.GetString(warnPtr, n);
                foreach (string line in joined.Split('\n'))
                {
                    if (line.Length > 0) RuntimeWarning?.Invoke(line);
                }
            }

            // 帧数据由舞台持有，须在下一次推进前同步消费。
            nuint lenRaw = 0;
            byte* ptr = Native.yio_stage_borrow_frame(_stage, &lenRaw);
            _backend.SyncFrame((IntPtr)_stage, (IntPtr)ptr, (int)lenRaw);

            nuint count = 0;
            var events = Native.yio_stage_borrow_ui_events(_stage, &count);
            _ctx._eventDemuxer.Pump(events, checked((int)count));
        }

        /// <summary>family 与页面的 font-family 对应。isDefault 将此字体设为默认字体。</summary>
        public void RegisterFont(string family, byte[] bytes, bool isDefault)
        {
            if (_stage == null) return;
            byte[] fb = Encoding.UTF8.GetBytes(family ?? "");
            fixed (byte* fp = fb, bp = bytes)
            {
                Native.yio_stage_register_font(
                    _stage, fp, (nuint)fb.Length, bp, (nuint)(bytes?.Length ?? 0),
                    isDefault ? (byte)1 : (byte)0);
            }
        }

        /// <summary>按顺序选择首个包含缺失字形的已注册字体族。空列表清除回退链。</summary>
        public void SetFallbackFamilies(IEnumerable<string> families)
        {
            if (_stage == null) return;
            string text = families == null ? "" : string.Join("\n", families);
            byte[] tb = Encoding.UTF8.GetBytes(text);
            fixed (byte* tp = tb)
            {
                Native.yio_stage_set_fallback_families(_stage, tp, (nuint)tb.Length);
            }
        }

        /// <summary>注册图片的原始像素尺寸，供布局计算固有大小。</summary>
        public void SetImageSizes(string[] paths, uint[] ws, uint[] hs)
        {
            if (_stage == null || paths == null || paths.Length == 0) return;
            if (ws == null || ws.Length < paths.Length)
                throw new ArgumentException("Each image path requires a width.", nameof(ws));
            if (hs == null || hs.Length < paths.Length)
                throw new ArgumentException("Each image path requires a height.", nameof(hs));

            int byteCount = paths.Length; // One NUL terminator per path.
            foreach (string path in paths)
                byteCount = checked(byteCount + Encoding.UTF8.GetByteCount(path ?? ""));
            var bytes = new byte[byteCount];
            var pointers = new IntPtr[paths.Length];
            fixed (byte* start = bytes)
            fixed (IntPtr* table = pointers)
            fixed (uint* widths = ws, heights = hs)
            {
                int offset = 0;
                for (int i = 0; i < paths.Length; i++)
                {
                    table[i] = (IntPtr)(start + offset);
                    offset += Encoding.UTF8.GetBytes(paths[i].AsSpan(), bytes.AsSpan(offset)) + 1;
                }
                Native.yio_stage_set_image_sizes(_stage, (byte**)table, widths, heights, (nuint)paths.Length);
            }
        }

        /// <summary>返回当前节点树的 JSON，无场景时返回空数组。</summary>
        public string DumpSceneJson()
        {
            if (_stage == null) return "[]";
            nuint len = 0;
            byte* ptr = Native.yio_stage_dump_scene(_stage, &len);
            if (ptr == null || len == 0) return "[]";
            int n = (int)len;
            var buf = new byte[n];
            Marshal.Copy((IntPtr)ptr, buf, 0, n);
            if (n > 0 && buf[n - 1] == 0) n--;
            return Encoding.UTF8.GetString(buf, 0, n);
        }

        /// <summary>按 id 或 class 的子串筛选节点树。空筛选返回全树。</summary>
        public string DumpSceneTree(string filter = null)
        {
            if (_stage == null) return "(no scene)";
            byte[] fb = string.IsNullOrEmpty(filter) ? null : Encoding.UTF8.GetBytes(filter);
            nuint len = 0;
            byte* ptr;
            fixed (byte* fp = fb)
                ptr = Native.yio_stage_dump_tree(_stage, fp, (nuint)(fb?.Length ?? 0), &len);
            if (ptr == null || len == 0) return "(no scene)";
            int n = (int)len;
            var buf = new byte[n];
            Marshal.Copy((IntPtr)ptr, buf, 0, n);
            if (n > 0 && buf[n - 1] == 0) n--;
            return Encoding.UTF8.GetString(buf, 0, n);
        }

        public void EnsureSceneRoot()
        {
            if (_stage == null) return;
            var ctx = _ctx;
            if (ctx._rootId != Node.RootSentinel) return;

            byte[] kind = Encoding.UTF8.GetBytes("div");
            ulong rootId;
            fixed (byte* kp = kind)
                rootId = Native.yio_stage_create_root(_stage, kp, (nuint)kind.Length, null, 0);
            if (rootId == Node.RootSentinel)
                throw new InvalidOperationException("create_root failed (stage disposed / kind non-UTF-8)");
            ctx._rootId = rootId;
        }

        /// <summary>从已加载包实例化组件并挂到场景根。compPath 使用去掉 .html 的组件路径。</summary>
        public Container Instantiate(string pkgName, string compPath)
            => Instantiate(pkgName, compPath, false);

        internal Container Instantiate(string pkgName, string compPath, bool viewportPage)
        {
            if (_stage == null)
                throw new InvalidOperationException("Instantiate called on disposed YioHost");
            if (string.IsNullOrEmpty(pkgName)) throw new ArgumentNullException(nameof(pkgName));
            if (string.IsNullOrEmpty(compPath)) throw new ArgumentNullException(nameof(compPath));

            EnsureSceneRoot();
            Container inst = UITemplate.DoInstantiate(_ctx, pkgName, compPath, viewportPage);

            int rc = Native.yio_stage_append_child(_stage, _ctx._rootId, inst._id);
            if (rc != 0)
                RuntimeWarning?.Invoke(
                    $"append_child(sceneRoot, {pkgName}/{compPath}) failed rc={rc} (child may have existing parent)");
            return inst;
        }

        public void Dispose()
        {
            if (_stage == null) return;
            var stage = _stage;
            _stage = null;
            IsDisposed = true;
            try { _ctx.Close(); }
            finally { Native.yio_stage_free(stage); }
        }
    }
}
