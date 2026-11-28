using System;
using System.Collections.Generic;
using System.Linq;
using System.Text.Json;
using Yio;

public partial class Museum
{
    void BindListSpecimen()
    {
        var rows = Enumerable.Range(0,10000).ToList();
        var revisions = new Dictionary<int,int>();
        var lastRecord = new Dictionary<ListItem,int>();
        var list = page.Get<ListView>("spec-list");
        var pane = page.Get<Yio.Container>("list-window");
        var selection = page.Get<TextElement>("list-selection");
        var pool = page.Get<TextElement>("list-pool");
        var range = page.Get<TextElement>("list-range");
        var total = page.Get<TextElement>("list-total");
        var shortRow = list.GetTemplate("short");
        var tallRow = list.GetTemplate("tall");
        int selected = -1, next = rows.Count, binds = 0, reused = 0;
        list.TemplateSelector = i => rows[i]%3 == 2 ? tallRow : shortRow;
        list.ItemExitClass = "exiting";
        list.BindItem = (item,index) => {
            binds++;
            int record = rows[index];
            if (!lastRecord.TryGetValue(item,out var old)) {
                item.On<ClickEvent>(_ => {
                    int previous = selected;
                    selected = rows[item.Index];
                    selection.TextContent = $"选中 · {selected:D5}";
                    int previousIndex = rows.IndexOf(previous);
                    if (previousIndex != -1) list.RefreshItem(previousIndex);
                    list.RefreshItem(item.Index);
                });
            } else if (record != old) reused++;
            lastRecord[item] = record;
            item.Query<TextElement>()[0].TextContent = $"[{index}]  记录 {record:D5}  /  v{revisions.GetValueOrDefault(record,1)}";
            if (record == selected) item.Classes.Add("picked");
            else item.Classes.Remove("picked");
        };
        list.ItemCount = rows.Count;
        page.Get<Yio.Button>("list-jump").Clicked += () => {
            if (rows.Count > 0) list.ScrollToItem(Math.Min(8000,rows.Count-1),ScrollBehavior.Instant);
        };
        void Home() { if (rows.Count > 0) list.ScrollToItem(0,ScrollBehavior.Instant); }
        page.Get<Yio.Button>("list-home").Clicked += Home;
        page.Get<Yio.Button>("list-insert").Clicked += () => { Home(); rows.Insert(0,next++); list.NotifyInserted(0); Home(); };
        page.Get<Yio.Button>("list-update").Clicked += () => {
            if (rows.Count == 0) return;
            Home();
            revisions[rows[0]] = revisions.GetValueOrDefault(rows[0],1)+1;
            list.RefreshItem(0);
        };
        page.Get<Yio.Button>("list-delete").Clicked += () => {
            if (rows.Count == 0) return;
            Home();
            int removed = rows[0];
            rows.RemoveAt(0);
            revisions.Remove(removed);
            if (selected == removed) { selected = -1; selection.TextContent = "选中 · 无"; }
            list.NotifyRemoved(0);
        };
        float previousOffset = -1;
        int previousBinds = -1, previousCount = -1;
        updateSpecimen = _ => {
            float offset = pane.ScrollPos.Y;
            if (previousOffset == offset && previousBinds == binds && previousCount == rows.Count) return;
            previousOffset = offset; previousBinds = binds; previousCount = rows.Count;
            using var dump = JsonDocument.Parse(stage.Host.DumpSceneJson());
            var nodes = dump.RootElement.EnumerateArray().ToDictionary(n=>n.GetProperty("node_id").GetUInt64());
            var state = nodes.Values.First(n=>n.GetProperty("id").GetString()=="spec-list").GetProperty("list");
            int first = -1,last = -1;
            var window = pane.Geometry.WorldRect;
            foreach (var active in state.GetProperty("active").EnumerateArray()) {
                var row = nodes[active[1].GetUInt64()];
                float top = row.GetProperty("world_matrix")[5].GetSingle();
                float height = row.GetProperty("layout").GetProperty("h").GetSingle();
                if (top+height<=window.Y+.1f || top>=window.Y+window.Height-.1f) continue;
                int i = active[0].GetInt32();
                first = first == -1 ? i : Math.Min(first,i);
                last = Math.Max(last,i);
            }
            total.TextContent = $"数据 {rows.Count}";
            range.TextContent = $"可见索引 {first} – {last}";
            pool.TextContent = $"实例 {state.GetProperty("slots").GetInt32()}  /  复用 {reused}";
        };
    }
}
