using System;
using System.IO;
using System.Threading.Tasks;
using Godot;

public partial class Museum
{
    partial void StartAudit(string[] args)
    {
        if (args.Length == 2 && args[0] == "--host-audit") _ = RunHostAudit(args[1]);
    }

    async Task RunHostAudit(string directory)
    {
        try {
            await MeasureSpecimen(directory);
            GD.Print("MUSEUM_HOST_OK");
            GetTree().Quit();
        } catch (Exception ex) {
            GD.PushError(ex.ToString());
            GetTree().Quit(1);
        }
    }

    static void Check(bool condition, string reason)
    {
        if (!condition) throw new InvalidOperationException(reason);
    }

    async Task WaitFrames(int frames = 4)
    {
        while (frames-- > 0) await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    async Task Touch(string id)
    {
        var box = page.Get<Yio.Node>(id).Geometry.WorldRect;
        var pos = stage.ToViewport(new Vector2(box.X+box.Width/2, box.Y+box.Height/2));
        Check(GetViewport().GetVisibleRect().HasPoint(pos), id + " is outside the viewport");
        Input.ParseInputEvent(new InputEventMouseMotion { Position = pos });
        await WaitFrames(2);
        foreach (bool down in new[] { true, false }) {
            Input.ParseInputEvent(new InputEventMouseButton { Position = pos, ButtonIndex = MouseButton.Left, Pressed = down });
            await WaitFrames(2);
        }
    }

    async Task OpenCatalogSpecimen(string id)
    {
        if (current != "home") await Touch("open-home");
        await Touch("group-" + id[0]);
        var entry = page.Get<Yio.Button>("open-" + id);
        var y = entry.Geometry.WorldRect.Y - page.Geometry.WorldRect.Y;
        page.ScrollTo(new Yio.YioVector2(0, page.ScrollPos.Y + y - 150), Yio.ScrollBehavior.Instant);
        await WaitFrames();
        await Touch(entry.Id);
        Check(current == id, "Catalog did not open " + id);
    }

    async Task<Godot.Image> HostImage(string dir, string name)
    {
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        var frame = GetViewport().GetTexture().GetImage();
        Check(frame.SavePng(Path.Combine(dir,name+".png")) == Error.Ok, name);
        return frame;
    }
}
