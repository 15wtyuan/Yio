using Godot;
using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class Museum
{
    sealed record Resources(int Nodes, int VisibleBatches, int MirrorCapacity, int AtlasPages, int WorldBindings, long MeshUploads);
    sealed record Timing(string Workload, double P50, double P95, double P99, double Max, Resources Active, double[] FramesMs);
    sealed record Profile(string System, string Model, string GPU, string Viewport, int WarmupMs, Resources Before, List<Timing> Workloads, Resources After);
    Profile lastProfile;
    bool profiling;

    Resources ReadResources()
    {
        using var scene = JsonDocument.Parse(stage.Host.DumpSceneJson());
        return new Resources(scene.RootElement.GetArrayLength(),stage.Backend.VisibleMeshBatches,stage.Backend.MirrorCount,
            stage.Backend.ResidentAtlasPages,stage.WorldBindingCount,stage.Backend.MeshUploads);
    }

    void BindPerformanceSpecimen()
    {
        page.Get<Yio.Button>("start-profile").Clicked += () => { if (!profiling) _ = MeasurePerformance(); };
        if (lastProfile == null) return;
        foreach (var row in lastProfile.Workloads) {
            string id = row.Workload == "500-bars" ? "bar-result" : row.Workload == "C03" ? "list-result" : "filter-result";
            page.Get<TextElement>(id).TextContent = $"{row.Workload}  ·  {row.P50:F2} / {row.P95:F2} / {row.P99:F2} ms  ·  节点 {row.Active.Nodes}";
        }
        page.Get<TextElement>("profile-state").TextContent =
            $"{lastProfile.System}  ·  {lastProfile.GPU}  ·  离页后节点 {lastProfile.After.Nodes}，世界绑定 {lastProfile.After.WorldBindings}  ·  user://m2-profile.json";
    }

    async Task MeasurePerformance()
    {
        profiling = true;
        try {
            lastProfile = null;
            var rows = new List<Timing>();
            var before = ReadResources();
            var bench = page.Get<Yio.Container>("stress-bench");
            var template = bench.GetTemplate("meter");
            var box = bench.Geometry.WorldRect;
            var world = new Node3D();
            AddChild(world);
            var camera = new Camera3D { Projection = Camera3D.ProjectionType.Orthogonal, Size = 4, Position = new Vector3(0,0,5), Current = true };
            world.AddChild(camera);
            var bindings = new List<IDisposable>();
            releaseSpecimen = () => {
                foreach (var binding in bindings) binding.Dispose();
                if (GodotObject.IsInstanceValid(world)) world.QueueFree();
            };
            for (int i=0;i<500;i++) {
                var anchor = new Node3D();
                world.AddChild(anchor);
                var origin = new Vector2(box.X+8+(i%25)*(box.Width-40)/25,box.Y+4+(i/25)*(box.Height-8)/20);
                anchor.GlobalPosition = camera.ProjectPosition(stage.ToViewport(origin),5);
                var bar = bench.AddChild(template.Instantiate());
                bar.Get<Yio.Container>("fill").Style.Width = Length.Px(4+(i*7)%21);
                bindings.Add(stage.FollowWorld(bar,anchor,camera));
            }
            page.Get<TextElement>("profile-state").TextContent = "正在测量 500 条血条";
            rows.Add(await MeasureFrames("500-bars",n => camera.Position = new Vector3(.05f*Mathf.Sin(n*Mathf.Tau/120),0,5)));
            Open("C03");
            var list = page.Get<ListView>("spec-list");
            rows.Add(await MeasureFrames("C03",n => list.ScrollToItem((n*67)%10000,ScrollBehavior.Instant)));
            Open("A04");
            var plate = page.Get<Yio.Node>("plate");
            plate.Style.Width = Length.Px(780);
            plate.Style.Height = Length.Px(280);
            var sample = page.Get<Yio.Node>("sample");
            rows.Add(await MeasureFrames("A04",n => { if (n%30 == 0) sample.Classes.Toggle("variant"); }));
            Open("E05");
            var expectedPage = page;
            for (int n=0;n<12;n++) await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);
            if (expectedPage != page) return;
            lastProfile = new Profile(OS.GetName(),OS.GetModelName(),RenderingServer.GetVideoAdapterName(),
                GetViewport().GetVisibleRect().Size.ToString(),1000,before,rows,ReadResources());
            using var file = Godot.FileAccess.Open("user://m2-profile.json", Godot.FileAccess.ModeFlags.Write);
            if (file == null) throw new InvalidOperationException("m2-profile.json: "+Godot.FileAccess.GetOpenError());
            file.StoreString(JsonSerializer.Serialize(lastProfile));
            if (OS.GetName() == "Android")
                foreach (var row in rows) {
                    GD.Print("MUSEUM_PROFILE_TIMING "+JsonSerializer.Serialize(new {row.Workload,row.P50,row.P95,row.P99,row.Max,row.Active}));
                    // Godot truncates long Android log messages before logcat receives them.
                    for (int offset=0; offset<row.FramesMs.Length; offset+=30)
                        GD.Print("MUSEUM_PROFILE_SAMPLES "+JsonSerializer.Serialize(new {row.Workload,offset,
                            samples=row.FramesMs.Skip(offset).Take(30)}));
                }
            GD.Print("MUSEUM_PROFILE "+JsonSerializer.Serialize(new {
                before=before.Nodes,after=lastProfile.After.Nodes,remaining=lastProfile.After.WorldBindings,
                workloads=rows.Select(t=>new {t.Workload,t.P50,t.P95,t.P99,nodes=t.Active.Nodes,world=t.Active.WorldBindings,frames=t.FramesMs.Length}),
            }));
            Open("E05");
        } catch (OperationCanceledException) {
            // Navigating away releases the workload along with its page.
        } catch (Exception error) {
            GD.PushError(error.ToString());
            if (current == "E05") page.Get<TextElement>("profile-state").TextContent = "采集失败 · "+error.Message;
        } finally { profiling = false; }
    }

    async Task<Timing> MeasureFrames(string name, Action<int> change)
    {
        var expectedPage = page;
        async Task Frame(int step) {
            if (page != expectedPage) throw new OperationCanceledException();
            change(step);
            await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);
            if (page != expectedPage) throw new OperationCanceledException();
        }
        ulong start = Time.GetTicksUsec();
        int warm = 0;
        while (Time.GetTicksUsec() - start < 1_000_000) await Frame(warm++);
        var frames = new double[120];
        ulong previous = Time.GetTicksUsec();
        for (int i=0;i<frames.Length;i++) {
            await Frame(i);
            ulong now = Time.GetTicksUsec();
            frames[i] = (now-previous)/1000.0;
            previous = now;
        }
        var sorted = frames.OrderBy(f=>f).ToArray();
        double P(double ratio) => sorted[(int)Math.Ceiling(ratio*sorted.Length)-1];
        return new Timing(name,P(.50),P(.95),P(.99),sorted[^1],ReadResources(),frames);
    }
}
