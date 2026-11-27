using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class WorldProbe : Godot.Node
{
    string capture;
    readonly List<string> clicks=new();
    async Task Frames(int n){while(n-->0)await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);}
    static void Require(bool x,string reason){if(!x)throw new InvalidOperationException(reason);}
    async Task<Godot.Image> Image(string name)
    {
        await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
        var img=GetViewport().GetTexture().GetImage();
        if(capture!=null)img.SavePng(Path.Combine(capture,name+".png"));
        return img;
    }
    async Task Click()
    {
        var pos=new Vector2(256,151);
        foreach(bool pressed in new[]{true,false})
        {
            Input.ParseInputEvent(new InputEventMouseButton{Position=pos,ButtonIndex=MouseButton.Left,Pressed=pressed});
            await Frames(3);
        }
    }
    public override async void _Ready()
    {
        try
        {
            capture=OS.GetCmdlineUserArgs().FirstOrDefault();
            var cam=new Camera3D{Position=new Vector3(0,0,5),Current=true};AddChild(cam);
            var anchor=new Node3D{Position=new Vector3(1,0,0)};AddChild(anchor);
            var stage=new GodotStageDriver();AddChild(stage);
            var page=stage.Instantiate("main","world");
            var slot=page.Get<Yio.Image>("model");var sign=page.Get<Yio.Container>("sign");
            var pin=page.Get<Yio.Container>("pin");
            page.Get<Yio.Button>("base").Clicked+=()=>clicks.Add("base");
            await Frames(5);
            var model=new Node3D();
            var material=new StandardMaterial3D{ShadingMode=BaseMaterial3D.ShadingModeEnum.Unshaded,AlbedoColor=new Color(.1f,.8f,.3f)};
            model.AddChild(new MeshInstance3D{Mesh=new BoxMesh{Size=new Vector3(1.8f,1.8f,1)},MaterialOverride=material});
            model.AddChild(new Camera3D{Position=new Vector3(0,0,3),Projection=Camera3D.ProjectionType.Orthogonal,Size=2.1f,Current=true});
            var native=stage.BindNativeScene(slot,model);
            var mount=stage.MountInWorld(sign,anchor,.024f);
            var follow=stage.FollowWorld(pin,anchor,cam,new Vector2(0,-18));
            await Frames(10);
            Vector2 Projection() => cam.UnprojectPosition(anchor.GlobalPosition);
            void CheckPin(){
                var projected=Projection()+new Vector2(0,-18);
                var actual=pin.Geometry.WorldRect;
                Require(new Vector2(actual.X,actual.Y).DistanceTo(projected)<1,"projection "+projected+" vs "+actual.X+","+actual.Y);
            }
            CheckPin();var first=Projection();
            var top=new GodotStageDriver{StageOrder=8};AddChild(top);
            var overlay=top.Instantiate("main","overlay");
            overlay.Get<Yio.Button>("menu").Clicked+=()=>clicks.Add("menu");await Frames(5);
            await Click();Require(string.Join(",",clicks)=="menu","overlay capture");
            using(var img=await Image("stacked"))
            {
                var green=img.GetPixel(34,55);var band=img.GetPixel(49,55);
                var plaque=img.GetPixel((int)first.X+7,(int)first.Y+2);
                var menu=img.GetPixel(232,145);
                Require(green.G>green.R+.25 && band.R>band.B+.35 && plaque.B>plaque.R+.2 && menu.B>menu.G+.15,
                    $"compositing: model={green}, front={band}, world={plaque}, overlay={menu}");
            }
            top.QueueFree();await Frames(4);await Click();
            Require(string.Join(",",clicks)=="menu,base","independent base");
            cam.Position=new Vector3(.6f,.4f,5);anchor.Position=new Vector3(-.5f,.2f,0);
            slot.Transform.Position=new YioVector2(18,12);await Frames(6);CheckPin();var second=Projection();
            Require(first.DistanceTo(second)>20,"camera movement");
            using(var moved=await Image("moved")){
                var p=moved.GetPixel(77,72);Require(p.G>p.R+.25,"moved native slot");
            }
            anchor.Position=new Vector3(20,0,0);await Frames(4);
            Require(pin.Geometry.WorldRect.X < -1000,"screen exit");
            anchor.Position=new Vector3(0,.3f,0);await Frames(5);CheckPin();
            model.QueueFree();await Frames(4);Require(stage.WorldBindingCount==2 && slot.Src.Contains("a"),"native release");
            anchor.QueueFree();await Frames(5);Require(stage.WorldBindingCount==0,"world release");
            native.Dispose();mount.Dispose();follow.Dispose();
            using var released=await Image("released");
            var json=JsonSerializer.Serialize(new{clicks,first=new[]{first.X,first.Y},moved=new[]{second.X,second.Y},released=stage.WorldBindingCount});
            if(capture!=null)File.WriteAllText(Path.Combine(capture,"world.json"),json);
            GD.Print("YIO_WORLD_OK "+json);GetTree().Quit();
        }catch(Exception e){GD.PushError(e.ToString());GetTree().Quit(1);}
    }
}
