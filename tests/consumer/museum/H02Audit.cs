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
        Open("H02");
        await WaitFrames(15);
        var camera = GetNode<Camera3D>("ProjectionWorld/Camera");
        var target = GetNode<Node3D>("ProjectionWorld/Target");
        var pin = page.Get<Yio.Node>("world-pin");
        var states = new List<object>();
        foreach (var (id, visible, bindings) in new[] {
            ("initial", true, 2), ("move-camera", true, 2), ("target-out", false, 2),
            ("target-behind", false, 2), ("return",true,2), ("target-destroy", false, 0),
        }) {
            if (id != "initial") await Touch(id == "return" ? "move-camera" : id);
            await WaitFrames(5);
            var position = pin.Geometry.WorldRect;
            var got = new Vector2(position.X,position.Y);
            if (visible) {
                var projection = stage.ToDesign(camera.UnprojectPosition(target.GlobalPosition) + new Vector2(-6,-26));
                Check(got.DistanceTo(projection) < .6f, id+" projected "+projection+" got "+got);
            } else Check(got.X < -900 && got.Y < -900, "visible pin at "+got+" after "+id);
            Check(stage.WorldBindingCount == bindings, id+" bindings "+stage.WorldBindingCount);
            var reading = page.Get<TextElement>("world-reading").TextContent;
            states.Add(new {id,visible,bindings,x = position.X,y = position.Y,reading});
            using var frame = await HostImage(directory,"H02-"+id);
            if (visible) {
                var svg = frame.GetPixel((int)got.X+6,(int)got.Y+6).ToHtml(false);
                Check(svg == "d06648", "missing screen pin "+svg);
                var center = camera.UnprojectPosition(target.GlobalPosition);
                var gold = frame.GetPixel((int)center.X,(int)center.Y);
                Check(gold.R > gold.B+.3f && gold.G > gold.B+.15f, "missing billboard "+gold);
            }
            if (id == "target-destroy") Check(!GodotObject.IsInstanceValid(target), "target still exists");
        }
        await Touch("open-home");
        await WaitFrames();
        Check(stage.WorldBindingCount == 0 && !GodotObject.IsInstanceValid(camera), "camera or binding leaked");
        File.WriteAllText(Path.Combine(directory,"H02.json"),JsonSerializer.Serialize(states));
        await MeasureDepth(directory);
    }

    async Task MeasureDepth(string directory)
    {
        Open("H02");
        await WaitFrames();
        await OpenCatalogSpecimen("H04");
        await WaitFrames(12);
        var world = GetNode<Node3D>("DepthWorld");
        var camera = world.GetNode<Camera3D>("Camera");
        string[] names = {"a","b","c"};
        var states = new List<object>();
        int firstWidth = 0;
        foreach (var id in new[] {"initial","shift-targets","shift-view","move-wall","change-depth"}) {
            if (id != "initial") await Touch(id);
            await WaitFrames(8);
            using var image = await HostImage(directory,"H02-depth-"+id);
            Check(image.GetPixel(34,198).ToHtml(false)=="f0eee6","world clear color changed");
            var rows = new List<object>();
            for (int i=0; i<names.Length; i++) {
                string name = names[i];
                var anchor = world.GetNode<Node3D>("Anchor-"+name);
                var center = camera.UnprojectPosition(anchor.GlobalPosition);
                var box = page.Get<Yio.Container>("pin-"+name).Geometry.WorldRect;
                var fill = page.Get<Yio.Container>("fill-"+name).Geometry.WorldRect.Width;
                Check(new Vector2(box.X,box.Y).DistanceTo(center-new Vector2(26,32)) < .7f && Math.Abs(box.Width-52) < .01f, id+" pin "+name);
                Check(fill == (id == "initial" ? new[] {15,29,43} : new[] {44,20,32})[i], id+" fill "+name);
                Check(image.GetPixel((int)box.X+4,(int)box.Y+3).ToHtml(false) == "d06648", id+" screen meter hidden");
                int x = Mathf.RoundToInt(center.X), y = Mathf.RoundToInt(center.Y);
                bool Gold(int column) {
                    var c = image.GetPixel(column,y);
                    return c.R>.7f && c.G>c.B+.2f && c.R>c.B+.35f;
                }
                int width = 0;
                if (Gold(x)) {
                    int left=x, right=x;
                    while (left>0 && Gold(left-1)) left--;
                    while (right+1<image.GetWidth() && Gold(right+1)) right++;
                    width = right-left+1;
                }
                bool blocked = i==1 && world.GetNode<MeshInstance3D>("Wall").Visible;
                float depth = camera.GlobalPosition.Z-anchor.GlobalPosition.Z;
                float expected = 64f*.008f*image.GetHeight()/depth;
                Check(blocked ? width==0 : Math.Abs(width-expected)<3, id+" "+name+" billboard pixels "+width+" expected "+expected);
                if (i==0 && id=="initial") firstWidth = width;
                if (i==0 && id=="change-depth") Check(Math.Abs(width-firstWidth/2f)<2, "doubled depth did not halve billboard");
                rows.Add(new {name,x=box.X,y=box.Y,fill,width,blocked});
            }
            states.Add(new {id,rows});
        }
        await Touch("burst");
        await WaitFrames(3);
        var root = page;
        var sparks = root.Query(".burst");
        Check(sparks.Count == 3 && stage.WorldBindingCount == 9, "missing three transient follows");
        var ink = ((Yio.Container)sparks[2]).Get<Yio.Container>("spark");
        var early = ink.Geometry.WorldRect;
        using var first = await HostImage(directory,"H02-depth-rise");
        ulong sampleAt = Time.GetTicksMsec()+240;
        while (Time.GetTicksMsec() < sampleAt) await WaitFrames(2);
        var later = ink.Geometry.WorldRect;
        using var next = await HostImage(directory,"H02-depth-fade");
        var p = first.GetPixel((int)early.X+5,(int)early.Y+5);
        var q = next.GetPixel((int)later.X+5,(int)later.Y+5);
        Check(later.Y < early.Y-2 && Math.Abs(p.R-q.R)>.03f,$"transient y {early.Y} to {later.Y}, color {p} to {q}");
        ulong deadline = Time.GetTicksMsec()+3000;
        while (root.Query(".burst").Count!=0 && Time.GetTicksMsec()<deadline) await WaitFrames();
        Check(stage.WorldBindingCount==6 && root.Query(".burst").Count==0,"transient bindings leaked");
        await Touch("burst");
        await OpenCatalogSpecimen("H02");
        await WaitFrames(8);
        Check(!GodotObject.IsInstanceValid(world) && stage.WorldBindingCount==2,"leaving during burst retained world");
        File.WriteAllText(Path.Combine(directory,"H04.json"),JsonSerializer.Serialize(states));
    }
}
