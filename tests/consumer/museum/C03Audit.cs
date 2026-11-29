using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class Museum
{
    async Task MeasureSpecimen(string directory)
    {
        Open("C03");
        await WaitFrames(18);
        var pane = page.Get<Yio.Container>("list-window");
        var states = new List<object>();
        foreach (var (action, expectedFirst, expectedId, count) in new[] {
            ("initial",0,0,10000), ("pick",0,0,10000), ("list-jump",8000,8000,10000),
            ("list-home",0,0,10000), ("list-insert",0,10000,10001),
            ("list-update",0,10000,10001), ("list-delete",0,0,10000),
        }) {
            if (action == "pick") {
                var box = pane.Geometry.WorldRect;
                var pos = stage.ToViewport(new Vector2(box.X+26,box.Y+12));
                foreach(bool down in new[] {true,false}) {
                    Input.ParseInputEvent(new InputEventMouseButton {Position=pos,Pressed=down,ButtonIndex=MouseButton.Left});
                    await WaitFrames(2);
                }
            } else if (action != "initial") await Touch(action);
            await WaitFrames(4);
            using var snapshot = JsonDocument.Parse(stage.Host.DumpSceneJson());
            var nodes = snapshot.RootElement.EnumerateArray().ToDictionary(n=>n.GetProperty("node_id").GetUInt64());
            var state = nodes.Values.Single(n=>n.GetProperty("id").GetString()=="spec-list").GetProperty("list");
            int slots = state.GetProperty("slots").GetInt32();
            int exits = state.GetProperty("exiting").GetArrayLength();
            Check(slots < 18 && state.GetProperty("count").GetInt32() == count, $"{action}: count/slots {slots}");
            var active = state.GetProperty("active").EnumerateArray().ToDictionary(a=>a[0].GetInt32(),a=>nodes[a[1].GetUInt64()]);
            var first = active[expectedFirst]; var layout=first.GetProperty("layout");
            Check(Math.Abs(first.GetProperty("world_matrix")[5].GetSingle()-pane.Geometry.WorldRect.Y)<1,action+" first offset");
            Check(layout.GetProperty("h").GetSingle() == (expectedId%3==2 ? 38 : 26),action+" row height");
            var visible = page.Query<ListItem>().Where(item=>!item.IsDisposed &&
                Math.Abs(item.Geometry.WorldRect.Y-pane.Geometry.WorldRect.Y)<1).ToArray();
            string suffix = action == "list-update" ? "2" : "1";
            string label = $"[{expectedFirst}]  记录 {expectedId:D5}  /  v{suffix}";
            Check(visible.Any(item=>item.Query<TextElement>()[0].TextContent == label),action+" label "+label);
            bool picked = first.GetProperty("classes").GetString().Split(' ').Contains("picked");
            Check(picked == (action != "initial" && expectedId == 0),action+" picked state");
            if (action == "list-delete") {
                Check(exits == 1,"missing exit animation");
                using var frame = await HostImage(directory,"C03-delete");
            }
            string selected = page.Get<TextElement>("list-selection").TextContent;
            states.Add(new {action,count,expectedFirst,expectedId,label,slots,exits,selected,picked});
        }
        await Touch("list-jump");
        await ToSignal(GetTree().CreateTimer(.65), SceneTreeTimer.SignalName.Timeout);
        await Touch("list-home");
        using var final = JsonDocument.Parse(stage.Host.DumpSceneJson());
        var summary = final.RootElement.EnumerateArray().Single(n=>n.GetProperty("id").GetString()=="spec-list").GetProperty("list");
        Check(summary.GetProperty("exiting").GetArrayLength()==0,"exit retained");
        Check(page.Get<TextElement>("list-pool").TextContent.Split("复用 ")[1] != "0","no slot reuse");
        await Touch("open-home");
        await WaitFrames();
        Check(!stage.Host.DumpSceneJson().Contains("\"spec-list\""),"list survived closure");
        File.WriteAllText(Path.Combine(directory,"C03.json"),JsonSerializer.Serialize(states));
    }
}
