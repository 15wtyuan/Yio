using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;

public partial class Museum
{
    Vector2 PagePoint(Vector2 point) => pageStage?.ToViewport(point) ?? stage.ToViewport(point);

    async Task Frames(int count = 4)
    {
        while (count-- > 0)
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    async Task ClickNode(string id)
    {
        var node = page.Get<Yio.Node>(id);
        var bounds = node.Geometry.WorldRect;
        var visible = GetViewport().GetVisibleRect();
        var center = PagePoint(new Vector2(bounds.X+bounds.Width/2, bounds.Y+bounds.Height/2));
        if (!visible.HasPoint(center))
        {
            var scroll = page.ScrollPos;
            page.ScrollTo(new Yio.YioVector2(scroll.X, scroll.Y+bounds.Y-page.Geometry.WorldRect.Y-150),
                          Yio.ScrollBehavior.Instant);
            await Frames();
        }
        var rect = node.Geometry.WorldRect;
        var p = PagePoint(new Vector2(rect.X + rect.Width / 2, rect.Y + rect.Height / 2));
        if (rect.Width <= 0 || !GetViewport().GetVisibleRect().HasPoint(p))
            throw new InvalidOperationException($"Unreachable control {id} at {p}");
        await TapAt(p);
        if (id.StartsWith("open-", StringComparison.Ordinal) && current != id.Substring(5))
            throw new InvalidOperationException($"Clicked {id} at {p}, still on {current}");
    }

    async Task TapAt(Vector2 p)
    {
        Input.ParseInputEvent(new InputEventMouseMotion { Position = p });
        await Frames();
        foreach (bool pressed in new[] { true, false })
        {
            Input.ParseInputEvent(new InputEventMouseButton {
                Position = p, ButtonIndex = MouseButton.Left, Pressed = pressed
            });
            await Frames();
        }
    }

    partial void StartAudit(string[] args)
    {
        if (args.Length == 2 && args[0] == "--audit")
            _ = RunAudit(args[1]);
    }

    async Task RunAudit(string directory)
    {
        try
        {
            await Frames(12);
            await AuditCatalog(directory);
            await ClickNode("group-S");
            await ClickNode("open-S02");
            var checks = new Dictionary<string, string[]>();
            foreach (string state in new[] { "initial", "selected", "reset" })
            {
                if (state == "selected") await ClickNode("variant");
                if (state == "reset") await ClickNode("reset");
                await Frames();
                using var frame = GetViewport().GetTexture().GetImage();
                var colors = new List<string>();
                foreach (string id in new[] { "a", "b", "c" })
                {
                    var rect = page.Get<Yio.Node>(id).Geometry.WorldRect;
                    var point = stage.ToViewport(new Vector2(rect.X + 5, rect.Y + 5));
                    colors.Add(frame.GetPixel((int)point.X, (int)point.Y).ToHtml(false));
                }
                checks[state] = colors.ToArray();
                if (frame.SavePng(Path.Combine(directory, $"S02-{state}.png")) != Error.Ok)
                    throw new IOException("Unable to save " + state);
            }
            await ClickNode("open-home");
            if (current != "home") throw new InvalidOperationException("Return to catalog failed");
            File.WriteAllText(Path.Combine(directory, "S02.json"), JsonSerializer.Serialize(checks));
            await ClickNode("group-P");
            await ClickNode("open-P04");
            await AuditBorderImage(directory);
            await AuditCases(directory);
            await AuditInputs(directory);
            GD.Print("MUSEUM_AUDIT_OK");
            GetTree().Quit();
        }
        catch (Exception e)
        {
            using var frame = GetViewport().GetTexture().GetImage();
            frame.SavePng(Path.Combine(directory, "failure.png"));
            GD.PushError(e.ToString());
            GetTree().Quit(1);
        }
    }

    async Task AuditCatalog(string directory)
    {
        var observed = new List<string>();
        void Count() => observed.Add(page.Get<Yio.TextElement>("matches").TextContent);
        async Task ClearSearch()
        {
            await ClickNode("search");
            await InputKey(Key.End);
            foreach (char _ in page.Get<Yio.TextField>("search").Value) await InputKey(Key.Backspace);
        }
        Count();
        await ClickNode("search");
        foreach (char ch in "border-image-slice") await InputKey(Key.None, ch);
        Count();
        var bounds = page.Get<Yio.TextField>("search").Geometry.WorldRect;
        var origin = stage.ToViewport(new Vector2(bounds.X, bounds.Y));
        var end = stage.ToViewport(new Vector2(bounds.X+bounds.Width, bounds.Y+bounds.Height));
        File.WriteAllText(Path.Combine(directory, "catalog-field.json"),
            JsonSerializer.Serialize(new[] { origin.X, origin.Y, end.X-origin.X, end.Y-origin.Y }));
        using (var searchFrame = GetViewport().GetTexture().GetImage())
            if (searchFrame.SavePng(Path.Combine(directory, "catalog-search.png")) != Error.Ok)
                throw new IOException("Unable to save catalog search");
        await ClickNode("group-L"); Count();
        await ClickNode("group-P"); Count();
        await ClickNode("open-P04");
        await ClickNode("open-home");
        Count();
        if (page.Get<Yio.TextField>("search").Value != "border-image-slice" ||
            !page.Get<Yio.Button>("group-P").Classes.Contains("chosen"))
            throw new InvalidOperationException("The catalog lost the active filter or search");
        await ClearSearch();
        await ClickNode("group-E"); Count();
        await ClickNode("group-all"); Count();
        File.WriteAllText(Path.Combine(directory, "catalog.json"), JsonSerializer.Serialize(observed));
        await ClickNode("search");
        foreach (char ch in "属性选择器") await InputKey(Key.None, ch);
        if (page.Get<Yio.TextElement>("matches").TextContent != "1 项")
            throw new InvalidOperationException("Expected the attribute selector specimen as the only match");
        await ClickNode("open-S04");
        await ClickNode("reset");
        await ClickNode("open-home");
        if (page.Get<Yio.TextField>("search").Value != "属性选择器") throw new InvalidOperationException("Lost search after reset");
        await ClearSearch();
        page.ScrollTo(new Yio.YioVector2(0, 10000), Yio.ScrollBehavior.Instant);
        await Frames();
        float scroll = page.ScrollPos.Y;
        await ClickNode("open-E08");
        await ClickNode("open-home");
        if (scroll < 1000 || Math.Abs(page.ScrollPos.Y - scroll) > 1)
            throw new InvalidOperationException($"Catalog scroll {scroll} returned to {page.ScrollPos.Y}");
    }

    async Task AuditBorderImage(string directory)
    {
        var states = new Dictionary<string, object>();
        foreach (string state in new[] { "initial", "wide", "tall", "filled", "empty", "reset" })
        {
            if (state == "reset") await ClickNode("reset");
            else if (state != "initial") await ClickNode("toggle-" + (state == "empty" ? "filled" : state));
            await ClickNode("count");
            var box = page.Get<Yio.Node>("sample").Geometry.WorldRect;
            var button = page.Get<Yio.Node>("count").Geometry.WorldRect;
            using var frame = GetViewport().GetTexture().GetImage();
            string Sample(float x, float y)
            {
                var p = PagePoint(new Vector2(box.X + x, box.Y + y));
                return frame.GetPixel((int)p.X, (int)p.Y).ToHtml(false);
            }
            states[state] = new {
                size = new[] { box.Width, box.Height },
                colors = new[] { Sample(2,2), Sample(box.Width-2,2), Sample(2,box.Height-2),
                                 Sample(box.Width-2,box.Height-2), Sample(10,24) },
                button = new[] { button.X - box.X, button.Y - box.Y, button.Width, button.Height },
                count = page.Get<Yio.TextElement>("readout").TextContent,
            };
            if (frame.SavePng(Path.Combine(directory, $"P04-{state}.png")) != Error.Ok)
                throw new IOException("Unable to save P04 " + state);
        }
        File.WriteAllText(Path.Combine(directory, "P04.json"), JsonSerializer.Serialize(states));
    }
}
