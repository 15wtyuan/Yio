using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Godot;

namespace Yio
{
    public sealed class GodotCanvasShader : IDisposable
    {
        GodotObject binding;
        public ShaderMaterial Material { get; internal set; }

        internal GodotCanvasShader(GodotObject binding)
        {
            this.binding = binding;
            Material = binding.Get("material").As<ShaderMaterial>();
        }

        public void Dispose()
        {
            var target = binding;
            binding = null;
            Material = null;
            if (target != null && GodotObject.IsInstanceValid(target))
                target.Call("release");
        }
    }

    /// <summary>Shared Godot stage adapter backed by res://addons/yio/stage.tscn and YioRuntime.</summary>
    public partial class GodotStageDriver : Godot.Node
    {
        /// <summary>资源目录留空时，从项目中的 active.json 读取当前构建目录。</summary>
        [Export] public string BundlesRoot = "";

        protected Control stage;
        readonly Dictionary<ulong, Node> nodes = new();
        readonly HashSet<ulong> constructing = new();
        readonly List<StyleRuleEntry> activeRules = new();
        readonly Dictionary<string, Vector2I> customImageSizes = new();
        StageHostAdapter hostAdapter;
        UIContext context;
        StageHost hostView;
        StageBackend backendView;
        string bundlesRoot;
        int stageOrder;
        bool acceptsInput = true;
        bool disposed;
        float atlasIdleSeconds;
        bool atlasIdleConfigured;

        internal UIContext Context => context ?? EnsureContext();
        internal bool IsStageDisposed => disposed || stage == null || !GodotObject.IsInstanceValid(stage) || stage.IsQueuedForDeletion();

        public StageHost Host => IsStageDisposed ? null : (hostView ??= new StageHost(this));
        public StageBackend Backend => IsStageDisposed ? null : (backendView ??= new StageBackend(this));
        public Dictionary<string,Func<string>> DiagnosticReadouts { get; } = new();

        [Export] public int StageOrder
        {
            get => stage != null && GodotObject.IsInstanceValid(stage) ? stage.Get("stage_order").AsInt32() : stageOrder;
            set
            {
                stageOrder = value;
                if (stage != null && GodotObject.IsInstanceValid(stage))
                    stage.Set("stage_order", value);
            }
        }

        [Export] public bool AcceptsInput
        {
            get => stage != null && GodotObject.IsInstanceValid(stage) ? stage.Get("accepts_input").AsBool() : acceptsInput;
            set
            {
                acceptsInput = value;
                if (stage != null && GodotObject.IsInstanceValid(stage))
                    stage.Set("accepts_input", value);
            }
        }

        public Rect2 SafeViewportRect => LiveStage != null ? LiveStage.Get("safe_viewport_rect").AsRect2() : new Rect2();
        public Vector2 LayoutSize => LiveStage != null ? LiveStage.Get("layout_size").AsVector2() : Vector2.Zero;
        public Transform2D LayoutTransform => LiveStage != null ? LiveStage.Get("layout_transform").AsTransform2D() : Transform2D.Identity;

        public Vector2 ToViewport(Vector2 designPoint) =>
            LiveStage.Call("design_to_viewport", designPoint).AsVector2();

        public Vector2 ToDesign(Vector2 viewportPoint) =>
            LiveStage.Call("viewport_to_design", viewportPoint).AsVector2();

        public void SetSafeInsets(Vector4 insets)
        {
            if (!insets.IsFinite() || insets.X < 0 || insets.Y < 0 || insets.Z < 0 || insets.W < 0)
                throw new ArgumentOutOfRangeException(nameof(insets));
            LiveStage?.Call("set_safe_insets", insets);
        }

        public void UseDisplaySafeArea() => LiveStage?.Call("use_display_safe_area");

        public bool SetAdaptMode(string mode) =>
            mode != null && LiveStage != null && LiveStage.Call("set_adapt_mode", mode).AsBool();

        public void SetImePreedit(string text)
        {
            if (LiveStage == null) return;
            LiveStage.GrabFocus();
            LiveStage.Call("set_preedit", text ?? "", (text ?? "").Length);
        }

        public int WorldBindingCount => ReadResourceCount("world_bindings");
        public int ShaderBindingCount => ReadResourceCount("shader_bindings");

        public override void _Ready()
        {
            EnsureContext();
            ConfigureHeadlessViewport();
            stage = GD.Load<PackedScene>("res://addons/yio/stage.tscn").Instantiate<Control>();
            stage.Name = "Stage";
            stage.Set("page_path", "");
            stage.Set("_sync_system_cursor", true);
            stage.Set("stage_order", stageOrder);
            stage.Set("accepts_input", acceptsInput);
            AddChild(stage);
            YioInspection.Start(this);
        }

        public override void _ExitTree()
        {
            CloseStage();
        }

        /// <summary>从已构建页面包打开一页，并释放旧页节点与资源。</summary>
        public Container Instantiate(string pkgName, string compPath)
        {
            if (IsStageDisposed || !IsInsideTree() || IsQueuedForDeletion()) return null;
            EnsureContext();
            context.ResetLoadedPackages();
            var raw = stage.Call("instantiate_page", pkgName ?? "", compPath ?? "").AsGodotObject();
            if (!GodotObject.IsInstanceValid(raw)) return null;
            SyncRuntimeOverrides();
            var root = Wrap(raw) as Container;
            if (root != null) MaterializeCustomElements(raw);
            return root;
        }

        internal Container InstantiateComponent(string pkgName, string compPath)
        {
            if (IsStageDisposed || !IsInsideTree() || IsQueuedForDeletion()) return null;
            EnsureContext();
            var raw = stage.Call("instantiate_component", pkgName ?? "", compPath ?? "").AsGodotObject();
            if (!GodotObject.IsInstanceValid(raw)) return null;
            var root = Wrap(raw) as Container;
            if (root != null) MaterializeCustomElements(raw);
            return root;
        }

        /// <summary>The slot takes ownership of an unparented scene with its own current Camera3D.</summary>
        public IDisposable BindNativeScene(Yio.Image slot, Node3D content)
        {
            var raw = RequireSlotElement(slot);
            if (!AliveNode(content) || content.GetParent() != null)
                throw new ArgumentException("Supply an unparented scene instance.", nameof(content));
            var binding = LiveStage.Call("bind_native_scene", raw, content).AsGodotObject();
            if (!GodotObject.IsInstanceValid(binding))
                throw new InvalidOperationException("Cannot bind the native scene to this image slot.");
            return new GodotBindingHandle(binding);
        }

