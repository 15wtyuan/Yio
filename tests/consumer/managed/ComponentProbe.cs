using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class ComponentProbe : Godot.Node
{
    sealed class Card : CustomElement
    {
        public static int Connected,Disconnected;
        public Card(UIContext ctx,ulong id):base(ctx,id){}
        protected override void OnConnected()
        {
            Connected++;
            if (!ReferenceEquals(Parent.Get<Card>(Id), this))
                throw new InvalidOperationException("Component identity changed during connection");
            OnUpdate(_ => Updates++);
        }
        public static int Updates;
        protected override void OnDisconnected(){Disconnected++;}
    }
    public override async void _Ready()
    {
        try
        {
            var host=new GodotStageDriver();
            AddChild(host);
            host.Host.Context.RegisterComponent("item-card",(ctx,id)=>new Card(ctx,id));
            var page=host.Instantiate("main","cards");
            var one=page.Get<Card>("first");
            var two=page.Get<Card>("second");
            var fallback=page.Get<Card>("fallback");
            await Frames(5);
            Require(Card.Connected==3,"connected");
            Require(one.Get<TextElement>("name-a").TextContent=="Map" && two.Get<TextElement>("name-b").TextContent=="Lamp","projected text");
            Require(one.Get<Yio.Image>("icon-a").Src=="icons/a.png" && two.Get<Yio.Image>("icon-b").Src=="icons/b.png","projected images");
            Require(fallback.TextContent.Contains("Default"), "fallback text");
            var gold=one.Get<TextElement>("part-title").Computed.Color;
            var plain=two.Get<TextElement>("part-title").Computed.Color;
            Require(Math.Abs(gold.R-224f/255)<0.01 && Math.Abs(plain.R-217f/255)<0.01,"part skin isolation");
            var progress=page.Get<Yio.ProgressBar>("progress");
            progress.Value=75;
            await Frames(3);
            Require(Math.Abs(page.Get<Yio.Container>("fill").Geometry.WorldRect.Width-75)<1,"progress fill width");
            await CheckProjectedLinks(host, page.Get<Yio.Node>("note"));
            using (var other = new YioHost(32, 32, host.Host.Backend))
            {
                other.EnsureSceneRoot();
                var foreign = other.Context.Create<Yio.Container>();
                try { page.AddChild(foreign); throw new InvalidOperationException("foreign node attached"); }
                catch (ArgumentException) { }
                Require(foreign.Parent == null, "foreign node stayed detached");
            }
            int updates = Card.Updates;
            Require(updates > 0, "component updates");
            page.Dispose();
            await Frames(3);
            Require(Card.Updates == updates, "descendant callbacks stop with the page");
            Require(Card.Disconnected==3,"disconnected");
            var detached = host.Host.Context.Create<Yio.Container>();
            host.Host.Dispose();
            try { _ = detached.ChildCount; throw new InvalidOperationException("node survived stage teardown"); }
            catch (ObjectDisposedException) { }
            GD.Print("YIO_COMPONENTS_OK instances=3 connected=3 disconnected=3 fill=75 projected=open-map,open-bag");
            GetTree().Quit();
        } catch(Exception e) {GD.PushError(e.ToString());GetTree().Quit(1);}
    }
    async Task CheckProjectedLinks(GodotStageDriver stage, Yio.Node panel)
    {
        var box = panel.Get<Yio.Container>("note-text").Geometry.WorldRect;
        using var dump = JsonDocument.Parse(stage.Host.DumpSceneJson());
        var text = dump.RootElement.EnumerateArray().Single(n => n.GetProperty("id").GetString() == "note-text").GetProperty("text");
        var runs = text.GetProperty("links").EnumerateArray().ToArray();
        Require(text.GetProperty("lines").GetInt32() == 2 && runs.Length == 2, "projected paragraph lines");
        var events = new List<string>();
        var rectangles = new List<object>();
        foreach (var run in runs)
        {
            var id = run.GetProperty("id").GetString();
            var link = panel.Get<Yio.Link>(id);
            link.Clicked += () => events.Add(link.Href);
            float x = box.X + run.GetProperty("x").GetSingle(), y = box.Y + run.GetProperty("y").GetSingle();
            float w = run.GetProperty("w").GetSingle(), h = run.GetProperty("h").GetSingle();
            rectangles.Add(new { id, x, y, w, h });
            var center = stage.ToViewport(new Vector2(x + w/2, y + h/2));
            Input.ParseInputEvent(new InputEventMouseMotion { Position = center });
            await Frames(2);
            foreach (bool down in new[] { true, false })
            {
                Input.ParseInputEvent(new InputEventMouseButton { Position = center, ButtonIndex = MouseButton.Left, Pressed = down });
                await Frames(2);
            }
        }
        Require(events.SequenceEqual(new[] { "open-map", "open-bag" }), "projected link click targets");
        var args = OS.GetCmdlineUserArgs();
        if (args.Length > 0)
        {
            await ToSignal(RenderingServer.Singleton, RenderingServer.SignalName.FramePostDraw);
            using var image = GetViewport().GetTexture().GetImage();
            image.SavePng(Path.Combine(args[0], "cards-godot-projection.png"));
            File.WriteAllText(Path.Combine(args[0], "cards-projection.json"), JsonSerializer.Serialize(rectangles));
        }
    }
    async Task Frames(int count){for(int i=0;i<count;i++)await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);}
    static void Require(bool valid,string name){if(!valid)throw new InvalidOperationException(name);}
}
