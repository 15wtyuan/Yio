using Godot;
using System;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class ControlsProbe : Godot.Node
{
    GodotStageDriver stage;
    Yio.Container page;
    async Task Frames(int n){for(int i=0;i<n;i++)await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame);}
    Task Click(string id, float fraction = .5f) => Click(page.Get<Yio.Node>(id), fraction);
    async Task Click(Yio.Node node, float fraction = .5f)
    {
        var r=node.Geometry.WorldRect;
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

    string[] Panels() => new[] {"p1", "p2"}
        .Select(id => page.Get<Yio.Container>(id).Computed.Display.ToString().ToLowerInvariant()).ToArray();

    static int ProbeValue(Yio.Node node) => (int)Math.Round(node.Computed.LetterSpacing * 100);

    int[] TabStops() => new[] {"t1", "t2"}.Select(id => ProbeValue(page.Get<Yio.Node>(id))).ToArray();

    int[][] CheckTabStopApi(TabList tabs)
    {
        page.Get<Yio.Node>("t2").Focusable = false;
        stage.Host.Step(0);
        var overridden = TabStops();
        tabs.SelectedIndex = 0;
        stage.Host.Step(0);
        var first = TabStops();
        tabs.SelectedIndex = 1;
        stage.Host.Step(0);
        return new[] {overridden, first, TabStops()};
    }

    async Task<int[]> CheckDialogTabStop()
    {
        var dialog = page.Get<Yio.Container>("attribute-dialog");
        int hidden = ProbeValue(dialog);
        await Click("attribute-opener");
        int opened = ProbeValue(dialog);
        await Key(Godot.Key.Escape);
        return new[] {hidden, opened, ProbeValue(dialog)};
    }

    object CheckAttributeSelectors()
    {
        var children = page.Get<Yio.Container>("attribute-probes").Children.Where(n => n is not TextNode).ToArray();
        int[] Read() { stage.Host.Step(0); return children.Select(ProbeValue).ToArray(); }
        var fresh = page.Get<Yio.Node>("class-missing");
        var spaced = page.Get<Yio.Node>("class-spaced");
        var disabled = page.Get<Yio.Button>("disabled-source");
        var enabled = page.Get<Yio.Button>("disabled-missing");
        var focus = page.Get<Yio.Button>("tab-missing");
        var drag = page.Get<Yio.Node>("drag-missing");
        var initial = children.Select(ProbeValue).ToArray();
        spaced.Classes.Set("hot", true);
        stage.Host.Step(0);
        int forced = ProbeValue(spaced);
        fresh.Classes.Remove("hot");
        spaced.Classes.Add("hot");
        disabled.Disabled = true;
        enabled.Disabled = true;
        focus.Focusable = false;
        drag.Draggable = false;
        var reflected = Read();
        fresh.Classes.Add("hot");
        disabled.Disabled = false;
        enabled.Disabled = false;
        focus.Focusable = true;
        drag.Draggable = true;
        var changed = Read();
        fresh.Classes.Remove("hot");
        var removed = Read();
        fresh.Classes.Replace("missing", "hot");
        stage.Host.Step(0);
        int missing = ProbeValue(fresh);
        fresh.Classes.Toggle("hot");
        fresh.Classes.Replace("hot", "cold");
        fresh.Classes.Replace("cold", "hot");
        stage.Host.Step(0);
        return new {initial, forced, reflected, changed, removed, missing, replaced=ProbeValue(fresh)};
    }

    unsafe string EditorText(NumberField field) =>
        TextControlFFI.GetControlText((Yio.Bindings.StageHandle*)stage.Host.StagePtr, field._id);

    async Task<float[]> DragSlider(Yio.Slider slider)
    {
        var track = slider.Geometry.WorldRect;
        Vector2 At(float x) => stage.ToViewport(new Vector2(track.X + x, track.Y + track.Height / 2));
        var start = At(67);
        var end = At(101);
        Input.ParseInputEvent(new InputEventMouseMotion {Position=start});
        await Frames(2);
        Input.ParseInputEvent(new InputEventMouseButton {Position=start, ButtonIndex=MouseButton.Left, Pressed=true});
        await Frames(2);
        var pressed = slider.Value;
        Input.ParseInputEvent(new InputEventMouseMotion {Position=end, Relative=end-start, ButtonMask=MouseButtonMask.Left});
        await Frames(2);
        var moved = slider.Value;
        Input.ParseInputEvent(new InputEventMouseButton {Position=end, ButtonIndex=MouseButton.Left, Pressed=false});
        await Frames(2);
        return new[] {pressed, moved};
    }

    async Task<object> CheckDecimalField(NumberField field)
    {
        field.Value = 5;
        field.Step = .1f;
        field.Max = 100;
        var bounded = EditorText(field);
        field.Focus();
        await Frames(2);
        var steps = new string[4];
        for (int i = 0; i < steps.Length; i++)
        {
            if (i == 2) field.Value = .1f;
            await Key(Godot.Key.Up);
            steps[i] = EditorText(field);
        }
        field.Value = 5;
        await Key(Godot.Key.E, 'e');
        field.Max = 10;
        var partial = EditorText(field);
        if (bounded != "5" || !steps.SequenceEqual(new[] {"5.1", "5.2", "0.2", "0.3"}) || partial != "5e")
            throw new InvalidOperationException($"Number field {bounded}, {string.Join(",", steps)}, {partial}");
        return new {bounded, steps, partial};
    }

    async Task<object> CheckDynamicControls()
    {
        var mount = page.Get<Yio.Container>("mount");
        mount.Classes.Add("testing");
        var row = mount.AddChild(page.GetTemplate("late-controls").Instantiate());
        var slider = row.Get<Yio.Slider>("late-slider");
        var toggle = row.Get<Yio.Toggle>("late-switch");
        var bar = row.Get<Yio.ProgressBar>("late-progress");
        var initial = slider.Value;
        var indeterminate = bar.IsIndeterminate;
        int inputs = 0, changes = 0, toggles = 0;
        Action<ValueChangedEvent<float>> input = e => inputs++;
        Action<float> change = e => changes++;
        Action<ValueChangedEvent<bool>> toggled = e => toggles++;
        var values = new float[3];
        var checkedStates = new bool[3];
        for (int i = 0; i < values.Length; i++)
        {
            if (i < 2) {
                slider.ValueChanged += input;
                slider.ChangeCommitted += change;
                toggle.CheckedChanged += toggled;
            } else {
                mount.RemoveChild(row);
                mount.AddChild(row);
            }
            await Frames(3);
            await Click(slider, new[] {67f, 101f, 81f}[i] / 200);
            await Click(toggle);
            values[i] = slider.Value;
            checkedStates[i] = toggle.IsChecked;
            if (inputs != i+1 || changes != i+1 || toggles != i+1)
                throw new InvalidOperationException($"Mount {i}: {inputs} value changes, {changes} commits, {toggles} toggles");
        }
        var steppedDrag = await DragSlider(slider);
        slider.Step = 0;
        var continuousDrag = await DragSlider(slider);
        bar.IsIndeterminate = false;
        bar.Value = 63;
        await Frames(3);
        float fill = row.Get<Yio.Container>("late-fill").Geometry.WorldRect.Width;
        mount.RemoveChild(row);
        mount.Classes.Remove("testing");
        row.Dispose();
        if (initial != 0 || !indeterminate || !values.SequenceEqual(new[] {34f,51f,41f})
            || !checkedStates.SequenceEqual(new[] {true,false,true}) || fill != 63
            || !steppedDrag.SequenceEqual(new[] {34f,51f}) || !continuousDrag.SequenceEqual(new[] {33.5f,50.5f})
            || inputs != 7 || changes != 5)
            throw new InvalidOperationException($"Dynamic controls {initial}, {string.Join(",", values)}, fill {fill}");
        return new {initial, indeterminate, values, checkedStates, steppedDrag, continuousDrag, inputs, changes, toggles, fill};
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
            stage.Host.Step(0);
            var firstPanels = Panels();
            var firstStops = TabStops();
            var attributes = CheckAttributeSelectors();
            var firstLabel = page.Get<Yio.Container>("choice-label").TextContent;
            var firstValue = combo.SelectedValue;
            await Frames(5);
            await Click("action");action.Disabled=true;await Click("action");
            await Click("field");await Key(Godot.Key.A,'A');
            await Click("memo");await Key(Godot.Key.B,'B');await Key(Godot.Key.Enter);await Key(Godot.Key.C,'C');
            await Click("count");await Key(Godot.Key.Up);
            var integerValue = number.Value;
            slider.Classes.Add("skin");progress.Classes.Add("skin");progress.Value=65;await Frames(3);
            await Click("volume",.75f);await Click("sound");await Click("r2");
            await Click("t2");var secondPanels = Panels();var secondStops = TabStops();
            var tabApi = CheckTabStopApi(tabs);
            await Click("t1");var restoredPanels = Panels();await Click("t2");
            await Click("branch-row");await Click("combo");await Click("option2");
            var panels = new[] {firstPanels, secondPanels, restoredPanels};
            var dropdown = new {firstLabel, firstValue, secondLabel=page.Get<Yio.Container>("choice-label").TextContent,
                secondValue=combo.SelectedValue, optionValue=page.Get<OptionItem>("option2").Value};
            if (!firstPanels.SequenceEqual(new[]{"block","none"}) || !secondPanels.SequenceEqual(new[]{"none","flex"})
                || !restoredPanels.SequenceEqual(firstPanels) || firstLabel != "Moss" || firstValue != "  moss  "
                || dropdown.secondValue != "Amber Ore" || dropdown.optionValue != dropdown.secondValue)
                throw new InvalidOperationException(JsonSerializer.Serialize(new {panels, dropdown}));
            var decimalField = await CheckDecimalField(number);
            var mounted = await CheckDynamicControls();
            var dialogStop = await CheckDialogTabStop();
            var color=page.Get<Yio.Container>("thumb").Computed.Background.Value;
            var tabStops = new[] {firstStops,secondStops};
            var data=new{attributes,tabStops,tabApi,dialogStop,panels,dropdown,decimalField,mounted,clicks,disabled=action.Disabled,field=field.Value,memo=memo.Value,number=integerValue,slider=slider.Value,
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
