using Godot;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Text.Json;
using System.Threading.Tasks;

public partial class Museum
{
    async Task AuditCases(string directory)
    {
        var spec = ProjectSettings.GlobalizePath("res://MuseumCases.json");
        using var cases = JsonDocument.Parse(File.ReadAllText(spec));
        if (cases.RootElement.TryGetProperty("L04", out _))
            await AuditAdaptation(directory);
        var results = new Dictionary<string, object>();
        foreach (var specimen in cases.RootElement.EnumerateObject())
        {
            Open("home");
            await Frames();
            await ClickNode("group-" + specimen.Name[0]);
            string main = specimen.Name.Split('_')[0];
            await ClickNode("open-" + main);
            if (main != specimen.Name) await ClickNode("open-" + specimen.Name);
            var states = new List<object>();
            foreach (var step in specimen.Value.EnumerateArray())
            {
                if (step.TryGetProperty("reveal", out var reveal))
                {
                    var box = page.Get<Yio.Node>(reveal.GetString()).Geometry.WorldRect;
                    var scroll = page.ScrollPos;
                    page.ScrollTo(new Yio.YioVector2(scroll.X, scroll.Y + box.Y - page.Geometry.WorldRect.Y - 100),
                        Yio.ScrollBehavior.Instant);
                    await Frames();
                }
                if (step.TryGetProperty("mouse", out var mouse))
                {
                    var box = page.Get<Yio.Node>(mouse[1].GetString()).Geometry.WorldRect;
                    var point = stage.ToViewport(new Vector2(box.X+mouse[2].GetSingle(), box.Y+mouse[3].GetSingle()));
                    string action = mouse[0].GetString();
                    if (action == "move") Input.ParseInputEvent(new InputEventMouseMotion { Position = point });
                    else Input.ParseInputEvent(new InputEventMouseButton { Position = point, ButtonIndex = MouseButton.Left,
                        Pressed = action == "down" });
                    await Frames();
                }
                if (step.TryGetProperty("wheel", out var wheel))
                {
                    var box = page.Get<Yio.Node>(wheel[0].GetString()).Geometry.WorldRect;
                    int turns = wheel[1].GetInt32();
                    var point = stage.ToViewport(new Vector2(box.X+box.Width/2, box.Y+box.Height/2));
                    Input.ParseInputEvent(new InputEventMouseButton { Position = point, Pressed = true,
                        ButtonIndex = turns > 0 ? MouseButton.WheelDown : MouseButton.WheelUp,
                        Factor = System.Math.Abs(turns) });
                    await Frames();
                }
                if (step.TryGetProperty("touch", out var touch))
                {
                    string action = touch[0].GetString();
                    var box = page.Get<Yio.Node>(touch[1].GetString()).Geometry.WorldRect;
                    var point = stage.ToViewport(new Vector2(box.X + touch[2].GetSingle(), box.Y + touch[3].GetSingle()));
                    if (action == "move")
                        Input.ParseInputEvent(new InputEventScreenDrag { Index = 1, Position = point });
                    else
                        Input.ParseInputEvent(new InputEventScreenTouch { Index = 1, Position = point,
                            Pressed = action == "start", Canceled = action == "cancel" });
                    await Frames();
                }
                if (step.TryGetProperty("click", out var click))
                    await ClickNode(click.GetString());
                if (step.TryGetProperty("key", out var keyboard))
                {
                    string name = keyboard[0].GetString();
                    var code = System.Enum.Parse<Key>(name.StartsWith("Arrow") ? name.Substring(5) : name, true);
                    Input.ParseInputEvent(new InputEventKey { Keycode = code, Pressed = keyboard[1].GetBoolean(),
                        ShiftPressed = keyboard.GetArrayLength() > 2 && keyboard[2].GetBoolean() });
                    await Frames();
                }
                if (step.TryGetProperty("tap", out var tap))
                {
                    var box = page.Get<Yio.Node>(tap[0].GetString()).Geometry.WorldRect;
                    await TapAt(stage.ToViewport(new Vector2(box.X + tap[1].GetSingle(), box.Y + tap[2].GetSingle())));
                }
                if (step.TryGetProperty("text_input", out var input))
                    foreach (var rune in input.GetString().EnumerateRunes())
                        await InputKey(Key.None, (uint)rune.Value);
                if (step.TryGetProperty("wait_ms", out var delay))
                    await Frames(Mathf.CeilToInt(delay.GetSingle() * 60 / 1000));
                await Frames();
                RenderingServer.ForceDraw(false);
                using var frame = GetViewport().GetTexture().GetImage();
                var observations = new List<object>();
                foreach (var probe in step.GetProperty("checks").EnumerateArray())
                {
                    string id = probe.GetProperty("id").GetString();
                    Yio.Node scope = page;
                    if (probe.TryGetProperty("scope", out var owner))
                    {
                        if (owner.ValueKind == JsonValueKind.Array)
                            foreach (var parent in owner.EnumerateArray()) scope = scope.Get<Yio.Node>(parent.GetString());
                        else scope = scope.Get<Yio.Node>(owner.GetString());
                    }
                    var rect = (probe.TryGetProperty("pageRoot", out _) ? page : scope.Get<Yio.Node>(id)).Geometry.WorldRect;
                    var reading = new Dictionary<string,object>();
                    if (probe.TryGetProperty("focus", out _))
                        reading["focus"] = stage.Host.Context.FocusedNode?.Id ?? "";
                    if (probe.TryGetProperty("size", out _))
                        reading["size"] = new[]{rect.Width, rect.Height};
                    if (probe.TryGetProperty("relative", out var relative))
                    {
                        var origin = page.Get<Yio.Node>(relative.GetString()).Geometry.WorldRect;
                        reading["pos"] = new[]{rect.X-origin.X, rect.Y-origin.Y};
                    }
                    if (probe.TryGetProperty("ink", out _))
                    {
                        var origin = stage.ToViewport(new Vector2(rect.X, rect.Y));
                        var end = stage.ToViewport(new Vector2(rect.X + rect.Width, rect.Y + rect.Height));
                        reading["inkRect"] = new[] { origin.X, origin.Y, end.X, end.Y };
                    }
                    if (probe.TryGetProperty("ellipsis", out _))
                    {
                        var mark = page.Get<Yio.Node>("ellipsis-reference").Geometry.WorldRect;
                        reading["glyphBoxes"] = new[] { new[] { rect.X, rect.Y, rect.Width, rect.Height },
                                                        new[] { mark.X, mark.Y, mark.Width, mark.Height } };
                    }
                    if (probe.TryGetProperty("at", out var at))
                    {
                        var pt = stage.ToViewport(new Vector2(rect.X+at[0].GetSingle(), rect.Y+at[1].GetSingle()));
                        reading["color"] = frame.GetPixel((int)pt.X, (int)pt.Y).ToHtml(false);
                    }
                    if (probe.TryGetProperty("text", out _))
                        reading["text"] = scope.Get<Yio.TextElement>(id).TextContent;
                    observations.Add(reading);
                }
                var path = Path.Combine(directory, $"{specimen.Name}-{states.Count}.png");
                if (frame.SavePng(path) != Error.Ok) throw new IOException(path);
                states.Add(observations);
            }
            results.Add(specimen.Name, states);
        }
        File.WriteAllText(Path.Combine(directory, "cases.json"), JsonSerializer.Serialize(results));
    }
}
