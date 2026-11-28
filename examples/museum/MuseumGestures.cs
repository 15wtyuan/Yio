using Yio;

public partial class Museum
{
    void BindGestures()
    {
        var pad = page.Get<Yio.Node>("pad");
        var events = page.Get<TextElement>("events");
        var motion = page.Get<TextElement>("motion");
        var keys = page.Get<TextElement>("keys");
        int down = 0, up = 0, clicks = 0, held = 0, starts = 0, ends = 0, presses = 0, releases = 0;
        bool longPress = false;
        void Events() => events.TextContent = $"按下 {down}　释放 {up}　点击 {clicks}";
        void Motion() => motion.TextContent = $"长按 {held}　开始 {starts}　结束 {ends}";
        void Keys() => keys.TextContent = $"按键 {presses}　松键 {releases}";
        void Paint(string state)
        {
            foreach (var value in new[] { "tapped", "dragged", "held" }) pad.Classes.Remove(value);
            pad.Classes.Add(state);
        }
        pad.On<PointerDownEvent>(e => { down++; longPress = false; pad.SetPointerCapture(e.TouchId); Events(); });
        pad.On<PointerUpEvent>(_ => { up++; Events(); });
        pad.On<ClickEvent>(_ => { clicks++; if (!longPress) Paint("tapped"); Events(); });
        pad.On<LongPressEvent>(_ => { held++; longPress = true; Paint("held"); Motion(); });
        pad.On<DragStartEvent>(_ => { starts++; Motion(); });
        pad.On<DragEndEvent>(_ => { ends++; Paint("dragged"); Motion(); });
        pad.On<KeyDownEvent>(_ => { presses++; Keys(); });
        pad.On<KeyUpEvent>(_ => { releases++; Keys(); });
    }
}
