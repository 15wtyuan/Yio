using System;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;
using Godot;
using Yio;

public partial class Museum
{
    async Task MeasureSpecimen(string directory)
    {
        Open("E02_cache");
        await WaitFrames(12);
        var backend = stage.Backend;
        async Task WaitReal(float seconds)
        {
            ulong end = Time.GetTicksMsec() + (ulong)(seconds * 1000);
            while (Time.GetTicksMsec() < end) await WaitFrames(1);
        }
        await WaitReal(backend.AtlasIdleSeconds + .15f);
        int initial = backend.ResidentAtlasPages, start = backend.AtlasEvictions;
        var samples = new List<object>();
        void Read(string phase, int pages, int evictions)
        {
            int resident = backend.ResidentAtlasPages, delta = backend.AtlasEvictions - start;
            Check(resident == pages && delta == evictions, $"{phase}: {resident} pages, {delta} evictions");
            samples.Add(new { phase, resident, evictions = delta, time_ms = Time.GetTicksMsec() });
        }
        Check(initial == 2, $"Expected two standalone atlas pages, saw {initial}");
        Read("both", 2, 0);
        await Touch("first-a");
        await WaitReal(backend.AtlasIdleSeconds + .15f);
        Read("one A still visible", 2, 0);
        await Touch("second-a");
        await WaitReal(.32f);
        Read("A cooling", 2, 0);
        await Touch("only-b");
        ulong limit = Time.GetTicksMsec() + 2500;
        while (backend.AtlasEvictions == start && Time.GetTicksMsec() < limit) await WaitFrames(1);
        Read("only A evicted", 1, 1);
        while (backend.AtlasEvictions == start + 1 && Time.GetTicksMsec() < limit) await WaitFrames(1);
        Read("both evicted", 0, 2);
        await Touch("second-a");
        await WaitFrames();
        Read("A reloaded", 1, 2);
        await Touch("only-b");
        await WaitFrames();
        Check(page.Get<TextElement>("visible-sprites").TextContent == "A 可见 1 / B 可见 1", "Both reload controls fired");
        using var frame = await HostImage(directory, "E02Cache-reloaded");
        Read("both reloaded", 2, 2);
        foreach (var (id, expected) in new[] { ("box-a2","38734d"), ("box-b","66b6c9") }) {
            var box = page.Get<Yio.Container>(id).Geometry.WorldRect;
            var pt = stage.ToViewport(new Vector2(box.X+32,box.Y+24));
            Check(frame.GetPixel((int)pt.X,(int)pt.Y).ToHtml(false) == expected, "Reloaded pixel " + id);
        }
        File.WriteAllText(Path.Combine(directory,"E02Cache.json"), JsonSerializer.Serialize(new { graceSeconds=backend.AtlasIdleSeconds, samples }));
    }
}
