using Godot;
using Yio;

public partial class DiagnosticGame : Godot.Node
{
    public override void _Ready()
    {
        var stage=new GodotStageDriver();
        AddChild(stage);
        var page=stage.Instantiate("main","diag");
        if(page==null) return;
        int coins=0;
        if (!OS.GetEnvironment("YIO_TEST_DISCONNECT").Equals("1"))
            page.Get<Yio.Button>("buy").Clicked += () => coins++;
        stage.DiagnosticReadouts["coins"]=()=>coins.ToString();
    }
}
