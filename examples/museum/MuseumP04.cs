using System;
using Yio;

public partial class Museum
{
    void BindP04()
    {
        var panel = page.Get<Node>("sample");
        foreach (string cssClass in new[] { "wide", "tall", "filled" })
            page.Get<Button>("toggle-" + cssClass).Clicked += () => panel.Classes.Toggle(cssClass);
        int taps = 0;
        page.Get<Button>("count").Clicked += () => page.Get<TextElement>("readout").TextContent = (++taps).ToString();
        page.Get<Button>("reset").Clicked += () => Open("P04");
        page.Get<Button>("open-home").Clicked += () => Open("home");
    }
}
