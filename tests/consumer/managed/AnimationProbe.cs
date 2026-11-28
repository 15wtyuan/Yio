using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class AnimationProbe : Godot.Node
{
    async Task Frames(int n){for(int i=0;i<n;i++)await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);}
    static void Require(bool ok,string message){if(!ok)throw new InvalidOperationException(message);}

    async Task VerifyIndependentTweenCallbacks(Yio.Container node)
    {
        var completed = new List<string>();
        node.Tween(TweenChannel.Opacity).From(1).To(.9f).Duration(.4f)
            .Tag(23).OnComplete(_ => completed.Add("opacity")).Start();
        node.Tween(TweenChannel.Rotation).From(0).To(.05f).Duration(.01f)
            .Tag(23).OnComplete(_ => completed.Add("rotation")).Start();
        await Frames(5);
        Require(string.Join(",", completed) == "rotation", "short tween finished first: " + string.Join(",", completed));
        await Frames(24);
        Require(string.Join(",", completed) == "rotation,opacity", "each channel receives its completion once");
    }

    public override async void _Ready()
    {
        try
        {
            var stage=new GodotStageDriver();AddChild(stage);
            var page=stage.Instantiate("main","animation");
            var bar=page.Get<Yio.Container>("bar");
            var track=page.Get<Yio.Container>("track");
            var log=new List<string>();
            var args=OS.GetCmdlineUserArgs();
            await Frames(5);
            bar.Classes.Add("open");track.Classes.Add("intro");await Frames(3);
            float delayed=track.Geometry.WorldRect.X;
            await Frames(6);
            float intermediate=bar.Geometry.WorldRect.Width;
            Require(delayed==0 && intermediate>40 && intermediate<180,"delayed entry and tween "+delayed+"/"+intermediate);
            bar.Classes.Add("half");await Frames(24);
            float width=bar.Geometry.WorldRect.Width,x=track.Geometry.WorldRect.X;
            Require(Math.Abs(width-100)<1 && Math.Abs(x-60)<1,"retarget "+width+"/"+x);
            if(args.Length>0)
            {
                await ToSignal(RenderingServer.Singleton,RenderingServer.SignalName.FramePostDraw);
                using var pixels=GetViewport().GetTexture().GetImage();
                var color=pixels.GetPixel(12,23);
                Require(color.R>0.29f&&color.R<0.37f,"nested opacity "+color);
                pixels.SavePng(Path.Combine(args[0],"godot.png"));
            }
            track.Classes.Remove("intro");await Frames(2);
            var handle=track.Play("pulse",.35f).OnStart(()=>log.Add("start")).OnKey(.5f,()=>log.Add("half")).OnEnd(()=>log.Add("end"));
            await Frames(5);handle.Pause();float stoppedAt=handle.Time;await Frames(7);
            Require(Math.Abs(stoppedAt-handle.Time)<.001,"pause");
            handle.Resume();await Frames(30);
            Require(!handle.IsPlaying && string.Join(",",log)=="start,half,end","callback order "+string.Join(",",log));
            var cancelled=track.Play("pulse",1f).OnEnd(()=>log.Add("late"));
            await Frames(2);cancelled.Stop();await Frames(4);Require(!cancelled.IsPlaying,"stop");
            page.Context.CallLater(.04f,()=>log.Add("timer"));
            bar.Tween(TweenChannel.Height).FromPx(16).ToPx(35).Duration(.3f).OnComplete(_=>log.Add("superseded")).Start();
            await Frames(5);
            bar.Tween(TweenChannel.Height).FromPx(bar.Geometry.WorldRect.Height).ToPx(28).Duration(.15f).OnComplete(_=>log.Add("height")).Start();
            await Frames(18);float height=bar.Geometry.WorldRect.Height;
            Require(Math.Abs(height-28)<1 && log.Contains("timer") && log.Contains("height") && !log.Contains("superseded"),"program tween "+height);
            await VerifyIndependentTweenCallbacks(bar);
            var removed=track.Play("pulse",.4f).OnEnd(()=>log.Add("removed"));
            page.Dispose();await Frames(40);
            Require(!removed.IsPlaying && !log.Contains("late") && !log.Contains("removed"),"disposed handles");
            var json=JsonSerializer.Serialize(new{intermediate,width,x,height,stoppedAt,log});
            if(args.Length>0)File.WriteAllText(Path.Combine(args[0],"animation.json"),json);
            GD.Print("YIO_ANIMATION_OK "+json);GetTree().Quit();
        }catch(Exception e){GD.PushError(e.ToString());GetTree().Quit(1);}
    }
}
