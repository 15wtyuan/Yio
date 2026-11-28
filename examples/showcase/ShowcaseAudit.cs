using Godot;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class ShowcaseMain
{
    static void Assert(bool condition, string message)
    {
        if (!condition)
            throw new InvalidOperationException(message);
    }
    async Task TapPoint(Vector2 design)
    {
        var p = stage.ToViewport(design);
        Assert(GetViewport().GetVisibleRect().HasPoint(p), "tap outside viewport " + p);
        Input.ParseInputEvent(new InputEventMouseMotion { Position = p });
        await Frames(2);
        foreach (bool pressed in new[] { true, false })
        {
            Input.ParseInputEvent(
                new InputEventMouseButton { Position = p, ButtonIndex = MouseButton.Left, Pressed = pressed });
            await Frames(3);
        }
    }

    async Task<Vector2> CheckHoverLift(Yio.Container target, string faceClass, float lift)
    {
        void Move(Vector2 point) => Input.ParseInputEvent(
            new InputEventMouseMotion { Position = stage.ToViewport(point) });
        Move(Vector2.Zero);
        await Frames(16);
        var face = target.Children.Single(n => n.Classes.Contains(faceClass));
        var hit = target.Geometry.WorldRect;
        float restY = face.Geometry.WorldRect.Y;
        var edge = new Vector2(hit.X + hit.Width / 2, hit.Y + hit.Height - .5f);
        int enters = 0, leaves = 0;
        using var enter = target.On<PointerEnterEvent>(_ => enters++);
        using var leave = target.On<PointerLeaveEvent>(_ => leaves++);

        Move(edge);
        await Frames(3);
        float movingY = face.Geometry.WorldRect.Y;
        Assert(restY - lift < movingY && movingY < restY, faceClass + " did not animate upwards");
        await Frames(13);
        for (int i = 0; i < 12; i++)
        {
            Assert(Math.Abs(target.Geometry.WorldRect.Y - hit.Y) < .02f, faceClass + " moved its hit area");
            Assert(Math.Abs(face.Geometry.WorldRect.Y - (restY - lift)) < .02f, faceClass + " lost its lift");
            await Frames(1);
        }
        Move(edge + new Vector2(0, 2));
        await Frames(3);
        movingY = face.Geometry.WorldRect.Y;
        Assert(restY - lift < movingY && movingY < restY, faceClass + " did not animate back");
        await Frames(13);
        Assert(Math.Abs(face.Geometry.WorldRect.Y - restY) < .02f, faceClass + " did not return");
        Assert(enters == 1 && leaves == 1, $"{faceClass} entered {enters}, left {leaves}");
        return edge;
    }

    async Task TapNode(Yio.Node n)
    {
        for (var ancestor = n.Parent; ancestor != null; ancestor = ancestor.Parent)
        {
            var target = n.Geometry.WorldRect;
            var clip = ancestor.Geometry.WorldRect;
            float y = target.Y + target.Height / 2;
            if (y < clip.Y || y > clip.Y + clip.Height)
            {
                var pos = ancestor.ScrollPos;
                ancestor.ScrollTo(new YioVector2(pos.X, pos.Y + y - clip.Y - clip.Height / 2), ScrollBehavior.Instant);
                await Frames(2);
            }
        }
        var r = n.Geometry.WorldRect;
        Assert(r.Width > 0 && r.Height > 0, "empty geometry " + n.Id);
        await TapPoint(new Vector2(r.X + r.Width / 2, r.Y + r.Height / 2));
    }
    Task Tap(string id) => TapNode(page.Get<Yio.Node>(id));
    async Task<(double median, double p95)> SampleFrames(int count)
    {
        var samples = new double[count];
        var timer = new Stopwatch();
        for (int i = 0; i < count; i++)
        {
            timer.Restart();
            await Frames(1);
            samples[i] = timer.Elapsed.TotalMilliseconds;
        }
        Array.Sort(samples);
        return ((samples[(count - 1) / 2] + samples[count / 2]) / 2, samples[(int)Math.Ceiling(count * .95) - 1]);
    }

    int[] PixelBounds(string id)
    {
        var rect = page.Get<Yio.Node>(id).Geometry.WorldRect;
        var top = stage.ToViewport(new Vector2(rect.X, rect.Y));
        var bottom = stage.ToViewport(new Vector2(rect.X + rect.Width, rect.Y + rect.Height));
        return new[] { Mathf.RoundToInt(top.X), Mathf.RoundToInt(top.Y), Mathf.RoundToInt(bottom.X),
                       Mathf.RoundToInt(bottom.Y) };
    }

    async Task TapRow(string id, int index)
    {
        using var dump = JsonDocument.Parse(stage.Host.DumpSceneJson());
        var nodes = dump.RootElement.EnumerateArray();
        var list = nodes.Single(x => x.GetProperty("id").GetString() == id).GetProperty("list");
        var key = list.GetProperty("active").EnumerateArray().First(s => s[0].GetInt32() == index) [1].GetUInt64();
        var row = nodes.Single(x => x.GetProperty("node_id").GetUInt64() == key);
        var m = row.GetProperty("world_matrix");
        await TapPoint(new Vector2(m[4].GetSingle() + 8, m[5].GetSingle() + 8));
    }
    async Task Audit(string directory)
    {
        Directory.CreateDirectory(directory);
        var records = new List<object>();
        var checks = new Dictionary<string, object>();
        var pages = PageNames();
        var heroEdge = await CheckHoverLift(page.Get<Yio.Button>("hero-inventory"), "button-face", 1);
        Input.ParseInputEvent(new InputEventMouseMotion { Position = stage.ToViewport(heroEdge) });
        await Frames(16);
        await TapPoint(heroEdge);
        Assert(current == "inventory", "home navigation from the lifted button's bottom edge");
        foreach (string name in pages)
        {
            Show(name);
            await Frames(name == "home" ? 60 : 10);
            GD.Print("[audit] " + name);
            switch (name)
            {
            case "home":
                await CheckHoverLift(page.Get<Yio.Button>("nav-settings"), "nav-card-face", 3);
                break;
            case "inventory":
                await CheckHoverLift((Yio.Container)page.Query(".btn-use").Single(), "button-face", 1);
                await TapRow("inv-list", 2);
                checks[name] = page.Get<TextElement>("inv-name").TextContent;
                checks["inventoryIcon"] = PixelBounds("inv-icon");
                Assert((string)checks[name] == "潮汐宝石", "inventory identity");
                break;
            case "mail":
                await TapRow("mail-list", 1);
                checks[name] = page.Get<TextElement>("mail-subject").TextContent;
                Assert((string)checks[name] == "本赛季排名结算完毕", "mail binding");
                break;
            case "shop":
                await CheckHoverLift((Yio.Container)page.Query(".product").First(), "product-face", 6);
                await Tap("buy-1");
                await Tap("buy-confirm");
                Assert(wallet == 4170, "purchase");
                checks[name] = wallet;
                break;
            case "settings":
                await Tap("tab-graphics");
                await Frames(3);
                await Tap("gfx-fullscreen");
                checks[name] = page.Get<Yio.Toggle>("gfx-fullscreen").IsChecked;
                break;
            case "form":
                await Tap("g-f");
                checks[name] = page.Get<RadioButton>("g-f").IsChecked;
                Assert((bool)checks[name], "form radio");
                break;
            case "character":
                await Tap("btn-train");
                checks[name] = stage.WorldBindingCount;
                Assert(stage.WorldBindingCount == 1, "native portrait");
                break;
            case "effects":
                await Frames(30);
                await Tap("btn-fx-toggle");
                Assert(page.Get<TextElement>("fx-toggle-val").TextContent == "已暂停", "particles");
                checks[name] = stage.WorldBindingCount;
                Assert(stage.WorldBindingCount == 6, "six emitters");
                await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
                using (var effectsFrame = GetViewport().GetTexture().GetImage())
                {
                    effectsFrame.SavePng(Path.Combine(directory, "effects.png"));
                    var lit = new Dictionary<string, int>();
                    foreach (string effect in EffectNames)
                    {
                        var rect = PixelBounds("fx-" + effect);
                        int count = 0;
                        for (int y = rect[1] + 3; y < rect[3] - 3; y += 2)
                            for (int x = rect[0] + 3; x < rect[2] - 3; x += 2)
                                if (effectsFrame.GetPixel(x, y).V > .55f) count++;
                        lit[effect] = count;
                    }
                    Assert(lit.Values.All(n => n > 5), "visible particles " + JsonSerializer.Serialize(lit));
                    checks["effectPixels"] = lit;
                }
                break;
            case "world":
                await Tap("btn-wp-hp");
                await Tap("btn-wp-dmg");
                await Tap("btn-wp-mount");
                await Tap("btn-wp-stage");
                Assert(hp == 75 && overlay != null, "world controls");
                var hudButton = overlay.Host.Context;
                Assert(hudButton != stage.Host.Context, "independent overlay");
                checks[name] = new { hp, stages = 2, bindings = stage.WorldBindingCount };
                break;
            case "texture-lab":
                float previous = stage.Backend.AtlasIdleSeconds;
                stage.Backend.AtlasIdleSeconds = .1f;
                await Task.Delay(250);
                await Frames(5);
                int initial = stage.Backend.ResidentAtlasPages, evictions = stage.Backend.AtlasEvictions;
                await Tap("btn-grp-a");
                await Task.Delay(320);
                await Frames(8);
                int idle = stage.Backend.ResidentAtlasPages, after = stage.Backend.AtlasEvictions;
                await Tap("btn-grp-a");
                await Frames(5);
                await Tap("btn-refresh");
                int returned = stage.Backend.ResidentAtlasPages;
                Assert(idle < initial && after > evictions && returned > idle,
                       $"texture residency {initial}/{idle}/{returned}");
                stage.Backend.AtlasIdleSeconds = previous;
                checks[name] = new { initial, idle, returned, evictions = after - evictions };
                break;
            case "stress":
                await Tap("btn-st-make");
                Assert(bars.Count == 500, "stress count");
                await Frames(5);
                const int frameSamples = 60;
                int mirrors = stage.Backend.MirrorCount;
                long uploads = stage.Backend.MeshUploads;
                var idleTiming = await SampleFrames(frameSamples);
                long idleUploads = stage.Backend.MeshUploads - uploads;
                Assert(idleUploads == 0, "static mesh upload");
                await Tap("btn-st-follow");
                Assert(tracking.Count == 500, "tracking count");
                float initialX = bars[200].Transform.Position.X;
                var followTiming = await SampleFrames(frameSamples);
                Assert(Math.Abs(initialX - bars[200].Transform.Position.X) > .1, "projected motion");
                await Tap("btn-st-hide");
                int visible = bars.Count(bar => bar.Style.Display != DisplayMode.None);
                Assert(visible == 250, "stress hide");
                checks[name] = new { bars = bars.Count,
                                     follow = tracking.Count,
                                     visible,
                                     mirrors,
                                     idleUploads,
                                     frameSamples,
                                     medianMs = idleTiming.median,
                                     p95Ms = idleTiming.p95,
                                     followMedianMs = followTiming.median,
                                     followP95Ms = followTiming.p95 };
                break;
            case "swipe":
                await Tap("sw-fwd");
                await Frames(75);
                checks[name] = page.Get<Yio.Container>("sw-banner").PageIndex;
                Assert((int)checks[name] == 1, "snap readout");
                break;
            case "adapt":
                await Tap("btn-mode-letterbox");
                checks[name] = page.Get<TextElement>("adapt-readout").TextContent;
                Assert(((string)checks[name]).Contains("letterbox"), "adapt readout");
                stage.SetAdaptMode("fit-width");
                break;
            case "runtime-css":
                await Tap("rt-add");
                checks[name] = page.Get<TextElement>("rt-status").TextContent;
                Assert(((string)checks[name]).Contains("红"), "runtime stylesheet");
                break;
            case "shape-mask":
                await Tap("sm-rt");
                checks[name] = page.Get<TextElement>("sm-status").TextContent;
                Assert((string)checks[name] != "待命", "shape rule");
                break;
            case "tree":
                await Tap("btn-tree-collapse-all");
                checks[name] = page.Get<TextElement>("expand-readout").TextContent;
                Assert((string)checks[name] == "0", "tree collapse");
                break;
            case "api-infra":
                await Tap("btn-later");
                await Frames(70);
                checks[name] = page.Get<TextElement>("infra-later").TextContent;
                break;
            case "component-lab":
                var beforeAdd = page.Get<TextElement>("cl-conn").TextContent;
                await Tap("cl-add");
                checks[name] = page.Get<TextElement>("cl-conn").TextContent;
                Assert((string)checks[name] != beforeAdd, "custom element connected");
                break;
            case "layout-anim":
                float start = page.Get<Yio.Node>("fold-body").Geometry.WorldRect.Height;
                await Tap("btn-fold");
                await Frames(50);
                float end = page.Get<Yio.Node>("fold-body").Geometry.WorldRect.Height;
                Assert(Math.Abs(start - end) > 2, "layout transition");
                checks[name] = new { start, end };
                break;
            case "m2-animation":
                await Tap("btn-h-play");
                await Frames(5);
                await Tap("btn-h-pause");
                await Tap("btn-h-resume");
                checks[name] = "play/pause/resume";
                break;
            case "lab":
                int z = page.Get<Yio.Container>("zi-b").Style.ZIndex;
                await Tap("zi-btn");
                checks[name] = page.Get<Yio.Container>("zi-b").Style.ZIndex;
                Assert((int)checks[name] != z, "z-order toggle");
                break;
            case "mini-hud":
                await Tap("btn-mh");
                checks[name] = page.Get<TextElement>("mh-read").TextContent;
                Assert(((string)checks[name]).Contains("1"), "HUD click");
                break;
            }
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            using var pixels = GetViewport().GetTexture().GetImage();
            Assert(pixels.SavePng(Path.Combine(directory, name + ".png")) == Error.Ok, "save " + name);
            using var dump = JsonDocument.Parse(stage.Host.DumpSceneJson());
            int nodes = dump.RootElement.GetArrayLength();
            Assert(nodes > 5 && stage.Backend.VisibleMeshBatches > 0, "empty " + name);
            records.Add(new { page = name, nodes, batches = stage.Backend.VisibleMeshBatches });
            if (name == "home")
            {
                await Tap("nav-inventory");
                Assert(current == "inventory", "home navigation card");
            }
            if (name == "component-lab")
            {
                await TapNode(page.Get<CustomElement>("cl-nav").Get<Yio.Button>("nav-shop"));
                Assert(current == "shop", "shared navigation component");
                checks["nav-bar"] = current;
            }
            if (name == "world")
            {
                bool leftScreen = false, returned = false;
                for (int frame = 0; frame < 360 && !returned; frame++)
                {
                    await Frames(1);
                    bool culled = bars[2].Transform.Position.X < -5000;
                    if (culled) leftScreen = true;
                    else if (leftScreen) returned = true;
                }
                Assert(leftScreen && returned, "world orbit cull and return");
                CloseOverlay();
                await Tap("btn-wp-mount");
                Assert(page.Get<TextElement>("wp-mount-read").TextContent == "已回到屏幕", "billboard detached");
                checks["worldOrbit"] = new { leftScreen, returned };
            }
        }
        var result = JsonSerializer.Serialize(new { pages = records, checks },
                                              new JsonSerializerOptions { WriteIndented = true });
        File.WriteAllText(Path.Combine(directory, "godot.json"), result);
        GD.Print("YIO_SHOWCASE_OK " + records.Count);
        GetTree().Quit();
    }
    static string[] PageNames() => new[] { "home",        "inventory",     "shop",    "mail",        "settings",
                                           "form",        "character",     "effects", "swipe",       "adapt",
                                           "api-infra",   "component-lab", "lab",     "layout-anim", "m2-animation",
                                           "runtime-css", "shape-mask",    "tree",    "world",       "mini-hud",
                                           "texture-lab", "stress" };
}
