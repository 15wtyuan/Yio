using Godot;
using System;
using System.Buffers.Binary;
using System.Threading.Tasks;
using Yio;

public partial class GameProbe : Godot.Node
{
    GodotStageDriver driver;
    int inventory;
    int retiredClicks;
    int updateCount;

    public override async void _Ready()
    {
        try
        {
            VerifyManifests();
            driver = new GodotStageDriver();
            AddChild(driver);
            Require(driver.Host != null, "stage boot");
            var context = driver.Host.Context;
            VerifyPackageVersionMessage();
            using var skin = context.StyleSheet.Add(".selected { background-color:var(--accent,#315b50) }");
            var page = driver.Instantiate("main","main");
            var button = page.Get<Yio.Button>("collect");
            var label = page.Get<TextElement>("count");
            var icon = page.Get<Yio.Image>("item");
            await VerifyImageSizes(page);
            var extra = context.Create<Yio.Container>();
            page.AddChild(extra);
            var child = extra.AddChild(context.Create<TextNode>());
            var second = extra.InsertChild(context.Create<TextNode>(),0);
            extra.SetChildIndex(child,0);
            Require(ReferenceEquals(child,extra.GetChildAt(0)), "child reorder");
            extra.RemoveChild(second);
            second.Dispose();
            VerifyInlineErrors(extra.Style);
            await Frames(3);
            Require(Math.Abs(extra.Computed.Opacity - 0.5f) < 0.001f, "apply valid styles after a rejected write");
            Require(Math.Abs(child.Geometry.WorldRect.X - extra.Geometry.WorldRect.X - 3) < 0.01f,
                "SDK thickness uses CSS pixel units");
            extra.Dispose();

            await Frames(3);
            var style = button.Style;
            float authoredWidth = button.Geometry.WorldRect.Width;
            Require(style.Width.Unit == LengthUnit.Unset, "initial inline width");
            style.Width = Length.Px(68);
            style.Width = Length.Px(72);
            Require(style.Width.Value == 72, "read the pending style");
            await Frames(3);
            Require(Math.Abs(button.Geometry.WorldRect.Width - 72) < 0.01, "apply the last width");
            style.Width = Length.Unset();
            await Frames(3);
            Require(style.Width.Unit == LengthUnit.Unset &&
                    Math.Abs(button.Geometry.WorldRect.Width - authoredWidth) < 0.01, "restore the authored width");

            void Collect() { inventory++; label.TextContent = "Items " + inventory; }
            void Retired() { retiredClicks++; }
            int oneShot = 0;
            button.On<ClickEvent>(e =>
            {
                oneShot++;
                if (oneShot == 1)
                    context._eventBus.Dispatch(button._id, new ClickEvent { _core = new RouteEventCore { Target = button } });
            }, once: true);
            using (page.On<ClickEvent>(e => e.StopPropagation(), useCapture: true))
            {
                await Frames(3);
                await Tap(button);
                Require(oneShot == 0, "page capture stops delivery to the button");
            }
            await Tap(button);
            Require(oneShot == 1, "once is removed before a handler synchronously dispatches again");

            button.Clicked += Retired;
            button.Clicked -= Retired;
            button.Clicked += Collect;
            button.Classes.Add("selected");
            page.Style.SetVar("--accent","#39734d");
            Require(ReferenceEquals(button,page.Get<Yio.Button>("collect")), "semantic type after skin");
            icon.Src = "icons/b.png";
            Require(icon.Src == "icons/b.png", "sprite key");
            page.OnUpdate(_ => updateCount++);
            await Frames(14);
            int firstUpdates = updateCount;
            Require(firstUpdates > 0, "frame callbacks");
            await Tap(button);
            Require(inventory == 1 && label.TextContent == "Items 1" && retiredClicks == 0, "game data feedback");
            button.Disabled = true;
            await Tap(button);
            Require(button.Disabled && inventory == 1, $"disabled input: disabled={button.Disabled} inventory={inventory}");
            page.Dispose();
            int closedUpdates = updateCount;
            page = driver.Instantiate("main","main");
            button = page.Get<Yio.Button>("collect");
            label = page.Get<TextElement>("count");
            button.Clicked += Collect;
            await Frames(5);
            await Tap(button);
            Require(inventory == 2 && retiredClicks == 0 && updateCount == closedUpdates && label.TextContent == "Items 2", "reopen lifetime");
            GD.Print($"YIO_MANAGED_OK inventory={inventory} label={label.TextContent} oldClicks={retiredClicks} updateStopped={updateCount==closedUpdates}");
            GetTree().Quit();
        }
        catch (Exception error)
        {
            GD.PushError(error.ToString());
            GetTree().Quit(1);
        }
    }

