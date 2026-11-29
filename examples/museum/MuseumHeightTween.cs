using Yio;

public partial class Museum
{
    void BindHeightTween()
    {
        var bar = page.Get<Yio.Node>("manual");
        var reading = page.Get<TextElement>("reading");
        bool tall = false;
        int completions = 0;
        page.Get<Yio.Button>("height-tween").Clicked += () => {
            tall = !tall;
            float height = tall ? 48 : 8;
            bar.Tween(TweenChannel.Height).FromPx(bar.Geometry.WorldRect.Height).ToPx(height)
                .Duration(.7f).Ease(EaseKind.Linear).OnComplete(_ => {
                    bar.Style.Height = Length.Px(height);
                    reading.TextContent = $"完成 {++completions}";
                }).Start();
        };
    }
}
