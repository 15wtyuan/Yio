using Godot;
using System;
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
            GD.Print("YIO_COMPONENTS_OK instances=3 connected=3 disconnected=3 fill=75");
            GetTree().Quit();
        } catch(Exception e) {GD.PushError(e.ToString());GetTree().Quit(1);}
    }
    async Task Frames(int count){for(int i=0;i<count;i++)await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);}
    static void Require(bool valid,string name){if(!valid)throw new InvalidOperationException(name);}
}
