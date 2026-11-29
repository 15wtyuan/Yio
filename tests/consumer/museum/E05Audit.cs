using Godot;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;

public partial class Museum
{
    static int CountVisibleBars(Godot.Image frame)
    {
        frame.Convert(Godot.Image.Format.Rgba8);
        byte[] pixels = frame.GetData();
        int width = frame.GetWidth(), count = 0;
        bool Green(int x,int y) {
            int i = (y*width+x)*4;
            return pixels[i]==0xa4 && pixels[i+1]==0xce && pixels[i+2]==0x8e;
        }
        for (int y=1; y<frame.GetHeight(); y++)
            for (int x=1; x<width; x++)
                if (Green(x,y) && !Green(x-1,y) && !Green(x,y-1)) count++;
        return count;
    }

    async Task MeasureSpecimen(string directory)
    {
        Open("E05");
        await WaitFrames(16);
        await Touch("start-profile");
        await WaitFrames(8);
        using (var bars = await HostImage(directory,"E05-500-bars")) {
            int visible = CountVisibleBars(bars);
            if (visible != 500) {
                using var state = JsonDocument.Parse(stage.Host.DumpSceneJson());
                var first = state.RootElement.EnumerateArray().Where(n=>n.GetProperty("classes").GetString().Contains("bar")).Take(8);
                throw new System.InvalidOperationException("visible bar count "+visible+" / "+JsonSerializer.Serialize(first));
            }
        }
        ulong deadline = Time.GetTicksMsec()+80000;
        while (profiling && Time.GetTicksMsec()<deadline) await WaitFrames(2);
        Check(lastProfile?.Workloads.Count == 3 && current == "E05","incomplete profile");
        foreach (var sample in lastProfile.Workloads) {
            Check(sample.FramesMs.Length == 120 && sample.FramesMs.All(x=>x>0),"missing real frames");
            Check(sample.P50<=sample.P95 && sample.P95<=sample.P99 && sample.P99<=sample.Max,"percentile order");
        }
        var followed=lastProfile.Workloads[0];
        Check(followed.Active.WorldBindings==500 && followed.Active.Nodes > 1000,"missing projected bars");
        Check(lastProfile.Workloads[1].Active.Nodes<200,"unbounded list nodes");
        Check(lastProfile.After.Nodes == lastProfile.Before.Nodes && lastProfile.After.WorldBindings == 0,"workload did not release");
        File.WriteAllText(Path.Combine(directory,"E05.json"),JsonSerializer.Serialize(lastProfile));
        using var frame = await HostImage(directory,"E05-profile");
        await OpenCatalogSpecimen("E08");
        await WaitFrames(10);
        var states = new List<object>();
        foreach (var (action,visible,follows) in new[] {
            ("initial",500,500),("toggle-half",250,500),("cycle-follow",250,250),
            ("toggle-half",500,250),("cycle-follow",500,0),("cycle-follow",500,500),
        }) {
            if (action!="initial") await Touch(action);
            if (visible==500) {
                var meters = page.Get<Yio.Container>("stress-bench").Query(".bar");
                Check(meters.Count==500,"comparison instance count");
                var even = new List<float>();
                var odd = new List<float>();
                for (int n=0; n<32; n++) {
                    await WaitFrames(1);
                    even.Add(meters[0].Geometry.WorldRect.X);
                    odd.Add(meters[1].Geometry.WorldRect.X);
                }
                Check((even.Max()-even.Min()>1) == (follows>0),"even meter follow state");
                Check((odd.Max()-odd.Min()>1) == (follows==500),"odd meter follow state");
            }
            var reading = page.Get<Yio.TextElement>("meter-time");
            deadline = Time.GetTicksMsec()+14000;
            while (!reading.TextContent.Contains("120 帧") && Time.GetTicksMsec()<deadline) await WaitFrames(4);
            string label = $"显示 {visible} / 跟随 {follows}";
            Check(reading.TextContent.StartsWith(label) && reading.TextContent.Contains("120 帧"),"timing "+reading.TextContent);
            var resources = ReadResources();
            Check(resources.WorldBindings==follows && resources.Nodes>1000 && resources.VisibleBatches>0, "comparison resources");
            string previous = page.Get<Yio.TextElement>("meter-prev").TextContent;
            if (states.Count>0) Check(previous.Contains("120 帧"),"previous profile lost");
            using var screen = await HostImage(directory,$"E05-compare-{states.Count}");
            Check(CountVisibleBars(screen)==visible,"pixel count "+CountVisibleBars(screen)+" expected "+visible);
            states.Add(new {action,visible,follows,resources,timing=reading.TextContent,previous});
        }
        await OpenCatalogSpecimen("E05");
        await WaitFrames(8);
        Check(stage.WorldBindingCount==0 && ReadResources().Nodes==lastProfile.Before.Nodes,"comparison leaked");
        File.WriteAllText(Path.Combine(directory,"E08.json"),JsonSerializer.Serialize(states));
    }
}
