using Yio;

public partial class Museum
{
    string museumAdaptMode = "fit-width";

    void BindAdaptation()
    {
        var reading = page.Get<TextElement>("mode-reading");
        reading.TextContent = museumAdaptMode;
        foreach (string mode in new[] { "letterbox", "fit-width", "fit-height" })
            page.Get<Yio.Button>("mode-" + mode).Clicked += () => {
                if (stage.SetAdaptMode(mode)) reading.TextContent = museumAdaptMode = mode;
            };
    }
}
