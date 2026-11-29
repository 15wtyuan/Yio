using Yio;

public partial class Museum
{
    void BindAtlasCache()
    {
        var backend = stage.Backend;
        float original = backend.AtlasIdleSeconds;
        backend.AtlasIdleSeconds = .8f;
        var groups = page.Get<TextElement>("visible-sprites");
        var counts = page.Get<TextElement>("cache-reading");
        bool[] visible = { true, true, true };
        string[] ids = { "first-a", "second-a", "only-b" };
        void ShowGroups() => groups.TextContent = $"A 可见 {(visible[0] ? 1 : 0) + (visible[1] ? 1 : 0)} / B 可见 {(visible[2] ? 1 : 0)}";
        for (int i = 0; i < ids.Length; i++) {
            int index = i;
            var image = page.Get<Image>("image-" + ids[i]);
            page.Get<Button>(ids[i]).Clicked += () => {
                visible[index] = !visible[index];
                image.Classes.Toggle("off");
                ShowGroups();
            };
        }
        int resident = -1, evicted = -1;
        updateSpecimen = _ => {
            if (resident == backend.ResidentAtlasPages && evicted == backend.AtlasEvictions) return;
            resident = backend.ResidentAtlasPages;
            evicted = backend.AtlasEvictions;
            counts.TextContent = $"宿主驻留 {resident} 页 / 累计逐出 {evicted}";
        };
        releaseSpecimen = () => backend.AtlasIdleSeconds = original;
        ShowGroups();
    }
}
