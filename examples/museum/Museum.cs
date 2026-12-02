using System;
using Godot;
using Yio;
using Page = Yio.Container;

public partial class Museum : Godot.Node
{
    GodotStageDriver stage;
    GodotPageStage pageStage;
    Page page;
    string current;

    public override void _Ready()
    {
        string[] args = OS.GetCmdlineUserArgs();
        Open(args.Length >= 2 && args[0] == "--page" ? args[1] : "home");
        StartAudit(args);
    }

    partial void StartAudit(string[] args);

    public override void _UnhandledKeyInput(InputEvent ev)
    {
        if (current == "I07" && ev is InputEventKey { Keycode: Key.M, Pressed: true, Echo: false })
            page.Get<TextElement>("host-keys").TextContent = (++dialogHostKeys).ToString();
        if (current != "home" && ev is InputEventKey { Keycode: Key.Escape, Pressed: true, Echo: false })
        {
            if (pageStage == null)
                foreach (var dropdown in page.Query<Dropdown>())
                    if (dropdown.IsOpen) return;
            Open("home");
        }
    }

    void Open(string name)
    {
        if (current == "home")
        {
            catalogQuery = page.Get<TextField>("search").Value;
            catalogScroll = page.ScrollPos;
        }
        Page next;
        if (name == "P04")
        {
            if (pageStage == null) AddChild(pageStage = new GodotPageStage());
            next = pageStage.Instantiate("museum", name);
        }
        else
        {
            if (stage == null)
            {
                AddChild(stage = new GodotStageDriver());
                RegisterGauge();
            }
            next = stage.Instantiate("museum", name);
        }
        if (next == null) throw new InvalidOperationException(name);
        CloseSpecimen();
        page?.Dispose();
        page = next;
        current = name;
        if (name == "P04")
        {
            if (stage != null)
            {
                stage.AcceptsInput = false;
                stage.QueueFree();
                stage = null;
            }
            BindP04();
            return;
        }
        pageStage?.QueueFree();
        pageStage = null;
        if (name == "home") BindCatalog();
        if (name == "C04") BindGaugeLifecycle();
        if (name == "C05") BindListComponents();
        if (name == "S05") BindRuntimeStyles();
        if (name == "I06") BindGestures();
        if (name == "I12") BindDrags();
        if (name == "I08") BindCursor();
        if (name == "I09") BindTextEditing();
        if (name == "I05")
        {
            int selections = 0;
            page.Get<Yio.Tree>("tree").SelectionChanged += _ =>
                page.Get<TextElement>("selections").TextContent = (++selections).ToString();
            page.Get<Yio.Button>("read-tabs").Clicked += ReadSelectedTabs;
        }
        if (name == "E04") BindDeviceSpecimen();
        if (name == "E06") BindDiagnosticCards();
        if (name == "E07") BindAtlasCache();
        if (name == "P10") BindMaskSpecimen();
        if (name == "I11") BindTreeBranches();
        if (name == "E05") BindPerformanceSpecimen();
        if (name == "E08") BindMeterComparison();
        if (name == "T03")
        {
            int activations = 0;
            foreach (var link in page.Query<Yio.Link>())
                link.Clicked += () => page.Get<TextElement>("link-reading").TextContent = $"{++activations} / {link.Href}";
        }
        if (name == "I04") BindChoiceSpecimen();
        if (name == "I03") BindNumericSpecimen();
        if (name == "I10") BindMeterMotion();
        if (name == "C03") BindListSpecimen();
        if (name == "C08") BindStaticList();
        if (name == "C02") BindClones();
        if (name == "C07") BindRowOrder();
        if (name == "C06") BindSchedule();
        if (name == "H01") BindStageSpecimen();
        if (name == "H02") BindProjectionSpecimen();
        if (name == "H04") BindDepthProjection();
        if (name == "H03") BindShaderSpecimen();
        if (name == "A03") BindAnimationSpecimen();
        if (name == "A09") BindPlayback();
        if (name == "A06") BindTweenChannels();
        if (name == "A07") BindHeightTween();
        if (name == "L05") BindScrollSpecimen();
        if (name == "L04") BindAdaptation();
        if (name == "I07") BindDialogs();
        if (name == "L09") BindScrollSpecimen(vertical:true);
        foreach (var button in page.Query<Yio.Button>())
        {
            string id = button.Id;
            if (id.StartsWith("open-", StringComparison.Ordinal))
                button.Clicked += () => Open(id.Substring(5));
            else if (id.StartsWith("log-", StringComparison.Ordinal))
                button.Clicked += () => page.Get<TextElement>("readout").TextContent = id.Substring(4);
            else if (id == "reset")
                button.Clicked += () => Open(name);
            else if (id == "read-name")
                button.Clicked += () => page.Get<TextElement>("detail").TextContent =
                    page.Get<Yio.Container>("long-cn").TextContent + " / " + page.Get<Yio.Container>("long-en").TextContent;
            else if (id == "measure-type")
                button.Clicked += () => {
                    var metrics = page.Context.MeasureText("山川", "Museum Sans", 24);
                    page.Get<TextElement>("font-reading").TextContent = $"山川 / {Math.Round(metrics.W)} px / {metrics.LineCount} 行";
                };
            else if (id == "inspect-input")
                button.Clicked += () => {
                    int length = page.Get<TextField>("limited").Value.Length;
                    int breaks = page.Get<TextArea>("sample").Value.Split('\n').Length - 1;
                    string locked = page.Get<TextField>("locked").Value;
                    page.Get<TextElement>("input-reading").TextContent =
                        $"单行长度 {length}　手动换行 {breaks}　只读值 {locked}";
                };
            else if (id == "variant")
                button.Clicked += () => page.Get<Yio.Node>("sample").Classes.Toggle("variant");
            else if (id == "swap-bitmap")
            {
                bool tall = false;
                button.Clicked += () => {
                    tall = !tall;
                    foreach (var image in page.Query<Yio.Image>())
                        image.Src = tall ? "reference/tall.png" : "reference/wide.png";
                };
            }
            else if (id.StartsWith("toggle-", StringComparison.Ordinal))
                button.Clicked += () => page.Get<Yio.Node>("sample").Classes.Toggle(id.Substring(7));
            else if (id == "local-override")
                button.Clicked += () => page.Get<Yio.Node>("local").Classes.Toggle("local");
            else if (id == "read-tree")
                button.Clicked += () => {
                    var sample = page.Get<Yio.Container>("sample");
                    var image = sample.Get<Yio.Image>("mark");
                    var trigger = sample.Get<Yio.Button>("count");
                    var counter = sample.Get<TextElement>("readout");
                    if (image.Parent == sample && trigger.Parent == sample && counter.Parent == sample)
                    {
                        var ids = new System.Collections.Generic.List<string>();
                        foreach (var child in sample.Children) if (child.Id.Length > 0) ids.Add(child.Id);
                        page.Get<TextElement>("tree-reading").TextContent = sample.Id + " / " + string.Join(" · ", ids);
                    }
                };
            else if (id == "count")
            {
                int taps = 0;
                button.Clicked += () => page.Get<TextElement>("readout").TextContent = (++taps).ToString();
            }
        }
    }

}
