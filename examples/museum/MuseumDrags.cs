using System;
using Yio;

public partial class Museum
{
    void BindDrags()
    {
        var token = page.Get<Container>("token");
        var surface = page.Get<Container>("surface");
        int starts = 0, ends = 0, releases = 0;
        YioVector2 grab = default, origin = default;
        void Show() => page.Get<TextElement>("drag-reading").TextContent =
            $"拖动{(token.Draggable ? "开" : "关")}　开始 {starts}　结束 {ends}　释放 {releases}";
        token.On<PointerDownEvent>(e => {
            grab = surface.Geometry.GlobalToLocal(e.Position);
            origin = token.Transform.Position;
            token.SetPointerCapture(e.TouchId);
        });
        token.On<PointerUpEvent>(_ => { releases++; Show(); });
        token.On<DragStartEvent>(_ => { starts++; Show(); });
        token.On<DragEndEvent>(_ => { ends++; Show(); });
        token.On<DragMoveEvent>(e => {
            var local = surface.Geometry.GlobalToLocal(e.Position);
            token.Transform.Position = new YioVector2(origin.X + local.X - grab.X, origin.Y + local.Y - grab.Y);
            var back = surface.Geometry.LocalToGlobal(local);
            int error = (int)Math.Ceiling(Math.Max(Math.Abs(back.X-e.Position.X), Math.Abs(back.Y-e.Position.Y)) - 0.0001);
            page.Get<TextElement>("coordinates").TextContent =
                $"舞台 {e.Position.X:0},{e.Position.Y:0}　板内 {local.X:0},{local.Y:0}　往返误差 {error}px";
        });
        page.Get<Button>("switch-drag").Clicked += () => { token.Draggable = !token.Draggable; Show(); };

        var route = page.Get<Container>("route");
        var child = page.Get<Button>("child");
        var reading = page.Get<TextElement>("route-reading");
        bool stop = false;
        route.On<ClickEvent>(_ => reading.TextContent = "父捕获", useCapture:true);
        child.On<ClickEvent>(e => {
            reading.TextContent += " / 目标 " + e.CurrentTarget.Id;
            if (stop) e.StopPropagation();
        });
        route.On<ClickEvent>(_ => reading.TextContent += " / 父冒泡");
        child.On<FocusEvent>(_ => page.Get<TextElement>("focus-reading").TextContent = "焦点进入子按钮");
        child.On<BlurEvent>(_ => page.Get<TextElement>("focus-reading").TextContent = "焦点离开子按钮");
        page.Get<Button>("switch-route").Clicked += () => {
            stop = !stop;
            reading.TextContent = stop ? "子项阻断开" : "子项阻断关";
        };
    }
}
