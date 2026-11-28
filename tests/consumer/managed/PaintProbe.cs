using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class PaintProbe : Godot.Node
{
    async Task Frames(int count)
    {
        for (int i = 0; i < count; i++) await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    async Task<Godot.Image> Pixels()
    {
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        return GetViewport().GetTexture().GetImage();
    }

    public override async void _Ready()
    {
        try
        {
            if (default(FrameBlob).IsValid || new FrameBlob(Array.Empty<byte>()).IsValid) throw new InvalidOperationException("empty frame accepted");
            var stage = new GodotStageDriver();
            AddChild(stage);
            var args = OS.GetCmdlineUserArgs();
            var results = new List<object>();
            foreach (int scale in new[] { 1, 2 })
            {
                GetWindow().Size = new Vector2I(320, 180) * scale;
                await Frames(5);
                var page = stage.Instantiate("main", "paint");
                await Frames(6);
                long stableStart = stage.Backend.MeshUploads;
                await Frames(6);
                long idle = stage.Backend.MeshUploads - stableStart;
                int batches = stage.Backend.VisibleMeshBatches;
                using var before = await Pixels();
                page.Get<Yio.Container>("patch").Classes.Add("changed");
                await Frames(4);
                long changed = stage.Backend.MeshUploads - stableStart;
                using var after = await Pixels();
                page.Dispose();
                await Frames(4);
                long empty = stage.Backend.MeshUploads;
                page = stage.Instantiate("main", "paint");
                page.Get<Yio.Container>("patch").Classes.Add("changed");
                await Frames(6);
                long rebuilt = stage.Backend.MeshUploads - empty;
                using var fresh = await Pixels();
                if (!fresh.GetData().AsSpan().SequenceEqual(after.GetData()) ||
                    before.GetData().AsSpan().SequenceEqual(after.GetData()) ||
                    idle != 0 || changed <= 0 || changed >= rebuilt || batches <= 0)
                    throw new InvalidOperationException($"scale={scale} idle={idle} changed={changed} full={rebuilt} batches={batches}");
                if (args.Length > 0) fresh.SavePng(Path.Combine(args[0], $"paint-godot-{scale}x.png"));
                results.Add(new {scale, idle, changed, full=rebuilt, batches, fullRebuildPixelDifferences=0});
                page.Dispose();
                await Frames(3);
            }
            string json = JsonSerializer.Serialize(results);
            if (args.Length > 0) File.WriteAllText(Path.Combine(args[0], "paint.json"), json);
            GD.Print("YIO_PAINT_OK " + json);
            GetTree().Quit();
        }
        catch (Exception error) { GD.PushError(error.ToString()); GetTree().Quit(1); }
    }
}
