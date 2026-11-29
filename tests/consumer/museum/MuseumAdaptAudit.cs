using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;

public partial class Museum
{
    async Task AuditAdaptation(string directory)
    {
        var oldSize = GetWindow().Size;
        var readings = new Dictionary<string, object>();
        Open("L04");
        stage.SetSafeInsets(new Vector4(24, 18, 12, 10));
        try
        {
            foreach (var (name, size) in new[] { ("wide", new Vector2I(960, 540)),
                ("narrow", new Vector2I(560, 780)), ("square", new Vector2I(640, 640)) })
            {
                GetWindow().Size = size;
                await Frames(8);
                foreach (string mode in new[] { "letterbox", "fit-width", "fit-height" })
                {
                    await ClickNode("mode-" + mode);
                    if (page.Get<Yio.TextElement>("mode-reading").TextContent != mode)
                        throw new InvalidOperationException(mode);
                    await Frames(5);
                    var outer = page.Get<Yio.Node>("safe-box").Geometry.WorldRect;
                    var inner = page.Get<Yio.Node>("safe-inner").Geometry.WorldRect;
                    var widths = new List<float>();
                    foreach (string id in new[] { "vw", "vh", "vmin", "vmax" })
                        widths.Add(page.Get<Yio.Node>(id).Geometry.WorldRect.Width);
                    var origin = stage.ToViewport(Vector2.Zero);
                    string key = name + "-" + mode;
                    readings[key] = new {
                        root = new[] { stage.LayoutSize.X, stage.LayoutSize.Y },
                        titleFontPx = page.Get<Yio.Node>("viewport-title").Computed.FontSize,
                        origin = new[] { origin.X, origin.Y }, scale = stage.LayoutTransform.X.X,
                        lengths = widths, box = new[] { outer.X, outer.Y, outer.Width, outer.Height },
                        safe = new[] { inner.X-outer.X, inner.Y-outer.Y,
                            outer.X+outer.Width-inner.X-inner.Width, outer.Y+outer.Height-inner.Y-inner.Height },
                    };
                    await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
                    using var frame = GetViewport().GetTexture().GetImage();
                    if (frame.SavePng(Path.Combine(directory, "L04-" + key + ".png")) != Error.Ok)
                        throw new IOException(key);
                }
            }
        }
        finally
        {
            stage.UseDisplaySafeArea();
            stage.SetAdaptMode("letterbox");
            GetWindow().Size = oldSize;
        }
        await Frames(8);
        File.WriteAllText(Path.Combine(directory, "L04-viewport.json"), JsonSerializer.Serialize(readings));
    }
}
