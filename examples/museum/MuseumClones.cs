using System;
using System.Linq;
using Yio;

public partial class Museum
{
    void BindClones()
    {
        var root = page;
        var rack = root.Get<Container>("rack");
        var blueprint = root.GetTemplate("blueprint");
        int serial = 0, clicks = 0;

        void ShowOrder()
        {
            var rows = rack.Query(".clone");
            root.Get<TextElement>("order").TextContent = rows.Count == 0 ? "无实例"
                : string.Join(" · ", rows.Select(row => row.Get<TextElement>("serial").TextContent));
        }
        root.Get<Button>("clone-row").Clicked += () => {
            var row = blueprint.Instantiate();
            string number = (++serial).ToString();
            row.Get<TextElement>("serial").TextContent = number;
            row.Get<Button>("pick").Clicked += () => {
                row.Classes.Toggle("selected");
                root.Get<TextElement>("readout").TextContent = $"点击 {++clicks} · {number}";
            };
            rack.AddChild(row);
            ShowOrder();
        };
        root.Get<Button>("remove-row").Clicked += () => {
            var rows = rack.Query(".clone");
            if (rows.Count > 0) rows[0].Dispose();
            ShowOrder();
        };
    }
}
