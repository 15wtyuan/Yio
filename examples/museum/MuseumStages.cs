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
        int baseHits = 0, topHits = 0;
        var secondary = new GodotStageDriver { StageOrder = stage.StageOrder + 1 };
        AddChild(secondary);
        var overlay = secondary.Instantiate("museum", "stage-overlay");
        IDisposable scene = stage.BindNativeScene(slot, pack.Instantiate<Node3D>());

        void Read() => status.TextContent = $"底层 {baseHits}  /  上层 {topHits}  ·  输入 {(secondary.AcceptsInput ? "上层" : "底层")}  ·  场景 {stage.WorldBindingCount}";
        void SwitchInput()
        {
            secondary.AcceptsInput = !secondary.AcceptsInput;
            stage.AcceptsInput = !secondary.AcceptsInput;
            Read();
        }
        void SwitchScene()
        {
            if (scene == null) scene = stage.BindNativeScene(slot, pack.Instantiate<Node3D>());
            else { scene.Dispose(); scene = null; }
            Read();
        }
        var targets = new Dictionary<string, Action> {
            ["open-home"] = () => Open("home"), ["reset"] = () => Open("H01"),
            ["switch-stage"] = SwitchInput, ["switch-scene"] = SwitchScene,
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
        stage.AcceptsInput = false;
        updateSpecimen = _ => {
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
            scene?.Dispose();
            if (GodotObject.IsInstanceValid(secondary)) {
                secondary.AcceptsInput = false;
                secondary.QueueFree();
            }
            if (GodotObject.IsInstanceValid(stage)) stage.AcceptsInput = true;
        };
        Read();
    }
}
