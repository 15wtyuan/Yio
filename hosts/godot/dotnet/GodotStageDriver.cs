// GodotStageDriver：Godot 场景驱动（对仗 unity YioStageDriver）。
//
// 启动序与 Unity 版同构：读 yio.runtime.json → MaterialCache/backend → YioHost →
// canvas RID 注入 → YioBootstrapper.Boot（packages→atlas→image sizes）→ InitSprites →
// RegisterFonts → EnsureSceneRoot → 消费者 Instantiate。每帧 _Process 调 host.Step
// （引擎无关驱动序：CollectInput→逻辑泵→flush→tick→borrow_frame→SyncFrame→events）。
//
// 与 Unity 版的差异：
//   - 渲染根 = Canvas RID（CanvasCreate + ViewportAttachCanvas），不建 GameObject/相机
//     （2D canvas 直投窗口；letterbox/fit 适配是后续批——首版窗口=设计分辨率 1:1）。
//   - 产物目录直读（FileAccess 绝对路径）——Unity/Godot 吃同一份 yio build 输出。
//   - ExecuteAlways/domain reload 类 Unity 生命周期坑不存在（进程退出即清）。

using System;
using System.IO;
using Godot;

namespace Yio
{
    public partial class GodotStageDriver : Godot.Node
    {
        /// <summary>
        /// 产物根目录（含 yio.runtime.json + ui/ + atlas/ + fonts/）。空 = 默认
        /// 引擎仓 showcase 产物（res:// 相对解析 —— dev 工程默认对齐 Unity 工程吃同一份）。
        /// </summary>
        [Export] public string BundlesRoot = "";

        GodotMaterialCache _materials;
        GodotYioBackend _backend;
        GodotInputCollector _input;
        GodotTextInput _textInput;
        YioHost _host;
        string _root;
        Rid _canvas;
        float _designW, _designH;   // 设计分辨率（manifest 正主；_Ready 解析存底）
        uint _modeU32;              // 适配模式（0=letterbox 1=fit-width 2=fit-height）

        public YioHost Host => _host;
        public GodotYioBackend Backend => _host != null ? _backend : null;

        public System.Collections.Generic.Dictionary<string,Func<string>> DiagnosticReadouts { get; } = new();
        Vector4? _insets;
        public Rect2 SafeViewportRect { get; private set; }
        public Vector2 LayoutSize { get; private set; }
        public Transform2D LayoutTransform { get; private set; } = Transform2D.Identity;

        public Vector2 ToViewport(Vector2 designPoint) => LayoutTransform * designPoint;
        public Vector2 ToDesign(Vector2 viewportPoint) => LayoutTransform.AffineInverse() * viewportPoint;

        public void SetSafeInsets(Vector4 insets)
        {
            if (!insets.IsFinite() || insets.X < 0 || insets.Y < 0 || insets.Z < 0 || insets.W < 0)
                throw new ArgumentOutOfRangeException(nameof(insets));
            _insets = insets;
            RecomputeAdaptation();
        }

        public void UseDisplaySafeArea()
        {
            _insets = null;
            RecomputeAdaptation();
        }

        Rect2 ViewportSafeArea(Vector2 size)
        {
            var full = new Rect2(Vector2.Zero, size);
            if (_insets is Vector4 margins)
            {
                var origin = new Vector2(margins.X,margins.Y);
                var available = size - origin - new Vector2(margins.Z,margins.W);
                return available.X > 0 && available.Y > 0 ? new Rect2(origin,available) : full;
            }
            if (!OS.HasFeature("mobile")) return full;
            var window = GetWindow();
            var windowRect = new Rect2(window.Position,window.Size);
            Rect2 safe = DisplayServer.GetDisplaySafeArea();
            var clipped = safe.Intersection(windowRect);
            if (!windowRect.HasArea() || !clipped.HasArea()) return full;
            var ratio = size/windowRect.Size;
            return new Rect2((clipped.Position-windowRect.Position)*ratio,clipped.Size*ratio);
        }

