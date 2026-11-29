using System;
using System.Collections.Generic;
using System.Linq;
using Yio;

public partial class Museum
{
    string catalogGroup = "all";
    string catalogQuery = "";
    YioVector2 catalogScroll;

    void BindCatalog()
    {
        var search = page.Get<TextField>("search");
        search.Value = catalogQuery;
        var count = page.Get<TextElement>("matches");
        var filters = page.Query(".filter").Cast<Button>().ToArray();
        var families = page.Query(".family");
        var rows = page.Query(".entry").Select(row => {
            string id = row.Id.Substring(5);
            return (row, group:id.Substring(0, 1), terms:row.Get<TextElement>("terms-"+id).TextContent);
        }).ToArray();
        void Refresh()
        {
            string query = search.Value.Trim();
            var visibleFamilies = new HashSet<string>();
            int matches = 0;
            foreach (var entry in rows)
            {
                bool visible = (catalogGroup == "all" || catalogGroup == entry.group)
                    && entry.terms.Contains(query, StringComparison.OrdinalIgnoreCase);
                entry.row.Style.Display = visible ? DisplayMode.Flex : DisplayMode.None;
                if (visible) { ++matches; visibleFamilies.Add(entry.group); }
            }
            foreach (var family in families)
                family.Style.Display = visibleFamilies.Contains(family.Id.Substring(7)) ? DisplayMode.Flex : DisplayMode.None;
            foreach (var tab in filters)
            {
                if (tab.Id == "group-"+catalogGroup) tab.Classes.Add("chosen");
                else tab.Classes.Remove("chosen");
            }
            count.TextContent = matches == 0 ? "无匹配标本" : $"{matches} 项";
        }
        search.ValueChanged += _ => Refresh();
        foreach (var tab in filters)
            tab.Clicked += () => { catalogGroup = tab.Id.Substring(6); Refresh(); };
        Refresh();
        if (catalogScroll.Y > 0)
        {
            var catalog = page;
            var position = catalogScroll;
            catalog.Context.CallAfterLayout(() => {
                if (!catalog.IsDisposed) catalog.ScrollTo(position, ScrollBehavior.Instant);
            });
        }
    }
}