    async Task VerifyImageSizes(Yio.Container page)
    {
        string[] paths = ["icons/coin.png", "图标/背包🎒.png"];
        driver.Host.SetImageSizes(paths, [11, 37], [13, 19]);
        var image = page.AddChild(driver.Host.Context.Create<Yio.Image>());
        image.Style.Position = PositionMode.Absolute;
        image.Src = paths[1];
        await Frames(2);
        var bounds = image.Geometry.LayoutRect;
        image.Dispose();
        Require(bounds.Width == 37 && bounds.Height == 19, "UTF-8 sprite key retains its intrinsic dimensions");
        try { driver.Host.SetImageSizes(paths, [], [8, 9]); }
        catch (ArgumentException error) when (error.ParamName == "ws") { return; }
        throw new InvalidOperationException("Accepted fewer widths than image paths");
    }

    void VerifyPackageVersionMessage()
    {
        byte[] bytes = driver.ReadBytesFile("ui/main.pkg.bin");
        uint current = BinaryPrimitives.ReadUInt32LittleEndian(bytes.AsSpan(4));
        BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(4), current + 1);
        try { driver.Host.Context.LoadPackage("future", bytes); }
        catch (UIPackageException error)
        {
            Require(error.Message.Contains($"v{current + 1} is newer") &&
                    error.Message.Contains($"runtime's v{current}") &&
                    error.Message.Contains("yio upgrade") && error.Message.Contains("yio build"),
                    "package mismatch explains how to rebuild the game");
            return;
        }
        throw new InvalidOperationException("Loaded a package with a future format");
    }

    static void VerifyInlineErrors(NodeStyle style)
    {
        style.Gap = Length.Px(4);
        style.FlexWrap = FlexWrap.Wrap;
        style.Opacity = 0.5f;
        style.Padding = new Thickness(3, 4, 5, 6);
        void Reject(Action write, string property)
        {
            try { write(); }
            catch (ArgumentException error) when (error.ParamName == property) { return; }
            throw new InvalidOperationException("Expected invalid inline property " + property);
        }
        Reject(() => style.Gap = Length.Pct(25), "gap");
        Reject(() => style.FlexWrap = FlexWrap.WrapReverse, "flex-wrap");
        Reject(() => style.Opacity = float.NaN, "opacity");
        Require(style.Gap.Value == 4 && style.FlexWrap == FlexWrap.Wrap && style.Opacity == 0.5f,
            "rejected writes preserve the last valid inline values");
    }

    static void VerifyManifests()
    {
        var runtime = RuntimeManifest.ParseRuntime("""{"future":{"more":[1,2]},"packages":["a\bb\f"],}""");
        Require(runtime.packages.Count == 1 && runtime.packages[0] == "a\bb\f" && runtime.fonts.Count == 0,
                "manifest escapes and missing optional lists");
        try { AtlasManifest.ParseAtlas("""{"sprites":{"item":{"uv":[0,1]}}}"""); }
        catch (FormatException) { return; }
        throw new InvalidOperationException("Invalid sprite rectangle was accepted");
    }

    async Task Frames(int count)
    {
        for (int i=0;i<count;i++) await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);
    }

    async Task Tap(Yio.Button button)
    {
        var r = button.Geometry.WorldRect;
        Require(r.Width>0 && r.Height>0, "button layout");
        var pos = new Vector2(r.X+r.Width/2,r.Y+r.Height/2);
        Input.ParseInputEvent(new InputEventMouseMotion {Position=pos});
        await Frames(3);
        Input.ParseInputEvent(new InputEventMouseButton {Position=pos,ButtonIndex=MouseButton.Left,Pressed=true});
        await Frames(3);
        Input.ParseInputEvent(new InputEventMouseButton {Position=pos,ButtonIndex=MouseButton.Left,Pressed=false});
        await Frames(4);
    }

    static void Require(bool value,string name)
    {
        if (!value) throw new InvalidOperationException(name);
    }
}
