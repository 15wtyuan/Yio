using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;

public partial class Museum
{
    partial void StartAudit(string[] args)
    {
        if (args.Length == 2 && args[0] == "--shader-audit") _ = MeasureShader(args[1]);
    }

    async Task ShaderFrames(int frames = 4)
    {
        while (frames-- > 0) await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    Vector2 ShaderPoint(string element, float x, float y)
    {
        var box = page.Get<Yio.Node>(element).Geometry.WorldRect;
        return stage.ToViewport(new Vector2(box.X + x, box.Y + y));
    }

    async Task ShaderClick(string id, int x = 8, int y = 12)
    {
        var p = ShaderPoint(id, x, y);
        Input.ParseInputEvent(new InputEventMouseMotion { Position = p });
        await ShaderFrames(2);
        foreach (bool pressed in new[] { true, false }) {
            Input.ParseInputEvent(new InputEventMouseButton { Position = p, Pressed = pressed, ButtonIndex = MouseButton.Left });
            await ShaderFrames(2);
        }
    }

    async Task MeasureShader(string directory)
    {
        try {
            Open("H03");
            await ShaderFrames(18);
            Dictionary<string, object> states = new();
            foreach (string state in new[] { "initial", "tinted", "released", "rebound" }) {
                if (state == "initial") {
                    await ShaderClick("mask-a", 1, 1);
                    var hits = page.Get<Yio.TextElement>("shader-hits").TextContent.Replace(" ", "");
                    if (hits != "A0/B0") throw new InvalidOperationException("Rounded corner received a click");
                    await ShaderClick("mask-a", 60, 40);
                    await ShaderClick("mask-b", 60, 40);
                }
                else await ShaderClick(state == "released" ? "shader-release" : "shader-tint");
                await ShaderFrames();
                using var frame = GetViewport().GetTexture().GetImage();
                string ColorAt(string id, int x, int y) {
                    var p = ShaderPoint(id,x,y);
                    return frame.GetPixel((int)p.X,(int)p.Y).ToHtml(false);
                }
                states[state] = new {
                    a = new[] { ColorAt("mask-a",60,40), ColorAt("mask-a",24,20), ColorAt("mask-a",1,1) },
                    b = new[] { ColorAt("mask-b",60,40), ColorAt("mask-b",24,20), ColorAt("mask-b",1,1) },
                    hits = page.Get<Yio.TextElement>("shader-hits").TextContent.Replace(" ", ""),
                    bindings = stage.ShaderBindingCount,
                };
                frame.SavePng(Path.Combine(directory, "H03-" + state + ".png"));
            }
            using (var source = Godot.Image.CreateEmpty(4, 4, false, Godot.Image.Format.Rgba8))
            using (var sampleShader = new Shader { Code = "shader_type canvas_item; void fragment(){ COLOR = texture(TEXTURE, UV); }" }) {
                source.Fill(new Color("#ba65d3"));
                using var texture = ImageTexture.CreateFromImage(source);
                using var sample = stage.BindCanvasShader(page.Get<Yio.Image>("foil-a"), sampleShader, texture);
                await ShaderFrames(8);
                var p = ShaderPoint("mask-a",60,40);
                using var frame = GetViewport().GetTexture().GetImage();
                if (frame.GetPixel((int)p.X,(int)p.Y).ToHtml(false) != "ba65d3")
                    throw new InvalidOperationException("The shader could not sample the supplied texture");
            }
            Open("home");
            await ShaderFrames();
            if (stage.ShaderBindingCount != 0) throw new InvalidOperationException("Shader bindings survived the page");
            File.WriteAllText(Path.Combine(directory, "H03.json"), JsonSerializer.Serialize(states));
            GD.Print("MUSEUM_SHADER_OK");
            GetTree().Quit();
        } catch (Exception ex) {
            GD.PushError(ex.ToString());
            GetTree().Quit(1);
        }
    }
}
