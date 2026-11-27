using Godot;
using System;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class ControlsProbe : Godot.Node
{
    GodotStageDriver stage;
    Yio.Container page;
    async Task Frames(int n){for(int i=0;i<n;i++)await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);}
    async Task Click(string id,float fraction=.5f)
    {
        var r=page.Get<Yio.Node>(id).Geometry.WorldRect;
        var pos=stage.ToViewport(new Vector2(r.X+r.Width*fraction,r.Y+r.Height/2));
        Input.ParseInputEvent(new InputEventMouseMotion{Position=pos});await Frames(2);
        Input.ParseInputEvent(new InputEventMouseButton{Position=pos,ButtonIndex=MouseButton.Left,Pressed=true});await Frames(2);
        Input.ParseInputEvent(new InputEventMouseButton{Position=pos,ButtonIndex=MouseButton.Left,Pressed=false});await Frames(4);
    }
    async Task Key(Godot.Key key,uint unicode=0)
    {
        Input.ParseInputEvent(new InputEventKey{Keycode=key,Unicode=unicode,Pressed=true});await Frames(2);
        Input.ParseInputEvent(new InputEventKey{Keycode=key,Pressed=false});await Frames(2);
    }
    public override async void _Ready()
    {
        try
        {
            stage=new GodotStageDriver();AddChild(stage);page=stage.Instantiate("main","controls");
            var action=page.Get<Yio.Button>("action");int clicks=0;action.Clicked+=()=>clicks++;
            var field=page.Get<TextField>("field");var memo=page.Get<TextArea>("memo");
            var slider=page.Get<Yio.Slider>("volume");var sound=page.Get<Yio.Toggle>("sound");
            var progress=page.Get<Yio.ProgressBar>("progress");var tabs=page.Get<TabList>("tabs");
            var branch=page.Get<Yio.TreeItem>("branch");var combo=page.Get<Dropdown>("combo");
            var number=page.Get<NumberField>("count");
            await Frames(5);
            await Click("action");action.Disabled=true;await Click("action");
            await Click("field");await Key(Godot.Key.A,'A');
            await Click("memo");await Key(Godot.Key.B,'B');await Key(Godot.Key.Enter);await Key(Godot.Key.C,'C');
            await Click("count");await Key(Godot.Key.Up);
            slider.Classes.Add("skin");progress.Classes.Add("skin");progress.Value=65;await Frames(3);
            await Click("volume",.75f);await Click("sound");await Click("r2");
            await Click("t2");await Click("branch-row");await Click("combo");await Click("option2");
            var color=page.Get<Yio.Container>("thumb").Computed.Background.Value;
            var data=new{clicks,disabled=action.Disabled,field=field.Value,memo=memo.Value,number=number.Value,slider=slider.Value,
                progress=progress.Value,fill=page.Get<Yio.Container>("fill").Geometry.WorldRect.Width,sound=sound.IsChecked,
                radio=page.Get<RadioButton>("r2").IsChecked&&!page.Get<RadioButton>("r1").IsChecked,
                tab=tabs.SelectedIndex,expanded=branch.Expanded,combo=combo.SelectedIndex,skinned=Math.Abs(color.R-238f/255)<.01};
            var json=JsonSerializer.Serialize(data);
            if(clicks!=1||!data.disabled||data.field!="A"||data.memo!="B\nC"||data.number!=3||data.slider!=75||data.progress!=65||data.fill!=65||!data.sound||!data.radio||data.tab!=1||!data.expanded||data.combo!=1||!data.skinned)
                throw new InvalidOperationException(json);
            var args=OS.GetCmdlineUserArgs();
            if(args.Length>0){File.WriteAllText(Path.Combine(args[0],"godot.json"),json);
                await ToSignal(RenderingServer.Singleton,RenderingServer.SignalName.FramePostDraw);
                using var image=GetViewport().GetTexture().GetImage();image.SavePng(Path.Combine(args[0],"godot.png"));}
            GD.Print("YIO_CONTROLS_OK "+json);GetTree().Quit();
        }catch(Exception e){GD.PushError(e.ToString());GetTree().Quit(1);}
    }
}
