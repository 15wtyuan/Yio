using Yio;

public partial class Museum
{
    void BindChoiceSpecimen()
    {
        int toggles = 0, radios = 0, choices = 0;
        var toggle = page.Get<Toggle>("sound");
        toggle.CheckedChanged += _ => page.Get<TextElement>("switch-reading").TextContent =
            $"{(toggle.IsChecked ? "开" : "关")} / {++toggles}";
        foreach (var radio in page.Query<RadioButton>())
            radio.CheckedChanged += _ => page.Get<TextElement>("radio-reading").TextContent =
                $"{radio.Name} / {radio.Id} / {++radios}";
        page.Get<Button>("select-east").Clicked += () => {
            var east = page.Get<RadioButton>("east");
            east.IsChecked = true;
            page.Get<TextElement>("radio-reading").TextContent = $"{east.Name} / {east.Id} / {radios}";
        };
        var combo = page.Get<Dropdown>("color");
        combo.SelectionChanged += _ => {
            var option = page.Get<OptionItem>(new[] { "mint", "sealed", "coral" }[combo.SelectedIndex]);
            if (option.Selected && combo.SelectedValue == option.Value)
                page.Get<TextElement>("choice-reading").TextContent = $"{option.Index} / {option.Value} / {++choices}";
        };
    }
}