        /// <summary>Render an existing UI subtree on a billboard attached to a world node.</summary>
        public IDisposable MountInWorld(Yio.Node node, Node3D target, float pixelSize = .01f)
        {
            var raw = RequireSlotElement(node);
            if (!AliveNode(target) || !float.IsFinite(pixelSize) || pixelSize <= 0)
                throw new ArgumentException("Expected a world target and a positive pixel size.");
            var binding = LiveStage.Call("mount_in_world", raw, target, pixelSize).AsGodotObject();
            if (!GodotObject.IsInstanceValid(binding))
                throw new InvalidOperationException("Cannot mount this node in world space.");
            return new GodotBindingHandle(binding);
        }

        /// <summary>Position the UI origin at a world point projected into this viewport.</summary>
        public IDisposable FollowWorld(Yio.Node node, Node3D target, Camera3D camera, Vector2 viewportOffset = default)
        {
            var raw = RequireSlotElement(node);
            if (!AliveNode(target) || !AliveNode(camera) || camera.GetViewport() != GetViewport())
                throw new ArgumentException("The target needs a camera in this stage's viewport.");
            var binding = LiveStage.Call("follow_world", raw, target, camera, viewportOffset).AsGodotObject();
            if (!GodotObject.IsInstanceValid(binding))
                throw new InvalidOperationException("Cannot follow this world target.");
            return new GodotBindingHandle(binding);
        }

        public GodotCanvasShader BindCanvasShader(Yio.Image slot, Shader shader, Texture2D texture = null)
        {
            var raw = RequireSlotElement(slot);
            if (!GodotObject.IsInstanceValid(shader) || shader.GetMode() != Shader.Mode.CanvasItem)
                throw new ArgumentException("Expected a canvas_item shader.", nameof(shader));
            if (texture != null && !GodotObject.IsInstanceValid(texture))
                throw new ArgumentException("Expected a live texture.", nameof(texture));
            var binding = LiveStage.Call("bind_canvas_shader", raw, shader, texture).AsGodotObject();
            if (!GodotObject.IsInstanceValid(binding))
                throw new InvalidOperationException("Cannot bind the shader to this image.");
            return new GodotCanvasShader(binding);
        }

        public virtual string ReadTextFile(string relPath)
        {
            string root = ResolveBundlesRoot();
            if (string.IsNullOrEmpty(root)) return null;
            string p = root + "/" + relPath;
            return Godot.FileAccess.FileExists(p) ? Godot.FileAccess.GetFileAsString(p) : null;
        }

        public virtual byte[] ReadBytesFile(string relPath)
        {
            string root = ResolveBundlesRoot();
            if (string.IsNullOrEmpty(root)) return null;
            string p = root + "/" + relPath;
            if (!Godot.FileAccess.FileExists(p)) return null;
            using var f = Godot.FileAccess.Open(p, Godot.FileAccess.ModeFlags.Read);
            return f?.GetBuffer((long)f.GetLength());
        }

        internal void StepStage(float delta) => LiveStage?.Call("step", delta);
        internal string DumpSceneJson() => LiveStage != null ? LiveStage.Call("dump_scene_json").AsString() : "[]";
        internal uint CursorIntent
        {
            get
            {
                if (LiveStage == null) return 0u;
                var doc = LiveStage.Get("_document").AsGodotObject();
                return GodotObject.IsInstanceValid(doc) && doc.HasMethod("cursor_intent")
                    ? (uint)Math.Max(0, doc.Call("cursor_intent").AsInt64())
                    : 0u;
            }
        }
        internal Node FindNodeByHandle(ulong handle) =>
            LiveStage != null ? Wrap(LiveStage.Call("node_by_handle", (long)handle).AsGodotObject()) : null;
        internal Texture2D GlyphPageTexture(int index) =>
            LiveStage?.Call("glyph_page_texture", index).As<Texture2D>();
        internal Rect2 CursorRect(Node node)
        {
            var raw = RequireSlotElement(node);
            return raw.Call("cursor_rect").AsRect2();
        }
        internal string EditorText(NumberField field) => field.EditorText;

        internal void SetCustomImageSize(string path, Vector2I size)
        {
            customImageSizes[path] = size;
            if (!IsStageDisposed) LiveStage.Call("set_image_size", path, size);
        }

        internal int ReadResourceCount(string key)
        {
            if (LiveStage == null) return 0;
            var counts = LiveStage.Call("resource_counts").AsGodotDictionary();
            return counts.TryGetValue(key, out var val) ? val.AsInt32() : 0;
        }

        internal float AtlasIdleSeconds
        {
            get
            {
                if (LiveStage == null) return atlasIdleSeconds;
                var assets = LiveStage.Get("assets").AsGodotObject();
                return GodotObject.IsInstanceValid(assets) ? (float)assets.Get("atlas_idle_seconds").AsDouble() : atlasIdleSeconds;
            }
            set
            {
                atlasIdleSeconds = value;
                atlasIdleConfigured = true;
                if (LiveStage == null) return;
                var assets = LiveStage.Get("assets").AsGodotObject();
                if (GodotObject.IsInstanceValid(assets))
                    assets.Set("atlas_idle_seconds", value);
            }
        }

        internal void CloseStage()
        {
            if (disposed) return;
            disposed = true;
            activeRules.Clear();
            if (stage != null && GodotObject.IsInstanceValid(stage))
                stage.Call("close_page");
            // Ensure any managed wrappers that were detached before close are also retired.
            foreach (var entry in nodes.Values.ToArray())
            {
                entry.RetirePageElement();
                if (entry is CustomElement custom) custom.FireDisconnected();
            }
            nodes.Clear();
        }

        Control LiveStage => IsStageDisposed ? null : stage;

        UIContext EnsureContext()
        {
            if (context != null) return context;
            hostAdapter = new StageHostAdapter(this);
            context = new UIContext(hostAdapter);
            return context;
        }

        void EnsureRuntimeReady()
        {
            if (IsStageDisposed) throw new ObjectDisposedException(nameof(UIContext));
            if (!stage.Call("ensure_runtime").AsBool())
                throw new InvalidOperationException("Failed to initialize YioRuntime on the shared stage.");
            SyncAtlasIdle();
        }

        void SyncRuntimeOverrides()
        {
            SyncAtlasIdle();
            if (customImageSizes.Count > 0)
            {
                foreach (var (path, size) in customImageSizes)
                    stage.Call("set_image_size", path, size);
            }
            if (activeRules.Count > 0)
            {
                var sheet = stage.Get("style_sheet").AsGodotObject();
                if (GodotObject.IsInstanceValid(sheet))
                {
                    foreach (var entry in activeRules)
                        entry.Registration = sheet.Call("add", entry.Css).AsGodotObject();
                }
            }
        }

