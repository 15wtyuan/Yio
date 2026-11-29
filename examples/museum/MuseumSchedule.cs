using System;
using Yio;

public partial class Museum
{
    void BindSchedule()
    {
        var root = page;
        var ctx = root.Context;
        var clock = root.Get<TextElement>("clock-state");
        var elapsed = root.Get<TextElement>("elapsed");
        var delta = root.Get<TextElement>("elapsed-change");
        var countdown = root.Get<TextElement>("countdown");
        var next = root.Get<TextElement>("next-frame");
        var measured = root.Get<TextElement>("measured");
        var bar = root.Get<Container>("bar");
        int ticks = 0, lastRead = 0, timerGeneration = 0, completions = 0, nextFrames = 0;
        IDisposable subscription = null;

        void Start()
        {
            subscription = root.OnUpdate(_ => ticks++);
            clock.TextContent = "逐帧订阅中";
        }
        Start();
        root.Get<Button>("pause-clock").Clicked += () => {
            if (subscription == null) Start();
            else {
                subscription.Dispose();
                subscription = null;
                clock.TextContent = "逐帧订阅已停";
            }
        };
        root.Get<Button>("read-clock").Clicked += () => {
            elapsed.TextContent = $"累计 {ticks} 帧";
            delta.TextContent = ticks > lastRead ? "比上次增加" : "与上次相同";
            lastRead = ticks;
        };
        root.Get<Button>("start-timer").Clicked += () => {
            int generation = ++timerGeneration, remaining = 3;
            void Tick()
            {
                if (root.IsDisposed || generation != timerGeneration) return;
                countdown.TextContent = remaining == 0 ? $"倒数结束 {++completions} 次" : $"倒数 {remaining}";
                if (remaining-- > 0) ctx.CallLater(.15f, Tick);
            }
            Tick();
        };
        root.Get<Button>("queue-frame").Clicked += () => {
            next.TextContent = "已排入下一帧";
            ctx.CallNextFrame(() => {
                if (!root.IsDisposed) next.TextContent = $"下一帧已执行 {++nextFrames} 次";
            });
        };
        root.Get<Button>("measure-bar").Clicked += () => {
            bar.Classes.Toggle("wide");
            ctx.CallAfterLayout(() => {
                if (!root.IsDisposed) measured.TextContent = $"布局完成 {Math.Round(bar.Geometry.WorldRect.Width)} px";
            });
        };
    }
}
