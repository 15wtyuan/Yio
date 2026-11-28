using Godot;
using System;
using System.Collections.Generic;
using System.IO;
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
    }
}