        void SyncAtlasIdle()
        {
            if (!atlasIdleConfigured || LiveStage == null) return;
            var assets = LiveStage.Get("assets").AsGodotObject();
            if (GodotObject.IsInstanceValid(assets))
                assets.Set("atlas_idle_seconds", atlasIdleSeconds);
        }

        string ResolveBundlesRoot()
        {
            if (LiveStage != null)
            {
                var assets = LiveStage.Get("assets").AsGodotObject();
                if (GodotObject.IsInstanceValid(assets))
                {
                    string assetRoot = assets.Get("root").AsString();
                    if (!string.IsNullOrEmpty(assetRoot)) return assetRoot;
                }
            }
            if (!string.IsNullOrEmpty(BundlesRoot)) return BundlesRoot.TrimEnd('/');
            if (!string.IsNullOrEmpty(bundlesRoot)) return bundlesRoot;
            const string active = "res://yio_resources/active.json";
            if (!Godot.FileAccess.FileExists(active)) return null;
            using var document = System.Text.Json.JsonDocument.Parse(Godot.FileAccess.GetFileAsString(active));
            var generation = document.RootElement.GetProperty("root").GetString();
            if (generation == null || !generation.StartsWith("generations/build-", StringComparison.Ordinal) || generation.Contains(".."))
                throw new InvalidDataException("Invalid Yio generation in " + active);
            bundlesRoot = "res://yio_resources/" + generation;
            return bundlesRoot;
        }

        void ConfigureHeadlessViewport()
        {
            if (DisplayServer.GetName() != "headless") return;
            if (GetViewport().GetVisibleRect().Size != new Vector2(64, 64)) return;
            var window = GetWindow();
            var target = ResolveHeadlessViewportSize();
            if (target.X <= 0 || target.Y <= 0) return;
            window.Size = target;
        }

        Vector2I ResolveHeadlessViewportSize()
        {
            var args = OS.GetCmdlineArgs();
            for (int i = 0; i < args.Length - 1; i++)
            {
                if (args[i] == "--resolution")
                {
                    var parts = args[i + 1].Split('x', 'X');
                    if (parts.Length == 2 && int.TryParse(parts[0], out int w) && int.TryParse(parts[1], out int h) && w > 0 && h > 0)
                        return new Vector2I(w, h);
                }
            }
            try
            {
                string runtimeJson = ReadTextFile("yio.runtime.json");
                if (!string.IsNullOrEmpty(runtimeJson))
                {
                    using var doc = System.Text.Json.JsonDocument.Parse(runtimeJson);
                    if (doc.RootElement.TryGetProperty("design", out var design))
                    {
                        int w = Mathf.RoundToInt(design.GetProperty("w").GetSingle());
                        int h = Mathf.RoundToInt(design.GetProperty("h").GetSingle());
                        if (w > 0 && h > 0) return new Vector2I(w, h);
                    }
                }
            }
            catch { }
            int pw = ProjectSettings.GetSetting("display/window/size/viewport_width", 0).AsInt32();
            int ph = ProjectSettings.GetSetting("display/window/size/viewport_height", 0).AsInt32();
            return new Vector2I(pw, ph);
        }

        static bool AliveNode(Godot.Node node) => GodotObject.IsInstanceValid(node) && !node.IsQueuedForDeletion();

        GodotObject RequireSlotElement(Node slot)
        {
            if (IsStageDisposed || slot == null || slot.IsDisposed || slot.PageElement is not Element el || el.Owner != this)
                throw new ArgumentException("Expected a live UI node owned by this stage.", nameof(slot));
            return el.RawLive;
        }

        protected Node Wrap(GodotObject element) => Wrap(element, false);

        protected Node Wrap(GodotObject element, bool absolutePanel)
        {
            if (!GodotObject.IsInstanceValid(element)) return null;
            int kindCode = element.Call("node_kind_code").AsInt32();
            if (kindCode < 0) return null;
            ulong id = element.GetInstanceId();
            if (nodes.TryGetValue(id, out var cached)) return cached;
            if (!constructing.Add(id))
                throw new InvalidOperationException("A component can look itself up from OnConnected after its constructor returns.");
            Node node;
            try
            {
                var kind = (NodeKind)kindCode;
                string customTag = kind == NodeKind.CustomElement ? element.Get("tag").AsString() : null;
                node = NodeFactory.CreateTyped(EnsureContext(), id, kind, customTag, absolutePanel);
                var binding = new Element(this, element, kind);
                node.AttachPageElement(binding);
                nodes.Add(id, node);
                element.Connect("released", Callable.From(() =>
                {
                    nodes.Remove(id);
                    node.RetirePageElement();
                    binding.Release();
                    if (node is CustomElement custom) custom.FireDisconnected();
                }));
            }
            finally { constructing.Remove(id); }
            // A connection callback may look this node up through its parent or synchronously retire it.
            if (node is CustomElement component) component.FireConnected();
            return node;
        }

        void MaterializeCustomElements(GodotObject rootElement)
        {
            if (!GodotObject.IsInstanceValid(rootElement)) return;
            var stack = new Stack<GodotObject>();
            stack.Push(rootElement);
            while (stack.Count > 0 && !IsStageDisposed)
            {
                var current = stack.Pop();
                if (!GodotObject.IsInstanceValid(current)) continue;
                int kindCode = current.Call("node_kind_code").AsInt32();
                if (kindCode < 0) continue;
                if ((NodeKind)kindCode == NodeKind.CustomElement)
                {
                    Wrap(current);
                    if (IsStageDisposed) return;
                }
                if (current.HasMethod("child_at"))
                {
                    var kids = current.Get("children").AsGodotArray();
                    for (int i = kids.Count - 1; i >= 0; i--)
                    {
                        var child = kids[i].AsGodotObject();
                        if (GodotObject.IsInstanceValid(child)) stack.Push(child);
                    }
                }
            }
        }

        sealed class StyleRuleEntry
        {
            public string Css;
            public GodotObject Registration;
        }

        sealed class GodotBindingHandle : IDisposable
        {
            GodotObject binding;
            public GodotBindingHandle(GodotObject binding) => this.binding = binding;
            public void Dispose()
            {
                var target = binding;
                binding = null;
                if (target != null && GodotObject.IsInstanceValid(target))
                    target.Call("release");
            }
        }

        sealed class StageHostAdapter(GodotStageDriver driver) : IStageHost
        {
            public bool IsDisposed => driver.IsStageDisposed;

