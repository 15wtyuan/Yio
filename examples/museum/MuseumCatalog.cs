using System;
using System.Collections.Generic;
using System.Linq;
using Yio;

public partial class Museum
{
    string lastSpecimen, catalogGroup, catalogStatus;
    readonly Dictionary<string,string> reviewMarks = new();
    Action refreshCatalog;

    void SelectGroup(string code)
    {
        catalogGroup = code;
        refreshCatalog();
    }

    void BindCatalog()
    {
        var search = page.Get<TextField>("search");
        var count = page.Get<TextElement>("matches");
        var filters = page.Query(".filter").Concat(page.Query(".review")).ToArray();
        var families = page.Query(".family");
        var rows = page.Query(".entry").Select(row => {
            string id = row.Id.Substring(5);
            return (row, id, terms:row.Get<TextElement>("terms-"+id).TextContent,
                mark:row.Get<TextElement>("mark-"+id));
        }).ToArray();
        catalogGroup = catalogStatus = "all";
        refreshCatalog = () => {
            var visibleFamilies = new HashSet<string>();
            int matches = 0;
            foreach (var entry in rows)
            {
                string group = entry.id.Substring(0,1);
                string status = reviewMarks.GetValueOrDefault(entry.id, "pending");
                bool visible = (catalogGroup == "all" || catalogGroup == group)
                    && (catalogStatus == "all" || catalogStatus == status)
                    && entry.terms.Contains(search.Value.Trim(), StringComparison.OrdinalIgnoreCase);
                entry.row.Style.Display = visible ? DisplayMode.Flex : DisplayMode.None;
                entry.mark.TextContent = status == "pass" ? "通过" : status == "difference" ? "有差异" : "待验";
                if (visible) { ++matches; visibleFamilies.Add(group); }
            }
            foreach (var family in families)
                family.Style.Display = visibleFamilies.Contains(family.Id.Substring(7)) ? DisplayMode.Flex : DisplayMode.None;
            foreach (var tab in filters)
            {
                if (tab.Id == "group-"+catalogGroup || tab.Id == "status-"+catalogStatus) tab.Classes.Add("chosen");
                else tab.Classes.Remove("chosen");
            }
            count.TextContent = matches == 0 ? "无匹配标本" : $"{matches} 项";
        };
        search.ValueChanged += _ => refreshCatalog();
        foreach (string state in new[] { "all","pending","difference","pass" })
            page.Get<Button>("status-"+state).Clicked += () => { catalogStatus = state; refreshCatalog(); };
        var last = page.Get<Container>("last-review");
        if (lastSpecimen == null) last.Style.Display = DisplayMode.None;
        else
        {
            page.Get<TextElement>("last-name").TextContent = "刚查看 "+lastSpecimen;
            foreach (string state in new[] { "pending","difference","pass" })
                page.Get<Button>("mark-"+state).Clicked += () => {
                    reviewMarks[lastSpecimen] = state;
                    refreshCatalog();
                };
        }
        refreshCatalog();
    }
}
