using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class ListProbe : Godot.Node
{
    GodotStageDriver stage;
    readonly List<int> rows = Enumerable.Range(0, 10000).ToList();
    readonly List<int> clicks = new();
    readonly HashSet<ListItem> seen = new();
    readonly List<object> samples = new();
    ListView list;
    Yio.Container pane;
    TextElement selection;
    int binds;
    string capture;

    async Task Frames(int count)
    {
        for (int i=0; i<count; i++) await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    void VerifySelectorLifetime()
    {
        using var host = new YioHost(320, 180, stage.Host.Backend);
        host.Context.LoadPackage("main", stage.ReadBytesFile("ui/main.pkg.bin"));
        var localList = host.Instantiate("main", "list").Get<ListView>("rows");
        var template = localList.GetTemplate("short");
        int calls = 0;
        localList.TemplateSelector = _ => { calls++; localList.TemplateSelector = null; return null; };
        localList.ItemCount = 4;
        Require(calls == 1 && localList.ItemCount == 0, "cancelled selector leaves the original count");

        calls = 0;
        localList.TemplateSelector = _ => {
            if (++calls == 1) localList.ItemCount = 2;
            return template;
        };
        localList.ItemCount = 4;
        Require(calls == 3 && localList.ItemCount == 2, "nested count change supersedes the outer selection");

        calls = 0;
        localList.TemplateSelector = _ => { calls++; localList.Dispose(); return null; };
        Require(calls == 1 && localList.IsDisposed && !host.IsDisposed, "disposing the list stops template selection");

        var last = host.Instantiate("main", "list").Get<ListView>("rows");
        calls = 0;
        last.TemplateSelector = _ => { calls++; host.Dispose(); return null; };
        last.ItemCount = 4;
        Require(calls == 1 && host.IsDisposed && last.IsDisposed, "closing the host stops template selection");
    }
    static void Require(bool value, string reason)
    {
        if (!value) throw new InvalidOperationException(reason);
    }
    JsonElement[] Nodes()
    {
        using var doc = JsonDocument.Parse(stage.Host.DumpSceneJson());
        return doc.RootElement.EnumerateArray().Select(n=>n.Clone()).ToArray();
    }
    JsonElement State() => Nodes().First(n=>n.GetProperty("id").GetString()=="rows").GetProperty("list");

    (int index, float y) Check(string action, int requested = -1)
    {
        var nodes=Nodes();
        var state=nodes.First(n=>n.GetProperty("id").GetString()=="rows").GetProperty("list");
        var bounds=pane.Geometry.WorldRect;
        var visible=new List<(int index,float top,float bottom)>();
        foreach (var slot in state.GetProperty("active").EnumerateArray())
        {
            int index=slot[0].GetInt32();
            var n=nodes.First(x=>x.GetProperty("node_id").GetUInt64()==slot[1].GetUInt64());
            float top=n.GetProperty("world_matrix")[5].GetSingle();
            float h=n.GetProperty("layout").GetProperty("h").GetSingle();
            Require(h==(rows[index]%3==2 ? 32 : 20),"template height at "+index+" = "+h);
            if (top+h>bounds.Y+.1 && top<bounds.Y+bounds.Height-.1) visible.Add((index,top,top+h));
        }
        visible.Sort((a,b)=>a.index.CompareTo(b.index));
        Require(visible.Count>0 && visible[0].top<=bounds.Y+.5 && visible[^1].bottom>=bounds.Y+bounds.Height-.5,"viewport gap "+action);
        for(int i=1;i<visible.Count;i++)
            Require(visible[i].index==visible[i-1].index+1 && Math.Abs(visible[i].top-visible[i-1].bottom)<.5,"discontinuous "+action);
        int slots=state.GetProperty("slots").GetInt32();
        Require(slots<30,"unbounded slots "+slots);
        if(requested>=0) Require(visible.Any(v=>v.index==requested),"scroll target "+requested);
        samples.Add(new{action,count=list.ItemCount,slots,first=visible[0].index,last=visible[^1].index,coverage=bounds.Height,binds});
        var pick=visible[1];
        return (pick.index,(pick.top+pick.bottom)/2);
    }
    async Task Click(float y)
    {
        var pos=stage.ToViewport(new Vector2(40,y));
        foreach(bool pressed in new[]{true,false})
        {
            Input.ParseInputEvent(new InputEventMouseButton{Position=pos,ButtonIndex=MouseButton.Left,Pressed=pressed});
            await Frames(2);
        }
    }
    async Task Picture(string name)
    {
        if(capture==null)return;
        await ToSignal(RenderingServer.Singleton,RenderingServer.SignalName.FramePostDraw);
        using var image=GetViewport().GetTexture().GetImage();
        image.SavePng(Path.Combine(capture,name+".png"));
    }
    public override async void _Ready()
    {
        try
        {
            capture=OS.GetCmdlineUserArgs().FirstOrDefault();
            stage=new GodotStageDriver();AddChild(stage);
            VerifySelectorLifetime();
            var page=stage.Instantiate("main","list");
            pane=page.Get<Yio.Container>("pane");list=page.Get<ListView>("rows");
            selection=page.Get<TextElement>("selection");
            var normal=list.GetTemplate("short");var tall=list.GetTemplate("tall");
            list.TemplateSelector=i=>rows[i]%3==2 ? tall : normal;
            list.ItemExitClass="leaving";
            list.BindItem=(item,index)=>{
                binds++;
                var label=item.Query<TextElement>()[0];
                label.TextContent="Letter "+rows[index];
                if(seen.Add(item))item.On<ClickEvent>(e=>{
                    int id=rows[item.Index];
                    Require(label.TextContent=="Letter "+id,"stale identity "+item.Index);
                    clicks.Add(id);selection.TextContent=label.TextContent;
                });
            };
            list.ItemCount=1000;await Frames(12);Check("1000");
            list.ItemCount=10000;await Frames(8);Check("10000");
            foreach (int target in new[]{520,8700,25,800})
            {
                list.ScrollToItem(target,ScrollBehavior.Instant);await Frames(10);
                var pick=Check("scroll",target);
                await Click(pick.y);Require(clicks[^1]==rows[pick.index],"wrong business id");
            }
            list.ScrollToItem(0,ScrollBehavior.Instant);await Frames(10);
            rows.Insert(1,12000);list.NotifyInserted(1);await Frames(8);Check("insert");
            int moved=rows[1];rows.RemoveAt(1);rows.Insert(3,moved);list.NotifyMoved(1,3);await Frames(8);Check("move");
            rows[3]=13002;int before=binds;list.RefreshItem(3);Require(binds==before+1,"targeted refresh");
            var victim=Check("refresh");
            int removed=rows[victim.index];rows.RemoveAt(victim.index);list.NotifyRemoved(victim.index);
            await Frames(4);
            var during=State().GetProperty("exiting");Require(during.GetArrayLength()==1,"exit lifetime");
            ulong ghost=during[0].GetUInt64();
            var retiring=Nodes().First(n=>n.GetProperty("node_id").GetUInt64()==ghost);
            float opacity=retiring.GetProperty("anim_op").GetSingle();
            Require(opacity>0 && opacity<1,"exit opacity "+opacity);
            await Picture("exit");await Click(victim.y);
            Require(clicks[^1]!=removed && clicks[^1]==rows[victim.index],"retiring pointer target");
            list.ScrollToItem(7000,ScrollBehavior.Instant);await Frames(4);Check("scroll during exit",7000);
            Require(State().GetProperty("active").EnumerateArray().All(s=>s[1].GetUInt64()!=ghost),"early recycle");
            await Frames(30);Require(State().GetProperty("exiting").GetArrayLength()==0,"exit cleanup");
            list.ScrollToItem(0,ScrollBehavior.Instant);await Frames(8);Check("return");
            await Picture("returned");
            var json=JsonSerializer.Serialize(new{samples,clicks,removed,exitOpacity=opacity,physicalRows=seen.Count});
            if(capture!=null)File.WriteAllText(Path.Combine(capture,"list.json"),json);
            Require(State().GetProperty("active").GetArrayLength() > 1, "multiple rows available for refresh");
            int closingBinds = 0;
            list.BindItem = (_, _) => { closingBinds++; stage.Host.Dispose(); };
            list.RefreshItems();
            Require(closingBinds == 1 && list.IsDisposed, "closing the host stops the current bind batch");
            GD.Print("YIO_LIST_OK "+json);GetTree().Quit();
        }catch(Exception e){GD.PushError(e.ToString());GetTree().Quit(1);}
    }
}