            public Container Root
            {
                get
                {
                    if (IsDisposed) return null;
                    driver.EnsureRuntimeReady();
                    return driver.Wrap(driver.stage.Get("root").AsGodotObject()) as Container;
                }
            }

            public Node FocusedNode =>
                IsDisposed ? null : driver.Wrap(driver.stage.Get("focused_node").AsGodotObject());

            public bool IsPointerOnUI =>
                !IsDisposed && driver.stage.Get("is_pointer_on_ui").AsBool();

            public IDisposable AddStyleSheet(string css)
            {
                driver.EnsureRuntimeReady();
                var sheet = driver.stage.Get("style_sheet").AsGodotObject();
                var reg = sheet.Call("add", css).AsGodotObject();
                if (!GodotObject.IsInstanceValid(reg))
                {
                    var err = sheet.Get("last_error").AsGodotDictionary();
                    string msg = err.TryGetValue("message", out var m) ? m.AsString() : "Invalid runtime CSS.";
                    uint line = err.TryGetValue("line", out var l) ? (uint)Math.Max(0, l.AsInt64()) : 0u;
                    uint col = err.TryGetValue("column", out var c) ? (uint)Math.Max(0, c.AsInt64()) : 0u;
                    throw new UIStyleException(msg, line, col);
                }
                var entry = new StyleRuleEntry { Css = css, Registration = reg };
                driver.activeRules.Add(entry);
                return new EventRegistration(() =>
                {
                    driver.activeRules.Remove(entry);
                    var r = entry.Registration;
                    entry.Registration = null;
                    if (r != null && GodotObject.IsInstanceValid(r))
                        r.Call("dispose");
                });
            }

            public void ClearStyleSheet()
            {
                driver.activeRules.Clear();
                if (IsDisposed) return;
                var sheet = driver.stage.Get("style_sheet").AsGodotObject();
                if (GodotObject.IsInstanceValid(sheet)) sheet.Call("clear");
            }

            public TextMetrics MeasureText(string text, string fontFamily, float sizePx, float maxWidth)
            {
                driver.EnsureRuntimeReady();
                var res = driver.stage.Call("measure_text", text, fontFamily, sizePx, maxWidth).AsGodotObject();
                if (!GodotObject.IsInstanceValid(res))
                    throw new UIContractException(
                        $"MeasureText: family '{fontFamily}' is not registered or arguments are invalid.");
                return new TextMetrics(
                    (float)res.Get("w").AsDouble(),
                    (float)res.Get("h").AsDouble(),
                    (uint)Math.Max(0, res.Get("line_count").AsInt64()));
            }

            public void LoadPackage(string name, byte[] bytes)
            {
                driver.EnsureRuntimeReady();
                string err = driver.stage.Call("register_package_error", name, bytes).AsString();
                if (!string.IsNullOrEmpty(err))
                    throw new UIPackageException(err);
            }

            public void UnloadPackage(string name)
            {
                if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
                if (!driver.stage.Call("unload_package", name).AsBool())
                    throw new UIPackageException($"unload_package '{name}' failed");
            }

            public bool HasPackageTemplate(string package, string path)
            {
                if (IsDisposed) return false;
                var doc = driver.stage.Get("_document").AsGodotObject();
                return GodotObject.IsInstanceValid(doc) && doc.Call("package_has_template", package, path).AsBool();
            }

            public Container InstantiatePackage(string package, string path)
            {
                driver.EnsureRuntimeReady();
                var doc = driver.stage.Get("_document").AsGodotObject();
                long handle = doc.Call("instantiate_template", package, path).AsInt64();
                if (handle < 0) return null;
                var raw = driver.stage.Call("node_by_handle", handle).AsGodotObject();
                var root = driver.Wrap(raw) as Container;
                if (root != null) driver.MaterializeCustomElements(raw);
                return root;
            }

            public Node CreateNode(string tag, bool absolutePanel)
            {
                driver.EnsureRuntimeReady();
                var doc = driver.stage.Get("_document").AsGodotObject();
                long handle = doc.Call("create_node", tag).AsInt64();
                if (handle < 0) return null;
                var raw = driver.stage.Call("node_by_handle", handle).AsGodotObject();
                return driver.Wrap(raw, absolutePanel);
            }

            public Node Pick(YioVector2 globalPoint) =>
                IsDisposed ? null : driver.Wrap(driver.stage.Call("pick", new Vector2(globalPoint.X, globalPoint.Y)).AsGodotObject());

            public void CallLater(float seconds, Action cb)
            {
                driver.EnsureRuntimeReady();
                driver.stage.Call("call_later", seconds, Callable.From(cb));
            }

            public void CallNextFrame(Action cb)
            {
                driver.EnsureRuntimeReady();
                driver.stage.Call("call_next_frame", Callable.From(cb));
            }

            public void CallAfterLayout(Action cb)
            {
                driver.EnsureRuntimeReady();
                driver.stage.Call("call_after_layout", Callable.From(cb));
            }

            public void PumpRemovedNodes()
            {
                if (!IsDisposed) driver.stage.Call("pump_removed_nodes");
            }

            public void Dispose() => driver.CloseStage();
        }

        sealed class TemplateHandle(GodotStageDriver owner, GodotObject source) : ITemplateHandle
        {
            public string Name => GodotObject.IsInstanceValid(source) ? source.Get("name").AsString() : "";
            public bool IsSceneSubtree => GodotObject.IsInstanceValid(source) && source.Get("is_scene_subtree").AsBool();
            public ulong SourceHandle => GodotObject.IsInstanceValid(source) ? (ulong)source.Get("source_handle").AsInt64() : Node.RootSentinel;

            public Container Instantiate()
            {
                if (!GodotObject.IsInstanceValid(source) || owner.IsStageDisposed) return null;
                var raw = source.Call("instantiate").AsGodotObject();
                if (!GodotObject.IsInstanceValid(raw)) return null;
                var root = owner.Wrap(raw) as Container;
                if (root != null) owner.MaterializeCustomElements(raw);
                return root;
            }
        }

        sealed class AnimationHandleAdapter(GodotObject handle) : IAnimationHandle
        {
            bool Alive => handle != null && GodotObject.IsInstanceValid(handle);
            public string Name => Alive ? handle.Get("name").AsString() : "";
            public bool IsPlaying => Alive && handle.Get("is_playing").AsBool();
            public float Time
            {
                get => Alive ? (float)handle.Get("time").AsDouble() : 0f;
                set { if (Alive) handle.Set("time", value); }
            }
            public void Pause() { if (Alive) handle.Call("pause"); }
            public void Resume() { if (Alive) handle.Call("resume"); }
            public void Stop() { if (Alive) handle.Call("stop"); }
            public void OnStart(Action cb) { if (Alive) handle.Call("on_start", Callable.From(cb)); }
            public void OnEnd(Action cb) { if (Alive) handle.Call("on_end", Callable.From(cb)); }
            public void OnKey(float pct, Action cb) { if (Alive) handle.Call("on_key", pct, Callable.From(cb)); }
            public void OnHook(string name, Action cb) { if (Alive) handle.Call("on_hook", name, Callable.From(cb)); }
        }

