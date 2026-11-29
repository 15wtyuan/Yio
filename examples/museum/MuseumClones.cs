using System;
using System.Linq;
using Yio;

public partial class Museum
{
    void BindRowOrder()
    {
        var rack = page.Get<Container>("rack");
        var a = rack.Get<Button>("A");
        var order = page.Get<TextElement>("order");
        var clicks = page.Get<TextElement>("clicks");
        int count = 0;
        void ReadOrder() => order.TextContent = string.Join(" · ", rack.Children.Select(child => child.Id));
        a.Clicked += () => clicks.TextContent = $"A 点击 {++count}";
        page.Get<Button>("rotate").Clicked += () => {
            rack.SetChildIndex(rack.GetChildAt(rack.ChildCount - 1), 0);
            ReadOrder();
        };
        page.Get<Button>("swap").Clicked += () => {
            rack.SwapChildrenAt(0, rack.ChildCount - 1);
            ReadOrder();
        };
        page.Get<Button>("park").Clicked += () => {
            if (a.Parent == rack) rack.RemoveChild(a);
            else rack.InsertChild(a, 1);
            ReadOrder();
        };
        releaseSpecimen = () => { if (a.Parent == null) a.Dispose(); };
        ReadOrder();
    }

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
