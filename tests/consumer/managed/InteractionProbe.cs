using Godot;
using System;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class InteractionProbe : Godot.Node
{
    async Task Frames(int count = 3)
    {
        for (int i = 0; i < count; i++) await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }

    async Task Mouse(Vector2 start, Vector2 end)
    {
        Input.ParseInputEvent(new InputEventMouseMotion { Position = start });
        Input.ParseInputEvent(new InputEventMouseButton { Position = start, ButtonIndex = MouseButton.Left, Pressed = true });
        await Frames();
        Input.ParseInputEvent(new InputEventMouseMotion { Position = end });
        await Frames();
        Input.ParseInputEvent(new InputEventMouseButton { Position = end, ButtonIndex = MouseButton.Left, Pressed = false });
        await Frames();
    }

    async Task Shortcut(Godot.Key key)
    {
        foreach (var pressed in new[] { true, false })
        {
            Input.ParseInputEvent(new InputEventKey { Keycode = key, CtrlPressed = true, Pressed = pressed });
            await Frames();
        }
    }

    async Task<string[]> ClipboardRoundTrip(Yio.TextArea field)
    {
        if (!DisplayServer.HasFeature(DisplayServer.Feature.Clipboard))
            throw new InvalidOperationException("A display with a system clipboard is required");
        field.Focus();
        field.Value = "A中\néB";
        field.Selection = new TextSelection(1, 7);
        await Frames();
        await Shortcut(Godot.Key.X);
        var cut = field.Value;
        var system = DisplayServer.ClipboardGet();
        await Shortcut(Godot.Key.V);
        if (cut != "AB" || system != "中\né" || field.Value != "A中\néB")
            throw new InvalidOperationException("System clipboard cut and paste failed");
        return new[] { cut, system, field.Value };
    }

    public override async void _Ready()
    {
        try
        {
            var stage = new GodotStageDriver();
            AddChild(stage);
            var page = stage.Instantiate("main", "interaction");
            var pane = page.Get<Yio.Container>("pane");
            var button = page.Get<Yio.Button>("surface");
            int clicks = 0;
            button.Clicked += () => clicks++;
            await Frames(6);
            var bounds = pane.Geometry.WorldRect;
            Vector2 At(float x, float y) => stage.ToViewport(new Vector2(bounds.X + x, bounds.Y + y));
            await Mouse(At(96, 25), At(96, 65));
            await Mouse(At(25, 96), At(65, 96));
            var before = clicks;
            await Mouse(At(96, 25), At(96, 25));
            var position = pane.ScrollPos;
            var edgeClicks = clicks - before;
            if (position.X != 0 || position.Y != 0 || edgeClicks != 1)
                throw new InvalidOperationException($"Hidden scrollbar intercepted input: {position.X}, {position.Y}, {edgeClicks}");
            string[] clipboard = null;
            if (System.Environment.GetEnvironmentVariable("YIO_TEST_SYSTEM_CLIPBOARD") == "1")
                clipboard = await ClipboardRoundTrip(page.Get<Yio.TextArea>("field"));
            var json = JsonSerializer.Serialize(new { scroll = new[] { position.X, position.Y }, edgeClicks, clipboard });
            var args = OS.GetCmdlineUserArgs();
            if (args.Length > 0) File.WriteAllText(Path.Combine(args[0], "godot.json"), json);
            GD.Print("YIO_INTERACTION_OK " + json);
            GetTree().Quit();
        }
        catch (Exception error)
        {
            GD.PushError(error.ToString());
            GetTree().Quit(1);
        }
    }
}