        sealed class Element(GodotStageDriver stageOwner, GodotObject source, NodeKind kind) : IPageElement
        {
            GodotStageDriver owner = stageOwner;
            GodotObject element = source;
            internal GodotStageDriver Owner => owner;
            internal GodotObject RawLive => Live;
            GodotObject Live => element ?? throw new ObjectDisposedException(nameof(Node));

            internal void Release()
            {
                element = null;
                owner = null;
            }

            GodotObject RawChild(Node child)
            {
                if (child.PageElement is not Element el || el.owner != owner)
                    throw new ArgumentException("The child belongs to another UI context.", nameof(child));
                return el.Live;
            }

            public string Id => Live.Get("id").AsString();
            public Container Parent => owner.Wrap(Live.Get("parent").AsGodotObject()) as Container;
            public Node Find(string id) => owner.Wrap(Live.Call("find", id).AsGodotObject());

            public IReadOnlyList<Node> Query(string selector)
            {
                var matches = (selector == null ? Live.Call("query") : Live.Call("query", selector)).AsGodotArray();
                var result = new List<Node>(matches.Count);
                foreach (var match in matches)
                {
                    if (owner?.Wrap(match.AsGodotObject()) is Node node)
                        result.Add(node);
                }
                return result;
            }

            public YioRect LayoutRect
            {
                get
                {
                    var geom = Live.Get("geometry").AsGodotObject();
                    var rect = geom.Get("layout_rect").AsRect2();
                    return new YioRect(rect.Position.X, rect.Position.Y, rect.Size.X, rect.Size.Y);
                }
            }

            public YioRect WorldRect
            {
                get
                {
                    var rect = Live.Get("rect").AsRect2();
                    return new YioRect(rect.Position.X, rect.Position.Y, rect.Size.X, rect.Size.Y);
                }
            }

            public void GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty)
            {
                var geom = Live.Get("geometry").AsGodotObject();
                var m = geom.Call("_matrix").AsTransform2D();
                a = m.X.X; b = m.X.Y;
                c = m.Y.X; d = m.Y.Y;
                tx = m.Origin.X; ty = m.Origin.Y;
            }

            public NodeComputedStyle Computed
            {
                get
                {
                    var snap = Live.Get("computed").AsGodotObject();
                    if (!GodotObject.IsInstanceValid(snap))
                        throw new InvalidOperationException($"computed style failed for node {Live.GetInstanceId()}");
                    var display = snap.Get("display").AsString() switch
                    {
                        "flex" => DisplayMode.Flex,
                        "block" => DisplayMode.Block,
                        _ => DisplayMode.None,
                    };
                    var dir = snap.Get("flex_direction").AsString() switch
                    {
                        "row-reverse" => FlexDirection.RowReverse,
                        "column" => FlexDirection.Column,
                        "column-reverse" => FlexDirection.ColumnReverse,
                        _ => FlexDirection.Row,
                    };
                    static Overflow ParseOverflow(string s) => s switch
                    {
                        "visible" => Overflow.Visible,
                        "scroll" => Overflow.Scroll,
                        "auto" => Overflow.Auto,
                        _ => Overflow.Clip,
                    };
                    var align = snap.Get("text_align").AsString() switch
                    {
                        "center" => TextAlign.Center,
                        "right" => TextAlign.Right,
                        _ => TextAlign.Left,
                    };
                    static YioColor ToYioColor(Color c) => new(c.R, c.G, c.B, c.A);
                    var bgVar = snap.Get("background");
                    var bdVar = snap.Get("border");
                    return new NodeComputedStyle(
                        display,
                        dir,
                        ParseOverflow(snap.Get("overflow_x").AsString()),
                        ParseOverflow(snap.Get("overflow_y").AsString()),
                        ToYioColor(snap.Get("color").AsColor()),
                        bgVar.VariantType == Variant.Type.Color ? ToYioColor(bgVar.AsColor()) : null,
                        (float)snap.Get("opacity").AsDouble(),
                        bdVar.VariantType == Variant.Type.Color ? ToYioColor(bdVar.AsColor()) : null,
                        (float)snap.Get("font_size").AsDouble(),
                        snap.Get("font_weight").AsInt32(),
                        align,
                        (float)snap.Get("line_height").AsDouble(),
                        (float)snap.Get("letter_spacing").AsDouble());
                }
            }

            public string Text
            {
                get => Live.Get(TextProperty).AsString();
                set => Live.Set(TextProperty, value);
            }

            string TextProperty => kind == NodeKind.TextElement || kind == NodeKind.TextNode
                ? (Live.HasMethod("child_at") ? "text_content" : "text")
                : (Live.HasMethod("child_at") ? "text_content" : "text");

            public bool HasClass(string name) => Live.Call("has_class", name).AsBool();

            public void SetClass(string name, bool enabled)
            {
                if (!Live.Call("set_class", name, enabled).AsBool())
                    throw new ArgumentException("Invalid CSS class token.", nameof(name));
            }

            public void ReplaceClass(string oldName, string newName)
            {
                if (!Live.Call("replace_class", oldName, newName).AsBool())
                    throw new InvalidOperationException($"replace_class failed for node {Live.GetInstanceId()}");
            }

            public bool SetInlineProperty(string property, string cssValue) =>
                Live.Call("style_set_property", property, cssValue ?? "").AsBool();

            public void SetVar(string name, string value)
            {
                var style = Live.Get("style").AsGodotObject();
                if (!style.Call("set_var", name, value).AsBool())
                    throw new InvalidOperationException("set_var returned error (stale node).");
            }

            public void RemoveVar(string name)
            {
                var style = Live.Get("style").AsGodotObject();
                if (!style.Call("remove_var", name).AsBool())
                    throw new InvalidOperationException("remove_var returned error (stale node).");
            }

