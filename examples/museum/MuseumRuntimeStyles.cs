using System;
using System.Collections.Generic;
using Yio;

public partial class Museum
{
    void BindRuntimeStyles()
    {
        var sheet = page.Context.StyleSheet;
        var local = page.Get<Container>("plate-a").Style;
        var count = page.Get<TextElement>("rules-reading");
        var diagnostic = page.Get<TextElement>("error-reading");
        var handles = new Stack<IDisposable>();
        void ReadCount() => count.TextContent = $"临时规则 {handles.Count}";
        void AddRule(string color)
        {
            handles.Push(sheet.Add(".live-plate { --ink:" + color + " }"));
            ReadCount();
        }
        void ReleaseHandles()
        {
            while (handles.TryPop(out var rule)) rule.Dispose();
        }
        page.Get<Button>("add-coral").Clicked += () => AddRule("#ef896b");
        page.Get<Button>("add-gold").Clicked += () => AddRule("#f4bd54");
        page.Get<Button>("undo-rule").Clicked += () => {
            if (handles.TryPop(out var rule)) rule.Dispose();
            ReadCount();
        };
        page.Get<Button>("clear-rules").Clicked += () => {
            sheet.Clear();
            handles.Clear();
            ReadCount();
        };
        page.Get<Button>("apply-vars").Clicked += () => {
            local.SetVar("--ink", new YioColor(182 / 255f, 166 / 255f, 201 / 255f, 1f));
            local.SetVar("--edge", Length.Px(6));
            local.SetVar("--alpha", .5f);
            local.SetVar("--cut", "circle(40%)");
        };
        page.Get<Button>("remove-vars").Clicked += () => {
            foreach (string name in new[] { "--ink", "--edge", "--alpha", "--cut" })
                local.RemoveVar(name);
        };
        page.Get<Button>("try-invalid").Clicked += () => {
            try {
                using var rule = sheet.Add(".live-plate[ { color:red }");
                diagnostic.TextContent = "错误规则被接受";
            } catch (UIStyleException) {
                diagnostic.TextContent = "已拒绝错误规则";
            }
        };
        releaseSpecimen = ReleaseHandles;
    }
}
