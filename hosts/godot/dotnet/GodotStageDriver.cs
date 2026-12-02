using System;
using System.IO;
using Godot;

namespace Yio
{
    public partial class GodotStageDriver : Godot.Node
    {
        /// <summary>资源目录留空时，从项目中的 active.json 读取当前构建目录。</summary>
        [Export] public string BundlesRoot = "";

        GodotMaterialCache _materials;
        GodotYioBackend _backend;
        GodotInputCollector _input;
        GodotTextInput _textInput;
        YioHost _host;
        string _root;
        bool _viewportPages;
        Rid _canvas;
        float _designW, _designH;
        uint _modeU32;
        float _keyboardPan;
        Transform2D _baseTransform = Transform2D.Identity;
        Vector2I _compositeTargetSize;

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

            RuntimeManifest runtime = null;
            string runtimeJson = ReadTextFile("yio.runtime.json");
            if (!string.IsNullOrEmpty(runtimeJson))
            {
                try { runtime = RuntimeManifest.ParseRuntime(runtimeJson); }
                catch (Exception e)
                {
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
            _viewportPages = runtime?.page_layout == "viewport";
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

            _host.MissingGlyphReport += msg => GD.PrintErr($"[Yio] missing glyphs (tofu):\n{msg}");
            _host.RuntimeWarning += msg => GD.PrintErr($"[Yio] {msg}");

            _canvas = RenderingServer.CanvasCreate();
            RenderingServer.ViewportAttachCanvas(GetViewport().GetViewportRid(), _canvas);
            _input = new GodotInputCollector();
            _textInput = new GodotTextInput(this);
            _backend.SetRuntimeRoot(_canvas, _input);

            _designW = designW; _designH = designH;
            _modeU32 = Yio.Bindings.YioAdaptMode.FromString(runtime?.match_mode) ?? 0u;
            GetViewport().SizeChanged += RecomputeAdaptation;
            RecomputeAdaptation();

            var boot = new YioBootstrapper(_host, new BundlesLoadSource(this),
                msg => GD.PrintErr($"[GodotStageDriver] {msg}"));
            var bootResult = runtime != null ? boot.Boot(runtime) : null;

            _backend.InitSprites(bootResult?.Atlases, pageName =>
            {
                var bytes = ReadBytesFile($"atlas/{pageName}");
                using var img = new Godot.Image();
                return bytes != null && img.LoadPngFromBuffer(bytes) == Error.Ok ? ImageTexture.CreateFromImage(img) : null;
            });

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

        readonly System.Collections.Generic.HashSet<Godot.Key> _modalKeys = new();

        public override void _Input(InputEvent @event)
        {
            if (_input == null || !IsInputOwner()) return;
            bool modal = _host.HasModalInput;
            bool captured = false;
            if (@event is InputEventKey key)
            {
                if (key.Pressed && modal) _modalKeys.Add(key.Keycode);
                if (!key.Pressed) captured = _modalKeys.Remove(key.Keycode);
            }
            if (modal || captured) GetViewport().SetInputAsHandled();
            if (_textInput?.HandleInput(@event) == true) return;
            _input?.OnInputEvent(@event);
        }

        public void SetImePreedit(string text) => _textInput?.SetPreedit(text ?? "");

        public override void _Notification(int what)
        {
            if (what == NotificationOsImeUpdate && _ownsInput)
                _textInput?.SetPreedit(DisplayServer.ImeGetText(), DisplayServer.ImeGetSelection().X);
            if (what == NotificationWMWindowFocusOut) { _modalKeys.Clear(); _input?.CancelTouches(); _textInput?.Release(); }
            if (what == NotificationWMSizeChanged)
                RecomputeAdaptation();
        }

        /// <summary>更改适配模式，同时更新输入坐标和画布尺寸。</summary>
        public bool SetAdaptMode(string mode)
        {
            var m = Yio.Bindings.YioAdaptMode.FromString(mode);
            if (!m.HasValue) return false;
            _modeU32 = m.Value;
            RecomputeAdaptation();
            return true;
        }

        // 无窗口模式的 64×64 占位视口使用设计尺寸。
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
            _baseTransform = new Transform2D(
                new Vector2(r.scale, 0f), new Vector2(0f, r.scale), new Vector2(r.offset_x, r.offset_y));
            LayoutSize = new Vector2(r.root_w,r.root_h);
            _compositeTargetSize = (Vector2I)vpSize.Ceil();
            ApplyCanvasTransform();
            if (!_host.SetRootSize(r.root_w, r.root_h) || !_host.SetSafeArea(r.scale, r.offset_x, r.offset_y, safeX, safeY, safeW, safeH))
                GD.PrintErr($"[GodotStageDriver] set_root_size({r.root_w},{r.root_h}) rejected");
        }

        internal void KeepCaretAboveKeyboard(Vector2 caret, int keyboardHeight)
        {
            float pan = 0f;
            if (keyboardHeight > 0)
            {
                var window = GetWindow();
                int screen = window.CurrentScreen;
                float keyboardTop = DisplayServer.ScreenGetPosition(screen).Y + DisplayServer.ScreenGetSize(screen).Y - keyboardHeight;
                var toScreen = GetViewport().GetScreenTransform();
                float visibleBottom = (toScreen.AffineInverse() * new Vector2(window.Position.X, keyboardTop)).Y;
                float caretBottom = (_baseTransform * caret).Y;
                pan = Mathf.Max(0, caretBottom + 8f * _baseTransform.X.X - visibleBottom);
            }
            if (Mathf.IsEqualApprox(pan, _keyboardPan)) return;
            _keyboardPan = pan;
            ApplyCanvasTransform();
        }

        void ApplyCanvasTransform()
        {
            var transform = _baseTransform;
            transform.Origin -= new Vector2(0, _keyboardPan);
            LayoutTransform = transform;
            _input.MapScale = transform.X.X;
            _input.MapOffX = transform.Origin.X;
            _input.MapOffY = transform.Origin.Y;
            RenderingServer.ViewportSetCanvasTransform(GetViewport().GetViewportRid(), _canvas, transform);
            _backend.SetCompositeTarget(_canvas, GetViewport().GetViewportRid(), transform.Origin, transform.X.X, _compositeTargetSize);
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

        /// <summary>从已加载的包实例化组件，失败时记录错误并返回 null。</summary>
        public Container Instantiate(string pkgName, string compPath)
        {
            try { return _host.Instantiate(pkgName, compPath, _viewportPages); }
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
