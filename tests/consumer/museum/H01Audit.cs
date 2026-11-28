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
        await Touch("open-home");
        await WaitFrames();
        Check(current == "home" && stage.WorldBindingCount == 0 && GetChildren().OfType<GodotStageDriver>().Count() == 1, "overlay or scene survived page closure");
        File.WriteAllText(Path.Combine(directory, "H01.json"), JsonSerializer.Serialize(new { states, remainingScenes = stage.WorldBindingCount, stages = 1 }));
    }
}