            public YioVector2 TransformPosition
            {
                get { var v = Live.Get("transform").AsGodotObject().Get("position").AsVector2(); return new YioVector2(v.X, v.Y); }
                set => Live.Get("transform").AsGodotObject().Set("position", new Vector2(value.X, value.Y));
            }
            public YioVector2 TransformScale
            {
                get { var v = Live.Get("transform").AsGodotObject().Get("scale").AsVector2(); return new YioVector2(v.X, v.Y); }
                set => Live.Get("transform").AsGodotObject().Set("scale", new Vector2(value.X, value.Y));
            }
            public float TransformRotation
            {
                get => (float)Live.Get("transform").AsGodotObject().Get("rotation").AsDouble();
                set => Live.Get("transform").AsGodotObject().Set("rotation", value);
            }
            public YioVector2 TransformOrigin
            {
                get { var v = Live.Get("transform").AsGodotObject().Get("origin").AsVector2(); return new YioVector2(v.X, v.Y); }
                set => Live.Get("transform").AsGodotObject().Set("origin", new Vector2(value.X, value.Y));
            }

            public bool Touchable { get => Live.Get("touchable").AsBool(); set => Live.Set("touchable", value); }
            public bool Focusable { get => Live.Get("focusable").AsBool(); set => Live.Set("focusable", value); }
            public bool Draggable { get => Live.Get("draggable").AsBool(); set => Live.Set("draggable", value); }
            public bool Disabled { get => Live.Get("disabled").AsBool(); set => Live.Set("disabled", value); }
            public void Focus() => Live.Call("focus");
            public void Blur() => Live.Call("blur");
            public void SetPointerCapture(int touchId) => Live.Call("set_pointer_capture", touchId);
            public void CancelClick(int touchId) => Live.Call("cancel_click", touchId);

            public IDisposable OnUpdate(Action<float> callback)
            {
                var sub = Live.Call("on_update", Callable.From<float>(callback)).AsGodotObject();
                return new EventRegistration(() =>
                {
                    if (sub != null && GodotObject.IsInstanceValid(sub))
                        sub.Call("dispose");
                });
            }

            public EventRegistration SubscribeClick(Action callback)
            {
                var callable = Callable.From(callback);
                if (Live.Connect("clicked", callable) != Error.Ok)
                    throw new InvalidOperationException("Could not subscribe to clicked.");
                return new EventRegistration(() =>
                {
                    if (element != null && GodotObject.IsInstanceValid(element) && element.IsConnected("clicked", callable))
                        element.Disconnect("clicked", callable);
                });
            }

            public EventRegistration SubscribeRoute(string signalName, Action<RouteEventPayload> callback, bool useCapture, bool once)
            {
                var callable = Callable.From<GodotObject>(ev =>
                {
                    var stageOwnerRef = owner;
                    if (stageOwnerRef == null || !GodotObject.IsInstanceValid(ev)) return;
                    var targetNode = stageOwnerRef.Wrap(ev.Get("target").AsGodotObject());
                    var currentNode = stageOwnerRef.Wrap(ev.Get("current_target").AsGodotObject());
                    var data = ev.Get("data").AsGodotDictionary();

                    YioVector2 pos = default, delta = default;
                    if (data.TryGetValue("position", out var pv) && pv.VariantType == Variant.Type.Vector2)
                    {
                        var v = pv.AsVector2();
                        pos = new YioVector2(v.X, v.Y);
                    }
                    if (data.TryGetValue("delta", out var dv) && dv.VariantType == Variant.Type.Vector2)
                    {
                        var v = dv.AsVector2();
                        delta = new YioVector2(v.X, v.Y);
                    }
                    int touchId = data.TryGetValue("contact", out var cv) ? cv.AsInt32() : -1;
                    int btnCode = data.TryGetValue("button", out var bv) ? bv.AsInt32() : 0;
                    var button = btnCode >= 0 && btnCode <= 2 ? (PointerButton)btnCode : PointerButton.Left;
                    int clicks = data.TryGetValue("clicks", out var clv) ? clv.AsInt32() : 1;
                    var key = data.TryGetValue("code", out var kv) ? (YioKeyCode)kv.AsInt32() : YioKeyCode.None;
                    var mods = data.TryGetValue("modifiers", out var mv) ? (KeyModifiers)mv.AsInt32() : KeyModifiers.None;

                    float floatVal = 0f;
                    string textVal = null;
                    int intVal = 0;
                    if (data.TryGetValue("value", out var vv))
                    {
                        if (vv.VariantType == Variant.Type.String) textVal = vv.AsString();
                        else if (vv.VariantType is Variant.Type.Float or Variant.Type.Int)
                        {
                            floatVal = (float)vv.AsDouble();
                            intVal = (int)vv.AsDouble();
                        }
                    }
                    if (data.TryGetValue("index", out var iv)) intVal = iv.AsInt32();
                    else if (data.TryGetValue("tag", out var tv)) intVal = (int)tv.AsInt64();
                    bool boolVal = false;
                    if (data.TryGetValue("checked", out var chv)) boolVal = chv.AsBool();
                    else if (data.TryGetValue("expanded", out var exv)) boolVal = exv.AsBool();
                    string strVal = data.TryGetValue("name", out var nv) ? nv.AsString()
                        : (data.TryGetValue("property", out var pr) ? pr.AsString() : "");
                    string hookName = data.TryGetValue("hook", out var hv) ? hv.AsString() : "";

                    callback(new RouteEventPayload(
                        targetNode, currentNode, pos, delta, button, touchId, clicks,
                        key, mods, repeat: false, floatVal, textVal, boolVal, intVal, strVal, hookName,
                        stopPropagation: () => { if (GodotObject.IsInstanceValid(ev)) ev.Call("stop_propagation"); },
                        stopImmediatePropagation: () => { if (GodotObject.IsInstanceValid(ev)) ev.Call("stop_immediate_propagation"); }));
                });
                var sub = Live.Call("on", new StringName(signalName), callable, useCapture, once).AsGodotObject();
                return new EventRegistration(() =>
                {
                    if (sub != null && GodotObject.IsInstanceValid(sub))
                        sub.Call("dispose");
                });
            }

            public void RemoveFromParent() => Live.Call("remove_from_parent");

            public void Dispose()
            {
                if (owner.stage.Call("page_root").AsGodotObject() == Live)
                    owner.stage.Call("close_page");
                else
                    Live.Call("dispose");
            }

            // Container operations
            GodotObject RuntimeDoc => owner.stage.Get("_document").AsGodotObject();
            long NativeHandle => Live.Get("_handle").AsInt64();
            bool HasContainerApi => Live.HasMethod("child_at");

