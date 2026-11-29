using System;
using System.Collections.Generic;
using Godot;
using Yio;

public partial class Museum
{
    Action releaseSpecimen;
    Action<double> updateSpecimen;

    public override void _Process(double delta) => updateSpecimen?.Invoke(delta);

    void CloseSpecimen()
    {
        updateSpecimen = null;
        releaseSpecimen?.Invoke();
        releaseSpecimen = null;
    }

    public override void _ExitTree() => CloseSpecimen();

    void BindStageSpecimen()
    {
        var pack = GD.Load<PackedScene>("res://effects/section.tscn");
        var slot = page.Get<Yio.Image>("native-slot");
        var status = page.Get<TextElement>("stage-reading");
        int baseHits = 0, topHits = 0, nativeHits = 0;
        var tree = GetTree();
        bool wasPaused = tree.Paused;
        var previousMode = ProcessMode;
        ProcessMode = ProcessModeEnum.Always;
        var secondary = new GodotStageDriver { StageOrder = stage.StageOrder + 1 };
        AddChild(secondary);
        var overlay = secondary.Instantiate("museum", "stage-overlay");
        IDisposable AttachScene()
        {
            var model = pack.Instantiate<Node3D>();
            model.ProcessMode = ProcessModeEnum.Pausable;
            var binding = stage.BindNativeScene(slot, model);
            var piece = model.GetNode<Node3D>("Piece");
            var motion = piece.CreateTween().SetLoops().SetPauseMode(Godot.Tween.TweenPauseMode.Bound);
            motion.TweenProperty(piece, "position:x", .14f, .55);
            motion.TweenProperty(piece, "position:x", -.14f, 1.1);
            motion.TweenProperty(piece, "position:x", 0f, .55);
            return binding;
        }
        IDisposable scene = AttachScene();
        var canvas = new CanvasLayer { Name = "MuseumNativeControl", Layer = 16 };
        AddChild(canvas);
        var native = new Godot.Button { Text = "Native", Name = "NativeButton" };
        canvas.AddChild(native);
        var nativeSlot = page.Get<Yio.Button>("host-control");
        var hostReading = page.Get<TextElement>("host-reading");
        var context = page.Context;
        var packageHost = page.Get<Yio.Container>("package-host");
        UIPackage loaded = null;
        UITemplate template = null;
        Yio.Container chip = null;
        int loads = 0;
        string packageState = "子包已卸载";
        void ReadHost() => hostReading.TextContent =
            $"世界{(tree.Paused ? "已暂停" : "运行中")}  ·  原生点击 {nativeHits}  ·  {packageState}";
        native.Pressed += () => { nativeHits++; ReadHost(); };
        void PauseWorld() { tree.Paused = !tree.Paused; ReadHost(); }
        void SwitchPackage() {
            if (loaded == null) {
                loaded = context.LoadPackage("host-swatch", stage.ReadBytesFile("ui/swatch.pkg.bin"));
                template = loaded.GetTemplate("chip");
                chip?.Dispose();
                chip = packageHost.AddChild(template.Instantiate());
                packageState = $"{loaded.Name} 已载入 · 新模板 {++loads}";
            } else {
                context.UnloadPackage(loaded.Name);
                loaded = null;
                chip.Style.BackgroundColor = new YioColor(128/255f,182/255f,160/255f,1f);
                try {
                    template.Instantiate().Dispose();
                    packageState = "子包已卸载 · 旧模板仍可创建";
                } catch (UIPackageException) {
                    packageState = "子包已卸载 · 旧实例可修改 / 旧模板已拒绝";
                }
            }
            ReadHost();
        }

        void Read() => status.TextContent = $"底层 {baseHits}  /  上层 {topHits}  ·  输入 {(secondary.AcceptsInput ? "上层" : "底层")}  ·  场景 {stage.WorldBindingCount}";
        void SwitchInput()
        {
            secondary.AcceptsInput = !secondary.AcceptsInput;
            stage.AcceptsInput = !secondary.AcceptsInput;
            Read();
        }
        void SwitchScene()
        {
            if (scene == null) scene = AttachScene();
            else { scene.Dispose(); scene = null; }
            Read();
        }
        var targets = new Dictionary<string, Action> {
            ["open-home"] = () => Open("home"), ["reset"] = () => Open("H01"),
            ["switch-stage"] = SwitchInput, ["switch-scene"] = SwitchScene,
            ["pause-world"] = PauseWorld, ["switch-package"] = SwitchPackage,
            ["stage-hit"] = () => { topHits++; Read(); },
        };
        var mirrors = new List<(Yio.Node source, Yio.Node target)>();
        foreach (var (id, callback) in targets)
        {
            var control = overlay.Get<Yio.Button>("overlay-" + id);
            control.Clicked += callback;
            mirrors.Add((page.Get<Yio.Button>(id), control));
        }
        page.Get<Yio.Button>("stage-hit").Clicked += () => { baseHits++; Read(); };
        page.Get<Yio.Button>("switch-stage").Clicked += SwitchInput;
        page.Get<Yio.Button>("switch-scene").Clicked += SwitchScene;
        page.Get<Yio.Button>("pause-world").Clicked += PauseWorld;
        page.Get<Yio.Button>("switch-package").Clicked += SwitchPackage;
        stage.AcceptsInput = false;
        updateSpecimen = _ => {
            var rect = nativeSlot.Geometry.WorldRect;
            native.Position = stage.ToViewport(new Vector2(rect.X, rect.Y));
            native.Size = stage.ToViewport(new Vector2(rect.X+rect.Width, rect.Y+rect.Height)) - native.Position;
            foreach (var (source, target) in mirrors) {
                var from = source.Geometry.WorldRect;
                var to = target.Geometry.WorldRect;
                if (Math.Abs(from.X-to.X) > .01f) target.Style.Left = Length.Px(from.X);
                if (Math.Abs(from.Y-to.Y) > .01f) target.Style.Top = Length.Px(from.Y);
                if (Math.Abs(from.Width-to.Width) > .01f) target.Style.Width = Length.Px(from.Width);
                if (Math.Abs(from.Height-to.Height) > .01f) target.Style.Height = Length.Px(from.Height);
            }
        };
        releaseSpecimen = () => {
            tree.Paused = wasPaused;
            ProcessMode = previousMode;
            canvas.QueueFree();
            chip?.Dispose();
            if (loaded != null) context.UnloadPackage(loaded.Name);
            scene?.Dispose();
            if (GodotObject.IsInstanceValid(secondary)) {
                secondary.AcceptsInput = false;
                secondary.QueueFree();
            }
            if (GodotObject.IsInstanceValid(stage)) stage.AcceptsInput = true;
        };
        Read();
        ReadHost();
    }
}