        public override void _Ready()
        {
            try
            {
                GodotNativeRuntime.EnsureLoaded();
                _root = ResolveBundlesRoot();
            }
            catch (Exception error)
            {
                GD.PushError($"Yio startup failed: {error.Message}");
                return;
            }

            // manifest 先读（设计分辨率/字体清单正主）。
            RuntimeManifest runtime = null;
            string runtimeJson = ReadTextFile("yio.runtime.json");
            if (!string.IsNullOrEmpty(runtimeJson))
            {
                try { runtime = RuntimeManifest.ParseRuntime(runtimeJson); }
                catch (Exception e)
                {
                    // 解析失败 = 产物契约破裂，阻断启动（对仗 Unity 版语义）。
                    GD.PrintErr($"[GodotStageDriver] Failed to parse yio.runtime.json — UI install aborted: {e.Message}");
                    return;
                }
            }
            else
            {
                GD.PrintErr($"[GodotStageDriver] yio.runtime.json not found under {_root} — UI install aborted");
                return;
            }

            float designW = runtime?.design?.w ?? 1920f;
            float designH = runtime?.design?.h ?? 1080f;
            _materials = new GodotMaterialCache();
            _backend = new GodotYioBackend(_materials);
            try
            {
                _host = new YioHost(designW, designH, _backend);
            }
            catch (Exception e)
            {
                GD.PrintErr($"[GodotStageDriver] YioHost construct failed: {e.Message}");
                return;
            }

            // 缺字诊断 + 运行时警告面（dev 工程恒接——对仗 Unity 的 EDITOR/DEVELOPMENT_BUILD 门）。
            _host.MissingGlyphReport += msg => GD.PrintErr($"[Yio] missing glyphs (tofu):\n{msg}");
            _host.RuntimeWarning += msg => GD.PrintErr($"[Yio] {msg}");

            // 渲染根：canvas 挂当前 viewport（design 坐标 1:1 直投——FRAGCOORD/canvas 均 y-down）。
            _canvas = RenderingServer.CanvasCreate();
            RenderingServer.ViewportAttachCanvas(GetViewport().GetViewportRid(), _canvas);
            _input = new GodotInputCollector();
            _textInput = new GodotTextInput(this);
            _backend.SetRuntimeRoot(_canvas, _input);

            // 适配（三模式策略数学在 Rust——compute_adaptation 单源）：manifest 的
            // design/match_mode 是正主。1:1 窗口时结果即恒等映射。
            _designW = designW; _designH = designH;
            _modeU32 = Yio.Bindings.YioAdaptMode.FromString(runtime?.match_mode) ?? 0u;
            GetViewport().SizeChanged += RecomputeAdaptation;
            RecomputeAdaptation();

            // 引导序列（引擎无关）：packages → atlas manifests → image sizes。
            var boot = new YioBootstrapper(_host, new BundlesLoadSource(this),
                msg => GD.PrintErr($"[GodotStageDriver] {msg}"));
            var bootResult = runtime != null ? boot.Boot(runtime) : null;

            // 图集页懒加载（atlas/{page}.png → ImageTexture）。
            _backend.InitSprites(bootResult?.Atlases, pageName =>
            {
                var bytes = ReadBytesFile($"atlas/{pageName}");
                using var img = new Godot.Image();
                return bytes != null && img.LoadPngFromBuffer(bytes) == Error.Ok ? ImageTexture.CreateFromImage(img) : null;
            });

            // manifest 字体注册（family/file/default/fallback + 回退链）。
            boot.RegisterFonts(runtime);

            RegisterLayer();
            YioInspection.Start(this);
            try { _host.EnsureSceneRoot(); }
            catch (Exception e) { GD.PrintErr($"[GodotStageDriver] {e.Message}"); }
        }

        public override void _Process(double delta)
        {
            if (_host == null) return;
            SetInputOwner(IsInputOwner());
            UpdateWorldBindings();
            _host.Step((float)delta);
            if (_ownsInput) _textInput?.Frame();
        }

        /// <summary>引擎事件 → collector 缓冲（CollectInput 帧消费；窗口 top-left y-down
        /// 与 design 同构，坐标零映射直入）。</summary>
        public override void _Input(InputEvent @event)
        {
            if (_input == null || !IsInputOwner()) return;
            if (@event is InputEventKey {Pressed:true, Unicode:>=32}) _textInput?.SetPreedit("");
            _input?.OnInputEvent(@event);
        }

        public void SetImePreedit(string text) => _textInput?.SetPreedit(text ?? "");

        public override void _Notification(int what)
        {
            // 窗口 resize → 适配重算（fit 模式画布一维随窗口流动；letterbox 黑边重居中）。
            if (what == NotificationOsImeUpdate && _ownsInput) SetImePreedit(DisplayServer.ImeGetText());
            if (what == NotificationWMWindowFocusOut) { _input?.CancelTouches(); _textInput?.Release(); }
            if (what == NotificationWMSizeChanged)
                RecomputeAdaptation();
        }

        /// <summary>
        /// 运行时切换适配模式（letterbox / fit-width / fit-height）——立即重算并喂 Stage
        /// 重排（fit 模式画布随屏幕变，vw/vh/% 当帧跟随）。对仗 Unity Driver.SetAdaptMode。
        /// 未知字符串返 false 不动现状。
        /// </summary>
        public bool SetAdaptMode(string mode)
        {
            var m = Yio.Bindings.YioAdaptMode.FromString(mode);
            if (!m.HasValue) return false;
            _modeU32 = m.Value;
            RecomputeAdaptation();
            return true;
        }

