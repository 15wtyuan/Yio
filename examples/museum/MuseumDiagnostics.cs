using System;
using System.Linq;
using Yio;

public partial class Museum
{
    void BindDiagnosticCards()
    {
        var cards = page.Query(".diagnostic").OrderBy(node => node.Id, StringComparer.Ordinal).ToArray();
        var query = page.Get<TextField>("diagnostic-query");
        var position = page.Get<TextElement>("position");
        var matches = cards;
        Yio.Node shown = cards[0];
        int index = 0;
        void Show()
        {
            shown?.Classes.Remove("shown");
            shown = matches.Length > 0 ? matches[index] : null;
            shown?.Classes.Add("shown");
            position.TextContent = shown == null ? "没有匹配的诊断码"
                : $"{index + 1} / {matches.Length} · {shown.Id.Substring(5)}";
        }
        void Move(int delta)
        {
            if (matches.Length == 0) return;
            index = (index + matches.Length + delta) % matches.Length;
            Show();
        }
        query.ValueChanged += _ => {
            string pattern = query.Value.Trim();
            matches = cards.Where(node => node.Id.Substring(5).Contains(pattern, StringComparison.OrdinalIgnoreCase)).ToArray();
            index = 0;
            Show();
        };
        page.Get<Button>("next-code").Clicked += () => Move(1);
        page.Get<Button>("previous-code").Clicked += () => Move(-1);
        Show();
    }
}
