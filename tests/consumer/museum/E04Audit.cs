using System.IO;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class Museum
{
    async Task MeasureSpecimen(string directory)
    {
        Open("E04");
        await WaitFrames(8);
        await Touch("device-mark");
        await Touch("device-refresh");
        string Read(string id) => page.Get<TextElement>("device-"+id).TextContent;
        Check(Read("life").EndsWith("标记 1"),"lost marker");
        Check(Read("package").StartsWith("YPKG ") && Read("package").Contains("SHA-256"),"missing YPKG header");
        Check(Read("window").Contains("960 × 540"),"viewport readout");
        File.WriteAllText(Path.Combine(directory,"E04.json"),JsonSerializer.Serialize(new {
            device=Read("platform"),host=Read("host"),window=Read("window"),resource=Read("package"),life=Read("life"),
        }));
        using var frame=await HostImage(directory,"E04");
        await Touch("open-home");
        Check(refreshDevice == null,"device observer survived leaving E04");
    }
}