            public int ChildCount => HasContainerApi
                ? Live.Get("child_count").AsInt32()
                : RuntimeDoc.Call("child_count", NativeHandle).AsInt32();
            public IReadOnlyList<Node> Children
            {
                get
                {
                    if (HasContainerApi)
                    {
                        var kids = Live.Get("children").AsGodotArray();
                        var result = new List<Node>(kids.Count);
                        foreach (var kid in kids)
                            if (owner.Wrap(kid.AsGodotObject()) is Node node)
                                result.Add(node);
                        return result;
                    }
                    var handles = RuntimeDoc.Call("child_handles", NativeHandle).AsInt64Array();
                    var list = new List<Node>(handles.Length);
                    foreach (long h in handles)
                        if (owner.FindNodeByHandle((ulong)h) is Node node)
                            list.Add(node);
                    return list;
                }
            }
            public Node GetChildAt(int index) => HasContainerApi
                ? owner.Wrap(Live.Call("child_at", index).AsGodotObject())
                : owner.FindNodeByHandle((ulong)RuntimeDoc.Call("child_at", NativeHandle, index).AsInt64());
            public int GetChildIndex(Node child) => HasContainerApi
                ? Live.Call("get_child_index", RawChild(child)).AsInt32()
                : RuntimeDoc.Call("child_index", NativeHandle, RawChild(child).Get("_handle").AsInt64()).AsInt32();
            public void AddChild(Node child)
            {
                bool ok = HasContainerApi
                    ? Live.Call("add_child", RawChild(child)).AsBool()
                    : RuntimeDoc.Call("attach_child", NativeHandle, RawChild(child).Get("_handle").AsInt64(), -1).AsBool();
                if (!ok) throw new InvalidOperationException($"append_child failed (child has existing parent?)");
            }
            public void InsertChild(Node child, int index)
            {
                bool ok = HasContainerApi
                    ? Live.Call("insert_child", RawChild(child), index).AsBool()
                    : RuntimeDoc.Call("attach_child", NativeHandle, RawChild(child).Get("_handle").AsInt64(), index).AsBool();
                if (!ok) throw new InvalidOperationException($"insert_before failed (child has existing parent?)");
            }
            public void RemoveChild(Node child)
            {
                bool ok = HasContainerApi
                    ? Live.Call("remove_child", RawChild(child)).AsBool()
                    : RuntimeDoc.Call("remove_from_parent", RawChild(child).Get("_handle").AsInt64()).AsBool();
                if (!ok) throw new InvalidOperationException("remove_child failed");
            }
            public void SetChildIndex(Node child, int index)
            {
                bool ok = HasContainerApi
                    ? Live.Call("set_child_index", RawChild(child), index).AsBool()
                    : RuntimeDoc.Call("set_child_index", NativeHandle, RawChild(child).Get("_handle").AsInt64(), index).AsBool();
                if (!ok) throw new InvalidOperationException("set_child_index failed");
            }
            public void SwapChildren(Node first, Node second)
            {
                bool ok = HasContainerApi
                    ? Live.Call("swap_children", RawChild(first), RawChild(second)).AsBool()
                    : RuntimeDoc.Call("swap_children", NativeHandle, RawChild(first).Get("_handle").AsInt64(), RawChild(second).Get("_handle").AsInt64()).AsBool();
                if (!ok) throw new InvalidOperationException("swap_children failed");
            }
            public void RestartAnimations()
            {
                if (HasContainerApi) Live.Call("restart_animations");
                else RuntimeDoc.Call("restart_animations", NativeHandle);
            }

            public YioVector2 ScrollPos
            {
                get { var v = Live.Get("scroll_position").AsVector2(); return new YioVector2(v.X, v.Y); }
            }
            public void ScrollTo(YioVector2 pos, ScrollBehavior behavior) =>
                Live.Call("scroll_to", new Vector2(pos.X, pos.Y), behavior == ScrollBehavior.Smooth ? 1 : 0);
            public int PageIndex => Live.Get("page_index").AsInt32();
            public void ScrollToPage(int index, ScrollBehavior behavior) =>
                Live.Call("scroll_to_page", index, behavior == ScrollBehavior.Smooth ? 1 : 0);

            public ITemplateHandle GetTemplate(string name)
            {
                var tpl = Live.Call("get_template", name).AsGodotObject();
                return GodotObject.IsInstanceValid(tpl) ? new TemplateHandle(owner, tpl) : null;
            }

            public IAnimationHandle Play(string name, float durationSeconds)
            {
                var anim = Live.Call("play", name, durationSeconds).AsGodotObject();
                return GodotObject.IsInstanceValid(anim) ? new AnimationHandleAdapter(anim) : null;
            }

            public void StartTween(TweenRequest req, Action<Node> onComplete)
            {
                var options = new Godot.Collections.Dictionary
                {
                    ["ease"] = (int)req.Ease,
                    ["points"] = new Vector4(req.BezierX1, req.BezierY1, req.BezierX2, req.BezierY2),
                    ["duration"] = req.Duration,
                    ["delay"] = req.Delay,
                    ["repeat"] = (long)req.Repeat,
                    ["yoyo"] = req.Yoyo,
                };
                float[] startBuf, endBuf;
                if (req.Channel == TweenChannel.BoxShadow)
                {
                    startBuf = PackShadows(req.ShadowStart);
                    endBuf = PackShadows(req.ShadowEnd);
                }
                else
                {
                    startBuf = req.Start;
                    endBuf = req.End;
                }
                var stageOwnerRef = owner;
                Callable completion = onComplete != null
                    ? Callable.From<GodotObject>(n =>
                    {
                        var wrapped = stageOwnerRef?.Wrap(n);
                        if (wrapped != null) onComplete(wrapped);
                    })
                    : default;
                Live.Call("start_tween_raw", (int)req.Channel, options, startBuf, endBuf, (long)req.Tag, completion);
            }

            static float[] PackShadows(TweenShadow[] shadows)
            {
                float[] buf = new float[shadows.Length * 9];
                for (int i = 0; i < shadows.Length; i++)
                {
                    var s = shadows[i];
                    int b = i * 9;
                    buf[b] = s.OffsetX; buf[b + 1] = s.OffsetY;
                    buf[b + 2] = s.Spread; buf[b + 3] = s.Blur;
                    buf[b + 4] = s.R; buf[b + 5] = s.G; buf[b + 6] = s.B; buf[b + 7] = s.A;
                    buf[b + 8] = s.Inset ? 1f : 0f;
                }
                return buf;
            }

            // Image / Link / CustomElement
            public string ImageSrc
            {
                get => Live.Get("src").AsString();
                set => Live.Call("set_image", value);
            }
            public string LinkHref => Live.Get("href").AsString();
            public string CustomTag => Live.Get("tag").AsString();

