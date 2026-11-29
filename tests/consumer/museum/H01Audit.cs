using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class Museum
{
    async Task MeasureSpecimen(string directory)
    {
        Open("H01");
        await WaitFrames(20);
        string Reading() => page.Get<TextElement>("stage-reading").TextContent;
        List<string> states = new();
        foreach ((string button, string expected) in new[] {
            ("stage-hit", "底层 0  /  上层 1  ·  输入 上层  ·  场景 1"),
            ("switch-stage", "底层 0  /  上层 1  ·  输入 底层  ·  场景 1"),
            ("stage-hit", "底层 1  /  上层 1  ·  输入 底层  ·  场景 1"),
            ("switch-stage", "底层 1  /  上层 1  ·  输入 上层  ·  场景 1"),
            ("switch-scene", "底层 1  /  上层 1  ·  输入 上层  ·  场景 0"),
            ("switch-scene", "底层 1  /  上层 1  ·  输入 上层  ·  场景 1"),
        }) {
            await Touch(button);
            Check(Reading() == expected, button + " " + Reading());
            states.Add(Reading());
            if (states.Count == 1 || states.Count == 5) {
                using var frame = await HostImage(directory, states.Count == 1 ? "H01-attached" : "H01-detached");
                var rect = page.Get<Yio.Node>("native-slot").Geometry.WorldRect;
                using var crop = frame.GetRegion(new Rect2I((int)rect.X,(int)rect.Y,(int)rect.Width,(int)rect.Height));
                var color = crop.GetPixel(crop.GetWidth()/2, crop.GetHeight()/2);
                if (states.Count == 1) {
                    Check(color.G - color.R > .15f, "3D slot center " + color);
                    crop.SavePng(Path.Combine(directory,"section.png"));
                } else Check(color.ToHtml(false) == "828889", "Released slot center " + color);
            }
        }
        var tree = GetTree();
        var piece = stage.FindChildren("Piece","MeshInstance3D",true,false).OfType<MeshInstance3D>().Single();
        await Touch("pause-world");
        Check(tree.Paused, "world is still running");
        float stopped = piece.Position.X;
        await WaitFrames(8);
        Check(Mathf.IsEqualApprox(stopped,piece.Position.X), "paused model advanced");
        await Touch("stage-hit");
        await Touch("host-control");
        Check(Reading().Contains("上层 2"), "upper stage stopped with the world");
        Check(page.Get<TextElement>("host-reading").TextContent.Contains("原生点击 1"), "native Control did not receive input");
        await Touch("pause-world");
        await WaitFrames(8);
        Check(!tree.Paused && !Mathf.IsEqualApprox(stopped,piece.Position.X), "model failed to resume");
        var host = page.Get<Yio.Container>("package-host");
        var packageStates = new List<string>();
        Yio.Node firstChip = null;
        foreach (bool present in new [] {true,false,true}) {
            await Touch("switch-package");
            var children = host.Children.ToArray();
            Check(children.Length == 1, "expected the live instance to survive unloading");
            if (firstChip == null) firstChip = children[0];
            else if (!present) Check(ReferenceEquals(firstChip,children[0]) && !firstChip.IsDisposed,"unload replaced the live instance");
            else Check(!ReferenceEquals(firstChip,children[0]) && firstChip.IsDisposed,"reload did not replace the first instance");
            using var image = await HostImage(directory, present ? "H01-loaded" : "H01-unloaded");
            var box = host.Geometry.WorldRect;
            string center = image.GetPixel((int)(box.X + box.Width/2),(int)(box.Y + box.Height/2)).ToHtml(false);
            Check(center == (present ? "eab356" : "80b6a0"), "package chip " + center);
            string state = page.Get<TextElement>("host-reading").TextContent;
            Check(state.Contains(present ? $"新模板 {(packageStates.Count==0 ? 1 : 2)}" : "旧模板已拒绝"), state);
            packageStates.Add(state);
        }
        var lastChip = host.Children.Single();
        await Touch("pause-world");
        await Touch("open-home");
        await WaitFrames();
        Check(current == "home" && stage.WorldBindingCount == 0 && GetChildren().OfType<GodotStageDriver>().Count() == 1, "overlay or scene survived page closure");
        Check(!tree.Paused && GetNodeOrNull<CanvasLayer>("MuseumNativeControl") == null && lastChip.IsDisposed, "native control, package instance or pause leaked");
        File.WriteAllText(Path.Combine(directory, "H01.json"), JsonSerializer.Serialize(new { states, packageStates, topWhilePaused = 2, nativeWhilePaused = 1, remainingScenes = stage.WorldBindingCount, stages = 1 }));
    }
}
