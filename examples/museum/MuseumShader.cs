using Godot;
using Yio;

public partial class Museum
{
    void BindShaderSpecimen()
    {
        var shader = GD.Load<Shader>("res://effects/foil.gdshader");
        var image = page.Get<Yio.Image>("foil-a");
        var a = stage.BindCanvasShader(image, shader);
        var b = stage.BindCanvasShader(page.Get<Yio.Image>("foil-b"), shader);
        a.Material.SetShaderParameter("ink", new Color("#80b6a0"));
        b.Material.SetShaderParameter("ink", new Color("#e5af57"));
        bool coral = false, sampling = false;
        var source = GD.Load<Texture2D>("res://effects/source-texture.tres");
        page.Get<Yio.Button>("shader-source").Clicked += () => {
            sampling = !sampling;
            a = stage.BindCanvasShader(image, shader, sampling ? source : null);
            a.Material.SetShaderParameter("sample_source", sampling);
            a.Material.SetShaderParameter("ink", new Color(coral ? "#e3836e" : "#80b6a0"));
        };
        page.Get<Yio.Button>("shader-tint").Clicked += () => {
            if (a == null) a = stage.BindCanvasShader(image, shader);
            coral = !coral;
            a.Material.SetShaderParameter("ink", new Color(coral ? "#e3836e" : "#80b6a0"));
        };
        page.Get<Yio.Button>("shader-release").Clicked += () => {
            a?.Dispose();
            a = null;
            coral = false;
            sampling = false;
        };
        int hitA = 0, hitB = 0;
        void ReadHits() => page.Get<TextElement>("shader-hits").TextContent = $"A {hitA}  /  B {hitB}";
        page.Get<Yio.Button>("shader-hit-a").Clicked += () => { hitA++; ReadHits(); };
        page.Get<Yio.Button>("shader-hit-b").Clicked += () => { hitB++; ReadHits(); };
    }
}
