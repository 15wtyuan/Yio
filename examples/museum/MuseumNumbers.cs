using Yio;

public partial class Museum
{
    void BindMeterMotion()
    {
        var meter = page.Get<ProgressBar>("meter");
        var fill = page.Get<Container>("fill");
        var state = page.Get<TextElement>("motion-state");
        var target = page.Get<TextElement>("motion-target");
        bool outbound = false, returning = false;
        void Animate(float value, float duration) {
            meter.AnimateValue(value, duration);
            target.TextContent = $"目标 {meter.Value:0}";
        }
        page.Get<Button>("run").Clicked += () => {
            meter.Value = meter.Min;
            outbound = true; returning = false;
            state.TextContent = "向上限移动";
            Animate(100, 1.2f);
        };
        page.Get<Button>("upper").Clicked += () => {
            outbound = returning = false;
            state.TextContent = "改往上限";
            Animate(100, 0.45f);
        };
        updateSpecimen = _ => {
            float width = fill.Geometry.WorldRect.Width;
            if (outbound && width >= 96 && width < 240) {
                outbound = false; returning = true;
                state.TextContent = "越过四成，正在折返";
                Animate(-100, 0.45f);
            } else if (returning && width == 0) {
                returning = false;
                state.TextContent = "从中段折返，已到下限";
            }
        };
    }

    void BindNumericSpecimen()
    {
        var slider = page.Get<Slider>("slider");
        var meter = page.Get<ProgressBar>("progress");
        var offset = page.Get<ProgressBar>("offset-meter");
        var sample = page.Get<Yio.Container>("sample");
        int changes = 0, commits = 0;
        void ShowSlider() => page.Get<TextElement>("slide-reading").TextContent = $"{slider.Value:0} / 变化 {changes} / 提交 {commits}";
        void ShowMeter() => page.Get<TextElement>("meter-reading").TextContent = meter.IsIndeterminate ? "不定态" : $"{meter.Value:0} / 100";
        slider.ValueChanged += _ => { changes++; ShowSlider(); };
        slider.ChangeCommitted += _ => { commits++; ShowSlider(); };
        void WatchNumber(string id, string output)
        {
            var reading = page.Get<TextElement>(output);
            int edits = 0;
            page.Get<NumberField>(id).ValueChanged += e => {
                string value = float.IsNaN(e.NewValue) ? "空或未完成" : e.NewValue.ToString("G");
                reading.TextContent = $"{value} / 变化 {++edits}";
            };
        }
        WatchNumber("number", "number-reading");
        WatchNumber("locked-number", "locked-reading");
        WatchNumber("short-number", "short-reading");
        page.Get<Button>("above-max").Clicked += () => { meter.Value = 130; ShowMeter(); };
        page.Get<Button>("below-min").Clicked += () => { meter.Value = -30; ShowMeter(); };
        page.Get<Button>("change-min").Clicked += () => {
            offset.Min = offset.Min == 500 ? 0 : 500;
            page.Get<TextElement>("offset-reading").TextContent = $"600 / 1000 · 起点 {offset.Min:0}";
        };
        page.Get<Button>("pending").Clicked += () => {
            meter.IsIndeterminate = !meter.IsIndeterminate;
            sample.Classes.Toggle("pending");
            ShowMeter();
        };
    }
}
