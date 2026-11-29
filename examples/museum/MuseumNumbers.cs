using Yio;

public partial class Museum
{
    void BindNumericSpecimen()
    {
        var slider = page.Get<Slider>("slider");
        var number = page.Get<NumberField>("number");
        var meter = page.Get<ProgressBar>("progress");
        var offset = page.Get<ProgressBar>("offset-meter");
        var sample = page.Get<Yio.Container>("sample");
        int changes = 0, commits = 0, edits = 0;
        void ShowSlider() => page.Get<TextElement>("slide-reading").TextContent = $"{slider.Value:0} / 变化 {changes} / 提交 {commits}";
        void ShowMeter() => page.Get<TextElement>("meter-reading").TextContent = meter.IsIndeterminate ? "不定态" : $"{meter.Value:0} / 100";
        slider.ValueChanged += _ => { changes++; ShowSlider(); };
        slider.ChangeCommitted += _ => { commits++; ShowSlider(); };
        number.ValueChanged += _ => page.Get<TextElement>("number-reading").TextContent = $"{number.Value:0} / 变化 {++edits}";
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
