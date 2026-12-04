using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;

namespace Yio
{
    internal static class YioInspection
    {
        internal sealed class Probe
        {
            public string output { get; set; }
            public string package { get; set; }
            public string page { get; set; }
            public string click { get; set; }
            public bool render { get; set; }
            public Dictionary<string, string> expect { get; set; }
        }

        internal static Probe Request()
        {
            var args = OS.GetCmdlineUserArgs();
            int i = Array.IndexOf(args, "--yio-inspect");
            return i >= 0 && i + 1 < args.Length ? JsonSerializer.Deserialize<Probe>(File.ReadAllText(args[i + 1])) : null;
        }

        internal static async void Start(GodotStageDriver driver)
        {
            var request = Request();
            if (request == null) return;
            var issues = new List<object>();
            var resources = new List<object>();
            var events = new List<object>();
            var readouts = new Dictionary<string, string>();
            var geo = new Dictionary<string, object>();
            JsonElement[] nodes = Array.Empty<JsonElement>();
            const string screen = "godot.png";
            var dir = request.output;
            try
            {
                await Frames(driver, 10);
                var runtime = JsonDocument.Parse(driver.ReadTextFile("yio.runtime.json")).RootElement;
                void Inspect(string file, Func<byte[], bool> valid)
                {
                    var bytes = driver.ReadBytesFile(file);
                    bool ok = bytes != null && bytes.Length > 0 && valid(bytes);
                    resources.Add(new { file, bytes = bytes?.Length ?? 0, ok });
                    if (!ok) issues.Add(new { layer = "resource", file, message = "Game cannot decode the published resource" });
                }
                foreach (var package in runtime.GetProperty("packages").EnumerateArray())
                    Inspect($"ui/{package.GetString()}.pkg.bin", b => b.Length >= 8 && b[0] == 'Y' && b[1] == 'P');
                foreach (var atlas in runtime.GetProperty("atlases").EnumerateArray())
                {
                    string path = $"atlas/{atlas.GetString()}.atlas.json";
                    Inspect(path, b => JsonDocument.Parse(b).RootElement.TryGetProperty("sprites", out _));
                    var map = JsonDocument.Parse(driver.ReadTextFile(path)).RootElement;
                    foreach (var page in map.GetProperty("pages").EnumerateArray())
                        Inspect("atlas/" + page.GetString(), b => { using var image = new Godot.Image(); return image.LoadPngFromBuffer(b) == Error.Ok; });
                }
                foreach (var font in runtime.GetProperty("fonts").EnumerateArray())
                    Inspect("fonts/" + font.GetProperty("file").GetString(), b => { using var face = new FontFile { Data = b }; return face.GetSupportedChars().Length > 0; });

                JsonElement[] Snapshot() => JsonSerializer.Deserialize<JsonElement[]>(driver.DumpSceneJson());
                Yio.Node InspectNode(JsonElement record) => driver.FindNodeByHandle(record.GetProperty("node_id").GetUInt64());

                if (!string.IsNullOrEmpty(request.click))
                {
                    var found = Snapshot().Where(n => n.GetProperty("id").GetString() == request.click).ToArray();
                    if (found.Length != 1)
                        issues.Add(new { layer = "layout", id = request.click, message = "Expected a unique ID in the active scene" });
                    else
                    {
                        var target = InspectNode(found[0]);
                        using var registration = target.On<ClickEvent>(ev =>
                        {
                            var hit = ev.Target;
                            while (hit != null && string.IsNullOrEmpty(hit.Id)) hit = hit.Parent;
                            events.Add(new { type = "click", id = hit?.Id, x = ev.Position.X, y = ev.Position.Y });
                        }, useCapture: true);
                        var box = target.Geometry.WorldRect;
                        var pos = driver.ToViewport(new Vector2(box.X + box.Width / 2, box.Y + box.Height / 2));
                        Input.ParseInputEvent(new InputEventMouseMotion { Position = pos }); await Frames(driver, 3);
                        Input.ParseInputEvent(new InputEventMouseButton { Position = pos, ButtonIndex = MouseButton.Left, Pressed = true }); await Frames(driver, 3);
                        Input.ParseInputEvent(new InputEventMouseButton { Position = pos, ButtonIndex = MouseButton.Left, Pressed = false }); await Frames(driver, 5);
                        if (events.Count == 0) issues.Add(new { layer = "input", id = request.click, message = "Viewport click did not reach the stage" });
                    }
                }
                foreach (var reader in driver.DiagnosticReadouts) readouts[reader.Key] = reader.Value();
                foreach (var pair in request.expect)
                    if (!readouts.TryGetValue(pair.Key, out var actual) || actual != pair.Value)
                        issues.Add(new { layer = "business", id = pair.Key, expected = pair.Value, actual });
                nodes = Snapshot();
                foreach (var n in nodes)
                {
                    var id = n.GetProperty("id").GetString();
                    if (string.IsNullOrEmpty(id)) continue;
                    var node = InspectNode(n);
                    var box = node.Geometry.WorldRect;
                    var top = driver.ToViewport(new Vector2(box.X, box.Y));
                    var bottom = driver.ToViewport(new Vector2(box.X + box.Width, box.Y + box.Height));
                    geo[id] = new { x = top.X, y = top.Y, w = bottom.X - top.X, h = bottom.Y - top.Y };
                }
                if (request.render)
                {
                    await driver.ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
                    using var frame = driver.GetViewport().GetTexture().GetImage();
                    if (frame == null || frame.SavePng(Path.Combine(dir, screen)) != Error.Ok)
                        issues.Add(new { layer = "render", message = "Unable to read final viewport" });
                }
            }
            catch (Exception error) { issues.Add(new { layer = "host", message = error.Message }); }
            File.WriteAllText(Path.Combine(dir, "godot.json"), JsonSerializer.Serialize(new
            {
                ok = issues.Count == 0,
                mode = request.render ? "rendered" : "headless",
                nodes,
                geometry = geo,
                events,
                readouts,
                resources,
                issues,
                image = request.render ? screen : null
            }, new JsonSerializerOptions { WriteIndented = true }));
            driver.GetTree().Quit(issues.Count == 0 ? 0 : 1);
        }

        static async Task Frames(Godot.Node owner, int count)
        {
            for (int i = 0; i < count; i++) await owner.ToSignal(owner.GetTree(), SceneTree.SignalName.ProcessFrame);
        }
    }
}
