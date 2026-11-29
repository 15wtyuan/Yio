using System;
using Yio;

public partial class Museum
{
    void BindScrollSpecimen(bool vertical = false)
    {
        var rail = page.Get<Yio.Container>("rail");
        var offset = page.Get<TextElement>("snap-offset");
        var currentPage = page.Get<TextElement>("snap-page");
        var events = page.Get<TextElement>("snap-events");
        int changes = 0;
        rail.Scrolled += e => offset.TextContent = $"{Math.Round(vertical ? e.ScrollY : e.ScrollX)} px";
        rail.PageChanged += e => {
            currentPage.TextContent = $"第 {e.PageIndex+1} / 3 页";
            events.TextContent = $"结算 {++changes} 次";
        };
        page.Get<Yio.Button>("first-page").Clicked += () => rail.ScrollToPage(0, ScrollBehavior.Instant);
        page.Get<Yio.Button>("next-page").Clicked += () => rail.ScrollToPage(rail.PageIndex+1, ScrollBehavior.Smooth);
        page.Get<Yio.Button>("calibrate").Clicked += () => {
            rail.ScrollToPage(0, ScrollBehavior.Instant);
            rail.Classes.Toggle("calibrated");
        };
    }
}