        /// <summary>
        /// 适配重算：窗口/安全区 → Rust compute_adaptation（单源）→ 三出口：canvas 变换
        ///（渲染：screen = design·scale + offset——y-down 同向无翻转，对仗 Unity root
        /// transform 的 scale+y-flip）、SetRootSize（fit 模式一维流动）、输入映射注入。
        /// headless（dummy 显示器 64x64 假窗口）无适配概念——viewport 视为设计分辨率
        /// （恒等映射；否则 fit-width 会算出 scale≈0.03，输入坐标被放大 30 倍全 miss）。
        /// </summary>
        unsafe void RecomputeAdaptation()
        {
            if (_host == null || _input == null) return;
            float dw = _designW > 0 ? _designW : 1920f;
            float dh = _designH > 0 ? _designH : 1080f;
            var vpSize = GetViewport().GetVisibleRect().Size;
            if (DisplayServer.GetName() == "headless" && vpSize == new Vector2(64,64))
                vpSize = new Vector2(dw,dh);
            if (vpSize.X <= 0 || vpSize.Y <= 0) return;
            float sw = vpSize.X, sh = vpSize.Y;
            SafeViewportRect = ViewportSafeArea(vpSize);
            float safeX = SafeViewportRect.Position.X, safeY = SafeViewportRect.Position.Y;
            float safeW = SafeViewportRect.Size.X, safeH = SafeViewportRect.Size.Y;
            var r = new Yio.Bindings.AdaptResult();
            if (Yio.Bindings.Native.yio_compute_adaptation(
                    dw, dh, sw, sh, safeX, safeY, safeW, safeH, _modeU32, &r) != 0)
            {
                GD.PrintErr("[GodotStageDriver] yio_compute_adaptation failed — keeping current mapping");
                return;
            }
            _input.MapScale = r.scale;
            _input.MapOffX = r.offset_x;
            _input.MapOffY = r.offset_y;

            // canvas 变换：design → screen（含 letterbox 偏移与缩放）。RS per-canvas 版本
            //（viewport 属性对 RS 直建 canvas 无效——GDScript 探针实验定案；item 变换与
            // canvas 变换叠加语义 screen = canvasT × itemT × vertex 已实测验证）。
            var adaptT = new Transform2D(
                new Vector2(r.scale, 0f), new Vector2(0f, r.scale),
                new Vector2(r.offset_x, r.offset_y));
            LayoutTransform = adaptT;
            LayoutSize = new Vector2(r.root_w,r.root_h);
            RenderingServer.ViewportSetCanvasTransform(GetViewport().GetViewportRid(), _canvas, adaptT);

            _materials.SetAdaptation(adaptT.Origin,r.scale);

            if (!_host.SetRootSize(r.root_w, r.root_h) || !_host.SetSafeArea(r.scale, r.offset_x, r.offset_y, safeX, safeY, safeW, safeH))
                GD.PrintErr($"[GodotStageDriver] set_root_size({r.root_w},{r.root_h}) rejected");
        }

        public override void _ExitTree()
        {
            UnregisterLayer();
            while (_worldBindings.Count > 0) _worldBindings[^1].Dispose();
            if (_host != null) GetViewport().SizeChanged -= RecomputeAdaptation;
            _textInput?.Release();
            _host?.Dispose();
            _backend?.Dispose();
            _materials?.Clear();
            if (_canvas.IsValid) RenderingServer.FreeRid(_canvas);
            _host = null;
            _backend = null;
        }

        /// <summary>页面实例化（pkg 必须已在 manifest packages 段——_Ready 已 load）。</summary>
        public Container Instantiate(string pkgName, string compPath)
        {
            try { return _host.Instantiate(pkgName, compPath); }
            catch (Exception e)
            {
                GD.PrintErr($"[GodotStageDriver] Instantiate({pkgName},{compPath}) failed: {e.Message}");
                return null;
            }
        }

        string ResolveBundlesRoot()
        {
            if (!string.IsNullOrEmpty(BundlesRoot)) return BundlesRoot.TrimEnd('/');
            const string active = "res://yio_resources/active.json";
            using var document = System.Text.Json.JsonDocument.Parse(Godot.FileAccess.GetFileAsString(active));
            var generation = document.RootElement.GetProperty("root").GetString();
            if (generation == null || !generation.StartsWith("generations/build-", StringComparison.Ordinal) || generation.Contains(".."))
                throw new InvalidDataException("Invalid Yio generation in " + active);
            return "res://yio_resources/" + generation;
        }

        // —— 产物目录加载钩子（IYioLoadSource；消费者覆写链锚点，对仗 Unity Driver virtual）——

        public virtual string ReadTextFile(string relPath)
        {
            string p = _root + "/" + relPath;
            return Godot.FileAccess.FileExists(p) ? Godot.FileAccess.GetFileAsString(p) : null;
        }

        public virtual byte[] ReadBytesFile(string relPath)
        {
            string p = _root + "/" + relPath;
            if (!Godot.FileAccess.FileExists(p)) return null;
            using var f = Godot.FileAccess.Open(p, Godot.FileAccess.ModeFlags.Read);
            return f?.GetBuffer((long)f.GetLength());
        }

        sealed class BundlesLoadSource : IYioLoadSource
        {
            readonly GodotStageDriver _d;
            public BundlesLoadSource(GodotStageDriver d) { _d = d; }
            public string ReadText(string relPath) => _d.ReadTextFile(relPath);
            public byte[] ReadBytes(string relPath) => _d.ReadBytesFile(relPath);
            public byte[] ReadPackageBytes(string pkgName) => _d.ReadBytesFile($"ui/{pkgName}.pkg.bin");
            public byte[] ReadFontBytes(string fontFile) => _d.ReadBytesFile($"fonts/{fontFile}");
        }
    }
}