            // Controls
            public string ControlText
            {
                get => kind == NodeKind.NumberField ? Live.Get("editor_text").AsString() : Live.Get("value").AsString();
                set => Live.Set("value", value);
            }
            public string ControlPlaceholder
            {
                get => Live.Get("placeholder").AsString();
                set => Live.Set("placeholder", value);
            }
            public TextSelection ControlSelection
            {
                get { var s = Live.Get("selection").AsVector2I(); return new TextSelection(s.X, s.Y); }
                set => Live.Set("selection", new Vector2I(value.Start, value.End));
            }
            public bool ControlReadOnly
            {
                get => Live.Get("read_only").AsBool();
                set => Live.Set("read_only", value);
            }
            public int ControlMaxLength
            {
                get => Live.Get("max_length").AsInt32();
                set => Live.Set("max_length", value);
            }
            public float NumberValue
            {
                get => (float)Live.Get("value").AsDouble();
                set => Live.Set("value", value);
            }
            public float ControlValue
            {
                get => (float)Live.Get("value").AsDouble();
                set => Live.Set("value", value);
            }
            public float ControlMin
            {
                get => (float)Live.Get("min_value").AsDouble();
                set => Live.Set("min_value", value);
            }
            public float ControlMax
            {
                get => (float)Live.Get("max_value").AsDouble();
                set => Live.Set("max_value", value);
            }
            public float ControlStep
            {
                get => (float)Live.Get("step").AsDouble();
                set => Live.Set("step", value);
            }
            public bool ControlIndeterminate
            {
                get => Live.Get("is_indeterminate").AsBool();
                set => Live.Set("is_indeterminate", value);
            }
            public bool ControlChecked
            {
                get => Live.Get("is_checked").AsBool();
                set => Live.Set("is_checked", value);
            }
            public string RadioName => Live.Get("name").AsString();
            public bool DropdownOpen => Live.Get("is_open").AsBool();
            public int DropdownSelectedIndex
            {
                get => Live.Get("selected_index").AsInt32();
                set => Live.Set("selected_index", value);
            }
            public string DropdownSelectedValue
            {
                get
                {
                    var v = Live.Call("selected_value_or_null");
                    return v.VariantType == Variant.Type.Nil ? null : v.AsString();
                }
            }
            public string OptionValue => Live.Get("value").AsString();
            public bool OptionSelected => Live.Get("selected").AsBool();
            public int OptionIndex => Live.Get("index").AsInt32();
            public int TabListSelectedIndex
            {
                get => Live.Get("selected_index").AsInt32();
                set => Live.Set("selected_index", value);
            }
            public bool TabListManualActivation
            {
                get => Live.Get("manual_activation").AsBool();
                set => Live.Set("manual_activation", value);
            }
            public bool TabSelected => Live.Get("selected").AsBool();
            public TreeItem TreeSelectedItem
            {
                get => owner.Wrap(Live.Get("selected_item").AsGodotObject()) as TreeItem;
                set
                {
                    var raw = RawChild(value);
                    if (!Live.Call("_control_set", new StringName("selected"), raw.Get("_handle")).AsBool())
                        throw new InvalidOperationException("set_tree_selected failed: item not in this tree");
                }
            }
            public void TreeSetAllExpanded(bool expanded) => Live.Call(expanded ? "expand_all" : "collapse_all");
            public bool TreeItemIsBranch => Live.Get("is_branch").AsBool();
            public bool TreeItemExpanded
            {
                get
                {
                    if (!TreeItemIsBranch)
                        throw new InvalidOperationException("get_treeitem_expanded failed: leaf has no expansion");
                    return Live.Get("expanded").AsBool();
                }
                set
                {
                    if (!TreeItemIsBranch)
                        throw new InvalidOperationException("set_treeitem_expanded failed: leaf has no expansion");
                    Live.Set("expanded", value);
                }
            }
            public bool TreeItemSelected => Live.Get("selected").AsBool();
            public int TreeItemLevel => Live.Get("level").AsInt32();
            public void TreeItemSelect()
            {
                if (!Live.Call("select").AsBool() && TreeItemLevel == 0)
                    throw new InvalidOperationException("treeitem has no tree ancestor");
            }

            // ListView & ListItem
            public int ListRowIndex => Live.Get("index").AsInt32();
            public int ListChildCount => Live.Get("child_count").AsInt32();
            public bool ListNeedsTemplateChoice => Live.Call("needs_template_choice").AsBool();
            public bool SetListItemCount(int count) => Live.Call("raw_set_item_count", count).AsBool();
            public bool SetListTemplate(ulong sourceHandle) => Live.Call("set_template_source", (long)sourceHandle).AsBool();
            public bool SetListTemplates(int start, ulong[] sourceHandles)
            {
                var arr = new long[sourceHandles.Length];
                for (int i = 0; i < sourceHandles.Length; i++) arr[i] = (long)sourceHandles[i];
                return Live.Call("set_item_templates", start, arr).AsBool();
            }
            public string ListExitClass
            {
                get => Live.Get("item_exit_class").AsString();
                set
                {
                    if (!Live.Call("_api").AsGodotObject().Get("runtime").AsGodotObject()
                        .Call("list_set_exit_class", Live.Get("_handle"), value).AsBool())
                        throw new UIContractException("ItemExitClass must be a single CSS class name.");
                }
            }
            public bool ListScrollToItem(int index, ScrollBehavior behavior) =>
                Live.Call("scroll_to_item", index, behavior == ScrollBehavior.Smooth ? 1 : 0).AsBool();
            public bool ListRefreshItems(int start, int count) =>
                Live.Call("refresh_items", start, count).AsBool();
            public bool ListNotifyInserted(int index, int count) =>
                Live.Call("raw_notify_inserted", index, count).AsBool();
            public bool ListNotifyRemoved(int index, int count) =>
                Live.Call("raw_notify_removed", index, count).AsBool();
            public bool ListNotifyMoved(int fromIndex, int toIndex) =>
                Live.Call("raw_notify_moved", fromIndex, toIndex).AsBool();
            public void ListDrainNow() => Live.Call("drain_now");
            public void ListDrainPendingBinds() => Live.Call("drain_pending_binds");

            public IDisposable SubscribeListBind(Action<ListItem, int> callback)
            {
                var stageOwnerRef = owner;
                var callable = Callable.From<GodotObject, int>((rowObj, index) =>
                {
                    if (stageOwnerRef?.Wrap(rowObj) is ListItem item)
                        callback(item, index);
                });
                Live.Connect("bind_item", callable);
                return new EventRegistration(() =>
                {
                    if (element != null && GodotObject.IsInstanceValid(element) && element.IsConnected("bind_item", callable))
                        element.Disconnect("bind_item", callable);
                });
            }
        }
    }
}
