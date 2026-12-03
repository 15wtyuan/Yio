using System;
using Godot;

namespace Yio
{
    /// <summary>Thin host facade forwarding stage lifecycle and diagnostics to the shared Godot stage.</summary>
    public sealed class StageHost : IDisposable
    {
        readonly GodotStageDriver driver;
        internal StageHost(GodotStageDriver driver) => this.driver = driver;

        public UIContext Context => driver.Context;
        public bool IsDisposed => driver.IsStageDisposed;
        public uint CursorIntent => driver.CursorIntent;
        public void Step(float delta) => driver.StepStage(delta);
        public string DumpSceneJson() => driver.DumpSceneJson();
        public Rect2 CursorRect(Node node) => driver.CursorRect(node);
        public string EditorText(NumberField field) => driver.EditorText(field);
        public Container InstantiateComponent(string package, string template) => driver.InstantiateComponent(package, template);

        public void SetImageSizes(string[] paths, uint[] ws, uint[] hs)
        {
            if (paths == null || paths.Length == 0) return;
            if (ws == null || ws.Length < paths.Length)
                throw new ArgumentException("Widths array is shorter than paths.", nameof(ws));
            if (hs == null || hs.Length < paths.Length)
                throw new ArgumentException("Heights array is shorter than paths.", nameof(hs));
            for (int i = 0; i < paths.Length; i++)
            {
                if (!string.IsNullOrEmpty(paths[i]))
                    driver.SetCustomImageSize(paths[i], new Vector2I((int)ws[i], (int)hs[i]));
            }
        }

        public void Dispose() => driver.CloseStage();
    }

    /// <summary>Thin metrics facade reading atlas and canvas counts from the shared Godot stage.</summary>
    public sealed class StageBackend
    {
        readonly GodotStageDriver driver;
        internal StageBackend(GodotStageDriver driver) => this.driver = driver;

        public int ResidentAtlasPages => driver.ReadResourceCount("atlas_pages");
        public int AtlasEvictions => driver.ReadResourceCount("atlas_evictions");
        public long MeshUploads => driver.ReadResourceCount("mesh_uploads");
        public int VisibleMeshBatches => driver.ReadResourceCount("items");
        public int MirrorCount => driver.ReadResourceCount("items");
        public Texture2D GlyphPageTexture(int index) => driver.GlyphPageTexture(index);

        public float AtlasIdleSeconds
        {
            get => driver.AtlasIdleSeconds;
            set => driver.AtlasIdleSeconds = value;
        }
    }
}
