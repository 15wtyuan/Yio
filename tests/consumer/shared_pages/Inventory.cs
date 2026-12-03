using Godot;
using Yio;
using GodotStageDriver = Yio.GodotPageStage;

public partial class Inventory : Godot.Node
{
    GodotStageDriver stage;
    Yio.Container page;
    Yio.Button button;
    int inventory, retiredClicks;
    bool reopen;

    public override void _Ready()
    {
        stage = new GodotStageDriver();
        AddChild(stage);
        Open();
    }

    public void Open()
    {
        var next = stage.Instantiate("main", "main");
        page?.Dispose();
        page = next;
        button = page.Get<Yio.Button>("collect");
        if (!ReferenceEquals(button, page.Get<Yio.Button>("collect")) || page.TryGet<TextElement>("collect", out _))
            throw new System.InvalidOperationException("Scoped lookup lost identity or type.");
        var count = page.Get<TextElement>("count");
        var owner = page;
        void Collect()
        {
            if (owner.IsDisposed) retiredClicks++;
            button.Classes.Toggle("selected");
            count.TextContent = "Items " + (++inventory);
            if (reopen)
            {
                reopen = false;
                Open();
            }
        }
        button.Clicked += Collect;
        button.Clicked += Collect;
        button.Clicked -= Collect;
        button.Clicked += Collect;
        button.Clicked += Collect;
    }

    public void Close() => page.Dispose();
    public int Clicks() => inventory;
    public int RetiredClicks() => retiredClicks;
    public bool Released() => page.IsDisposed && button.IsDisposed;
    public string Label() => page.Get<TextElement>("count").TextContent;
    public bool Selected() => button.Classes.Contains("selected");
    public void ReopenOnClick() => reopen = true;

    public Godot.Collections.Dictionary EditNodes()
    {
        button.Classes.Replace("selected", "confirmed");
        var confirmed = page.Query("button.confirmed");
        bool replaced = !button.Classes.Contains("selected") && confirmed.Count == 1 && confirmed[0] == button;
        button.Dispose();
        button.Dispose();
        bool removed = button.IsDisposed && !page.TryGet<Yio.Button>("collect", out _);
        var count = page.Get<TextElement>("count");
        page.TextContent = "Inventory closed";
        return new Godot.Collections.Dictionary
        {
            ["class_replaced"] = replaced, ["button_disposed"] = removed,
            ["label_disposed"] = count.IsDisposed, ["text"] = page.TextContent
        };
    }

    public bool OpenEditor()
    {
        page = stage.Instantiate("main", "editor");
        var rich = page.Get<TextElement>("rich");
        var emphasis = rich.Get<TextElement>("emphasis");
        rich.TextContent = "Updated";
        return emphasis.IsDisposed && rich.TextContent == "Updated";
    }

    public Vector2 Point()
    {
        var rect = button.Geometry.WorldRect;
        return stage.ToViewport(new Vector2(rect.X + rect.Width / 2, rect.Y + rect.Height / 2));
    }
}
