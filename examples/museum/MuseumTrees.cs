using System.Linq;
using Yio;

public partial class Museum
{
    void ReadSelectedTabs()
    {
        var selected = page.Query<Tab>().Where(tab => tab.Selected).Select(tab => tab.TextContent);
        page.Get<TextElement>("tab-reading").TextContent = string.Join(" / ", selected);
    }

    void BindTreeBranches()
    {
        var tree = page.Get<Tree>("branches");
        var branches = tree.Query<TreeItem>().Where(item => item.IsBranch).ToArray();
        void Read() {
            var selected = tree.SelectedItem;
            page.Get<TextElement>("tree-reading").TextContent =
                $"展开 {branches.Count(item => item.Expanded)} / {branches.Length}　选中 {selected.Id} · {selected.Level} 层";
        }
        foreach (var branch in branches)
            branch.ExpandedChanged += e => {
                page.Get<TextElement>("tree-event").TextContent =
                    $"{e.Item.Id} · {e.Item.Level} 层 · {(e.Expanded ? "展开" : "收起")}";
                Read();
            };
        tree.SelectionChanged += _ => Read();
        page.Get<Button>("expand-all").Clicked += () => { tree.ExpandAll(); Read(); };
        page.Get<Button>("collapse-all").Clicked += () => { tree.CollapseAll(); Read(); };
        Read();
    }
}
