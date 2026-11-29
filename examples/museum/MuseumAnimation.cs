using System.Collections.Generic;
using Yio;

public partial class Museum
{
    void BindTweenChannels()
    {
        var bar = page.Get<Yio.Node>("manual");
        var reading = page.Get<TextElement>("tween-reading");
        int completions = 0;
        void Go(float width) => bar.Tween(TweenChannel.Width)
            .FromPx(bar.Geometry.WorldRect.Width).ToPx(width).Duration(1f).Ease(EaseKind.Linear)
            .OnComplete(_ => {
                bar.Style.Width = Length.Px(width);
                reading.TextContent = $"完成 {++completions}";
            }).Start();
        page.Get<Yio.Button>("tween-long").Clicked += () => Go(192);
        page.Get<Yio.Button>("tween-short").Clicked += () => Go(96);
    }

    void BindAnimationSpecimen()
    {
        var target = page.Get<Yio.Node>("event-target");
        var repeat = page.Get<Container>("iteration-target");
        var reading = page.Get<TextElement>("events-reading");
        var count = page.Get<TextElement>("iteration-reading");
        int iterations = 0;
        repeat.On<AnimationIterationEvent>(_ => count.TextContent = $"重复 {++iterations}");
        page.Get<Yio.Button>("play-events").Clicked += () => {
            iterations = 0;
            count.TextContent = "重复 0";
            var events = new List<string>();
            void Note(string name)
            {
                events.Add(name);
                reading.TextContent = string.Join(" / ",events);
            }
            target.Play("markers", .8f).OnStart(() => Note("开始")).OnKey(.25f, () => Note("25%"))
                .OnHook("half", () => Note("half")).OnEnd(() => Note("结束"));
            repeat.Classes.Add("iterating");
            repeat.RestartAnimations();
        };
    }
}
