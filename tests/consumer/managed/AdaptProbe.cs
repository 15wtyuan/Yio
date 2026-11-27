using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class AdaptProbe : Godot.Node
{
    GodotStageDriver stage;
    public override async void _Ready()
    {
        try
        {
            stage = new GodotStageDriver();
            AddChild(stage);
            var page = stage.Instantiate("main","layout");
            var action = page.Get<Yio.Button>("action");
            var story = page.Get<Yio.Container>("story");
            var pin = page.Get<Yio.Container>("pin");
            int clicks = 0;
            action.Clicked += () => clicks++;
            var observations = new List<object>();
            var lineCounts = new HashSet<uint>();
            var args = OS.GetCmdlineUserArgs();
            stage.SetSafeInsets(new Vector4(32,24,16,12));
            foreach (var size in new[] {new Vector2I(640,360),new Vector2I(480,480)})
            {
                GetWindow().Size = size;
                await Frames(8);
                foreach (var mode in new[] {"letterbox","fit-width","fit-height"})
                {
                    if (!stage.SetAdaptMode(mode)) throw new InvalidOperationException("unknown mode");
                    await Frames(5);
                    float w=size.X,h=size.Y;
                    float scale = mode=="fit-width" ? w/320 : mode=="fit-height" ? h/180 : Math.Min((w-48)/320,(h-36)/180);
                    float rw = mode=="letterbox" ? 320 : w/scale;
                    float rh = mode=="letterbox" ? 180 : h/scale;
                    var offset = mode=="letterbox" ? new Vector2(32+(w-48-320*scale)/2,24+(h-36-180*scale)/2) : Vector2.Zero;
                    Near(stage.LayoutSize.X,rw,"root width");
                    Near(stage.LayoutSize.Y,rh,"root height");
                    Near(stage.LayoutTransform.X.X,scale,"scale");
                    var a = action.Geometry.WorldRect;
                    var bg = page.Geometry.WorldRect;
                    Near(bg.Width,rw,"background width");
                    Near(bg.Height,rh,"background height");
                    Near(pin.Geometry.WorldRect.X,rw-18,"right anchor");
                    Near(pin.Geometry.WorldRect.Y,rh-21,"bottom anchor");
                    Near(a.X,mode=="letterbox"?0:32/scale,"safe left");
                    Near(a.Y,mode=="letterbox"?0:24/scale,"safe top");
                    var pos=offset+new Vector2(a.X+a.Width/2,a.Y+a.Height/2)*scale;
                    int before=clicks;
                    Input.ParseInputEvent(new InputEventMouseMotion{Position=pos}); await Frames(2);
                    Input.ParseInputEvent(new InputEventMouseButton{Position=pos,ButtonIndex=MouseButton.Left,Pressed=true}); await Frames(2);
                    Input.ParseInputEvent(new InputEventMouseButton{Position=pos,ButtonIndex=MouseButton.Left,Pressed=false}); await Frames(3);
                    if (clicks!=before+1) throw new InvalidOperationException("missed click "+mode);
                    var box=story.Geometry.WorldRect;
                    var measured=stage.Host.Context.MeasureText(story.TextContent,"Interface",16,box.Width);
                    lineCounts.Add(measured.LineCount);
                    if (measured.LineCount<2 || box.Height<30) throw new InvalidOperationException($"nested text did not wrap: {box.Width}x{box.Height} lines={measured.LineCount}");
                    observations.Add(new {mode,w,h,rw,rh,scale,buttonX=a.X,buttonY=a.Y,lines=measured.LineCount,textWidth=box.Width,textHeight=box.Height,clicks});
                    if(args.Length>0 && mode=="fit-width")
                    {
                        await ToSignal(RenderingServer.Singleton,RenderingServer.SignalName.FramePostDraw);
                        using var frame=GetViewport().GetTexture().GetImage();
                        var sample=stage.ToViewport(new Vector2(a.X+4,a.Y+4));
                        var color=frame.GetPixel((int)sample.X,(int)sample.Y).ToHtml(false);
                        if(frame.SavePng(Path.Combine(args[0],$"adapt-{size.X}x{size.Y}.png"))!=Error.Ok) throw new IOException("could not save frame");
                        if(color!="dfb66e") throw new InvalidOperationException($"button pixel {color} at {sample}");
                    }
                }
            }
            if(lineCounts.Count<2) throw new InvalidOperationException("resize failed to change line breaking");
            if(args.Length>0) File.WriteAllText(Path.Combine(args[0],"adapt.json"),JsonSerializer.Serialize(observations,new JsonSerializerOptions{WriteIndented=true}));
            GD.Print("YIO_ADAPT_OK "+JsonSerializer.Serialize(observations));
            GetTree().Quit();
        }
        catch(Exception e){ GD.PushError(e.ToString()); GetTree().Quit(1); }
    }
    static void Near(float value,float expected,string label) { if(Math.Abs(value-expected)>1.1f) throw new InvalidOperationException($"{label}: {value}, expected {expected}"); }
    async Task Frames(int count){ for(int i=0;i<count;i++) await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame); }
}
