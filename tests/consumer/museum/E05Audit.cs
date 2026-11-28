using Godot;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;

public partial class Museum
{
    async Task MeasureSpecimen(string directory)
    {
        Open("E05");
        await WaitFrames(16);
        await Touch("start-profile");
        await WaitFrames(8);
        using (var bars = await HostImage(directory,"E05-500-bars")) {
            int visible = 0;
            bars.Convert(Godot.Image.Format.Rgba8);
            byte[] pixels = bars.GetData();
            int width = bars.GetWidth();
            bool Green(int x, int y) {
                int i=(y*width+x)*4;
                return pixels[i]==0xa4 && pixels[i+1]==0xce && pixels[i+2]==0x8e;
            }
            for (int y=1;y<bars.GetHeight();y++)
                for (int x=1;x<bars.GetWidth();x++)
                    if (Green(x,y) && !Green(x-1,y) && !Green(x,y-1)) visible++;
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
    }
}
