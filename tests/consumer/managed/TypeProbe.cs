using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class TypeProbe : Godot.Node
{
    GodotStageDriver stage;
    readonly List<string> events = new();
    async Task Frames(int n) { for(int i=0;i<n;i++) await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame); }
    static void Require(bool value, string label) { if (!value) throw new InvalidOperationException(label); }
    JsonElement Text(string id)
    {
        using var dump = JsonDocument.Parse(stage.Host.DumpSceneJson());
        return dump.RootElement.EnumerateArray().First(n=>n.GetProperty("id").GetString()==id).GetProperty("text").Clone();
    }
    async Task Click(Vector2 pt)
    {
        Input.ParseInputEvent(new InputEventMouseMotion {Position=pt}); await Frames(2);
        Input.ParseInputEvent(new InputEventMouseButton {Position=pt,ButtonIndex=MouseButton.Left,Pressed=true}); await Frames(2);
        Input.ParseInputEvent(new InputEventMouseButton {Position=pt,ButtonIndex=MouseButton.Left,Pressed=false}); await Frames(3);
    }
    static unsafe void VerifyAtlasUpload()
    {
        const int pageCount = 37;
        var uploaded = new List<uint>();
        bool available = false, cleared = false;
        int warnings = 0;
        int Dirty(uint* ids, nuint capacity)
        {
            int count = Math.Min((int)capacity, pageCount);
            for (int i = 0; i < count; i++) ids[i] = (uint)i;
            return count;
        }
        int Read(uint page, uint* width, uint* height, byte* pixels, nuint capacity)
        {
            if (page == 23 && !available) return 0;
            if (capacity > 0) { *width = 1; *height = 1; pixels[0] = (byte)page; }
            return 1;
        }
        void Pull() => FontAtlasSync.Pull(Dirty, Read, () => cleared = true,
            (page, w, h, bytes, size) => {
                Require(w == 1 && h == 1 && size == 1 && bytes[0] == page, "atlas pixel");
                uploaded.Add(page);
            }, _ => warnings++);

        Pull();
        Require(!cleared && warnings == 1, "unread page remains dirty");
        available = true;
        uploaded.Clear();
        Pull();
        Require(cleared && uploaded.SequenceEqual(Enumerable.Range(0, pageCount).Select(i => (uint)i)),
                "every dirty page uploaded before acknowledgement");
    }

    async Task<object> ReviewLayout(Yio.Container page, string captureDirectory)
    {
        GetWindow().Size = new Vector2I(320, 180);
        var panel = page.Get<Yio.Container>("layout-review");
        panel.Classes.Add("visible");
        var row = panel.Get<Yio.Container>("flex-row");
        var widths = new List<object>();
        foreach (var mode in new[] { "default", "zero", "fixed" })
        {
            row.Classes.Remove("zero");
            if (mode != "default") row.Classes.Add(mode);
            await Frames(4);
            float info = row.Get<Yio.Node>("info").Geometry.WorldRect.Width;
            float action = row.Get<Yio.Node>("action").Geometry.WorldRect.Width;
            int lines = Text("title").GetProperty("lines").GetInt32();
            Require(Math.Abs(action - (mode == "fixed" ? 100f : 42.16f)) < 0.2f
                && Math.Abs(info + action - 300f) < 0.2f && lines > 1, "flex " + mode);
            widths.Add(new { mode, info, action, lines });
            if (mode == "default" && captureDirectory != null)
            {
                await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
                using var frame = GetViewport().GetTexture().GetImage();
                frame.SavePng(Path.Combine(captureDirectory, "type-godot-review.png"));
            }
        }
        var alignment = new Dictionary<string, float>();
        foreach (string id in new[] { "right", "center" })
        {
            float inkX = Text(id).GetProperty("links")[0].GetProperty("x").GetSingle();
            Require(Math.Abs(inkX) < 0.1f, "link outside its final text box: " + id);
            alignment[id] = inkX;
        }
        float fraction = Text("fraction").GetProperty("text_w").GetSingle();
        panel.Classes.Remove("visible");
        var editPanel = page.Get<Yio.Container>("edit-review");
        editPanel.Classes.Add("visible");
        await Frames(4);
        var input = editPanel.Get<Yio.TextField>("align-edit");
        var box = input.Geometry.WorldRect;
        var clicks = new List<object>();
        foreach (int x in new[] { 45, 58, 84, 109, 126, 160 })
        {
            await Click(stage.ToViewport(new Vector2(box.X + x, box.Y + box.Height / 2)));
            var selection = input.Selection;
            Require(selection.Start == selection.End, "click leaves an insertion point");
            clicks.Add(new { x, offset = selection.Start });
        }
        var zeroText = Text("zero-lines");
        float zeroHeight = editPanel.Get<Yio.Node>("zero-lines").Geometry.WorldRect.Height;
        Require(zeroHeight == 0 && zeroText.GetProperty("lines").GetInt32() == 2, "zero line-height");
        return new { widths, alignment, fraction, clicks, zeroHeight };
    }

    public override async void _Ready()
    {
        try
        {
            VerifyAtlasUpload();
            stage=new GodotStageDriver();
            AddChild(stage);
            var page=stage.Instantiate("main","type");
            var para=page.Get<Yio.Container>("rich");
            foreach(string id in new[]{"shop","bag"})
            {
                var link=para.Get<Yio.Link>(id);
                link.Clicked+=()=>events.Add(link.Href);
            }
            var args=OS.GetCmdlineUserArgs();
            var records=new List<object>();
            await Frames(6);
            var atlas = stage.Backend.Sprites.GetSprite(FontAtlasPath.Format(0));
            Require(atlas.Found, "initial font page");
            var label = page.Get<Yio.Node>("copy").Geometry.WorldRect;
            var sample = new Rect2I((int)label.X, (int)label.Y, (int)label.Width, (int)label.Height);
            async Task<byte[]> StaticLabel()
            {
                await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
                using var frame = GetViewport().GetTexture().GetImage();
                using var region = frame.GetRegion(sample);
                return region.GetData();
            }
            var firstLabel = await StaticLabel();
            para.Get<TextElement>("intro").TextContent="枫溪雪鹭";
            await Frames(6);
            Require(stage.Backend.Sprites.GetSprite(FontAtlasPath.Format(0)).Tex == atlas.Tex,
                    "adding glyphs replaced the font texture retained by static meshes");
            var secondLabel = await StaticLabel();
            Require(firstLabel.SequenceEqual(secondLabel), "static glyph pixels changed");
            foreach(int scale in new[]{1,2})
            {
                GetWindow().Size=new Vector2I(320,180)*scale;
                para.Classes.Remove("narrow");
                para.Get<TextElement>("intro").TextContent="去";
                await Frames(6);
                foreach(bool narrow in new[]{false,true})
                {
                    if(narrow)
                    {
                        para.Get<TextElement>("intro").TextContent="沿着地图寻找目的地，去";
                        para.Classes.Add("narrow");
                        await Frames(5);
                    }
                    var plain=Text("copy");
                    var rich=Text("rich");
                    var links=rich.GetProperty("links").EnumerateArray().ToArray();
                    Require(plain.GetProperty("rows").EnumerateArray().SelectMany(row=>row.GetProperty("fonts").EnumerateArray()).Select(f=>f.GetUInt32()).Distinct().Count()==2,"glyph fallback");
                    Require(rich.GetProperty("images").GetArrayLength()==1,"inline image");
                    Require(narrow ? rich.GetProperty("lines").GetInt32()>1 : links[0].GetProperty("y").GetSingle()==links[^1].GetProperty("y").GetSingle(),"reflow");
                    var box=para.Geometry.WorldRect;
                    foreach(string id in new[]{"shop","bag"})
                    {
                        var target=links.First(l=>l.GetProperty("id").GetString()==id);
                        float x=target.GetProperty("x").GetSingle()+target.GetProperty("w").GetSingle()/2;
                        float y=target.GetProperty("y").GetSingle()+target.GetProperty("h").GetSingle()/2;
                        int old=events.Count;
                        await Click(stage.ToViewport(new Vector2(box.X+x,box.Y+y)));
                        Require(events.Count==old+1 && events[^1]=="open-"+id,"inline link "+id);
                    }
                    records.Add(new{scale,narrow,plain,rich,x=box.X,y=box.Y,w=box.Width,h=box.Height});
                    if(args.Length>0 && scale==1)
                    {
                        await ToSignal(RenderingServer.Singleton,RenderingServer.SignalName.FramePostDraw);
                        using var pixels=GetViewport().GetTexture().GetImage();
                        pixels.SavePng(Path.Combine(args[0],narrow?"type-godot-narrow.png":"type-godot-wide.png"));
                    }
                }
            }
            var review = await ReviewLayout(page, args.Length > 0 ? args[0] : null);
            if(args.Length>0)File.WriteAllText(Path.Combine(args[0],"type.json"),JsonSerializer.Serialize(new {records,events,review}));
            GD.Print("YIO_TYPE_OK links="+string.Join(",",events));
            GetTree().Quit();
        }
        catch(Exception error){GD.PushError(error.ToString());GetTree().Quit(1);}
    }
}
