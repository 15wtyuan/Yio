using Yio;

public partial class Museum
{
    Godot.Vector2 cursorViewport;

    public override void _Input(Godot.InputEvent ev)
    {
        if (current == "I01_cursor" && ev is Godot.InputEventMouseMotion move)
            cursorViewport = move.Position;
    }

    void BindCursor()
    {
        var reading = page.Get<TextElement>("cursor-reading");
        var zone = page.Get<Container>("custom-zone");
        var mark = page.Get<Container>("cursor-mark");
        cursorViewport = GetViewport().GetMousePosition();
        uint previous = uint.MaxValue;
        updateSpecimen = _ => {
            uint intent = stage.Host.CursorIntent;
            if (intent != previous) {
                previous = intent;
                reading.TextContent = intent == 2 ? "自绘" : intent == 1 ? "手形" : "箭头";
                if (intent == 2) mark.Classes.Add("shown"); else mark.Classes.Remove("shown");
            }
            if (intent == 2) {
                var stagePoint = stage.ToDesign(cursorViewport);
                var local = zone.Geometry.GlobalToLocal(new YioVector2(stagePoint.X, stagePoint.Y));
                mark.Transform.Position = new YioVector2(local.X - 4, local.Y - 4);
            }
        };
    }
}
