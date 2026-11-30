using Godot;
using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class ExportProbe : Godot.Node
{
    async Task Frames(int count) { while(count-->0) await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame); }
    public override async void _Ready()
    {
        try
        {
            var args=OS.GetCmdlineUserArgs();
            string output=args[0];
            var stage=new GodotStageDriver();AddChild(stage);
            var page=stage.Instantiate("main","main");
            var button=page.Get<Yio.Button>("collect");
            var count=page.Get<TextElement>("count");
            var icon=page.Get<Yio.Image>("item");
            int collected=0;
            button.Clicked+=()=>{button.Classes.Add("chosen");count.TextContent="Items "+(++collected);icon.Src="icons/b.png";};
            await Frames(10);
            var r=button.Geometry.WorldRect;
            var point=stage.ToViewport(new Vector2(r.X+r.Width/2,r.Y+r.Height/2));
            var image=icon.Geometry.WorldRect;
            async Task<string> ColorAt(string name)
            {
                await ToSignal(RenderingServer.Singleton,RenderingServer.SignalName.FramePostDraw);
                using var pixels=GetViewport().GetTexture().GetImage();
                pixels.SavePng(Path.Combine(output,name+".png"));
                var p=stage.ToViewport(new Vector2(image.X+image.Width/2,image.Y+image.Height/2));
                return pixels.GetPixel((int)p.X,(int)p.Y).ToHtml(false);
            }
            string before=await ColorAt("export-before");
            var ready=Path.Combine(output,"ready.json");
            var window=GetWindow();
            var hwnd=OperatingSystem.IsWindows()
                ? DisplayServer.WindowGetNativeHandle(DisplayServer.HandleType.WindowHandle,window.GetWindowId()) : 0;
            File.WriteAllText(ready+".tmp",JsonSerializer.Serialize(new{x=point.X,y=point.Y,title=window.Title,hwnd}));
            File.Move(ready+".tmp",ready,true);
            if(Array.IndexOf(args,"--engine-input")>=0)
            {
                Input.ParseInputEvent(new InputEventMouseButton{Position=point,ButtonIndex=MouseButton.Left,Pressed=true});await Frames(3);
                Input.ParseInputEvent(new InputEventMouseButton{Position=point,ButtonIndex=MouseButton.Left,Pressed=false});
            }
            for(int i=0;i<1200 && collected==0;i++)await Frames(1);
            await Frames(4);
            string after=await ColorAt("export-after");
            using var gd=ClassDB.Instantiate("YioDocument").AsGodotObject();
            string native=gd.Call("runtime_version").AsString();
            using var catalog=JsonDocument.Parse(stage.ReadTextFile("yio.runtime.json"));
            var face=catalog.RootElement.GetProperty("fonts").EnumerateArray().Single(f=>f.GetProperty("default").GetBoolean());
            string family=face.GetProperty("family").GetString();
            string fontHash=Convert.ToHexString(SHA256.HashData(stage.ReadBytesFile("fonts/"+face.GetProperty("file").GetString()))).ToLowerInvariant();
            using var tree=JsonDocument.Parse(stage.Host.DumpSceneJson());
            var text=tree.RootElement.EnumerateArray().Single(n=>n.GetProperty("id").GetString()=="count").GetProperty("text");
            if(collected!=1 || count.TextContent!="Items 1" || before==after || family!="Interface" ||
               text.GetProperty("rows")[0].GetProperty("content").GetString()!="Items 1")
                throw new InvalidOperationException($"export interaction or resources: {collected}/{before}/{after}");
            File.WriteAllText(Path.Combine(output,"export.json"),
                JsonSerializer.Serialize(new{collected,label=count.TextContent,before,after,font=family,fontHash,native,icon=icon.Src}));
            GetTree().Quit();
        }catch(Exception e){GD.PushError(e.ToString());GetTree().Quit(1);}
    }
}
