using Godot;
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Yio;
using Panel = Yio.Container;
using Btn = Yio.Button;

public partial class ShowcaseMain : Godot.Node
{
    GodotStageDriver stage, overlay;
    ShowcaseWiring wiring;
    Panel page;
    Node3D scene;
    Camera3D camera;
    readonly List<IDisposable> mounts = new();
    readonly List<Panel> bars = new();
    readonly List<Node3D> targets = new();
    readonly List<IDisposable> tracking = new();
    string current;
    int wallet = 4200, selection, hp = 100, upperClicks, lowerClicks;
    double elapsed;
    float worldTime;
    bool hidden;
    TextElement clock;

    public override async void _Ready()
    {
        try
        {
            stage = new GodotStageDriver();
            AddChild(stage);
            wiring = new ShowcaseWiring((pkg, name) => stage.Host.InstantiateComponent(pkg, name),
                                        pkg => stage.ReadBytesFile($"ui/{pkg}.pkg.bin"), Show, msg => GD.Print(msg),
                                        stage.SetAdaptMode);
            wiring.Setup(stage.Host.Context);
            var args = OS.GetCmdlineUserArgs();
            Show(args.Length >= 2 && args[0] == "--page" ? args[1] : "home");
            if (args.Length >= 2 && args[0] == "--audit")
                await Audit(args[1]);
        }
        catch (Exception err)
        {
            GD.PushError(err.ToString());
            GetTree().Quit(1);
        }
    }
    public override void _Input(InputEvent ev)
    {
        if (ev is InputEventKey { Pressed : true, Echo : false, Keycode : Key.Escape })
        {
            if (overlay != null)
                CloseOverlay();
            else if (current != "home")
                Show("home");
        }
    }
    public override void _Process(double dt)
    {
        elapsed += dt;
        if (camera != null && current == "world" && targets.Count == 3)
        {
            worldTime += (float)dt;
            camera.Position = new Vector3(.5f * Mathf.Sin(worldTime * .4f), .15f, 6);
            targets[0].Position = new Vector3(-1.5f + Mathf.Sin(worldTime), .4f * Mathf.Cos(worldTime), 0);
            targets[1].Position = new Vector3(1.5f + 1.4f * Mathf.Sin(worldTime), .2f, 1.3f * Mathf.Cos(worldTime));
            targets[2].Position = new Vector3(3.8f, 5.8f * Mathf.Sin(worldTime * .7f), -.3f);
        }
        if (camera != null && tracking.Count > 0)
            camera.Position = new Vector3(.15f * Mathf.Sin((float)elapsed), 0, 6);
        if (clock != null && !clock.IsDisposed)
        {
            var time = TimeSpan.FromSeconds(elapsed).ToString(@"mm\:ss");
            if (clock.TextContent != time)
                clock.TextContent = time;
        }
    }
    async Task Frames(int n)
    {
        while (n-- > 0)
            await ToSignal(GetTree(), SceneTree.SignalName.ProcessFrame);
    }
    void CloseOverlay()
    {
        if (overlay != null)
        {
            overlay.AcceptsInput = false;
            overlay.QueueFree();
            overlay = null;
        }
        clock = null;
        if (current == "world" && page != null && !page.IsDisposed)
            Text("wp-stage-read", "舞台 1");
    }
    void Show(string name)
    {
        CloseOverlay();
        foreach (var binding in mounts)
            binding.Dispose();
        mounts.Clear();
        foreach (var binding in tracking)
            binding.Dispose();
        tracking.Clear();
        bars.Clear();
        targets.Clear();
        camera = null;
        hidden = false;
        if (scene != null)
        {
            scene.QueueFree();
            scene = null;
        }
        wiring.TeardownPage();
        page?.Dispose();
        current = name;
        page = stage.Instantiate("showcase", name) ?? throw new InvalidOperationException(name);
        wiring.WirePage(page, name);
        switch (name)
        {
        case "shop":
            Shop();
            break;
        case "character":
            Character();
            break;
        case "effects":
            Effects();
            break;
        case "texture-lab":
            Textures();
            break;
        case "world":
            World();
            break;
        case "stress":
            Stress();
            break;
        case "mini-hud":
            Hud(page);
            break;
        }
    }
    void Click(string id, Action handler) => page.Get<Btn>(id).Clicked += handler;
    void Text(string id, string value) => page.Get<TextElement>(id).TextContent = value;
    Panel Spawn(string template)
    {
        var item = page.GetTemplate(template).Instantiate();
        page.AddChild(item);
        return item;
    }
    void Shop()
    {
        var dialog = page.Get<Panel>("buy-dialog");
        var qty = page.Get<NumberField>("buy-qty");
        var prices = new[] { 6, 30, 98 };
        for (int i = 0; i < prices.Length; i++)
        {
            int id = i;
            Click("buy-" + id, () =>
                               {
                                   selection = id;
                                   qty.Value = 1;
                                   Text("shop-balance", "余额 " + wallet);
                                   dialog.Style.Display = DisplayMode.Flex;
                               });
        }
        Click("buy-cancel", () => dialog.Style.Display = DisplayMode.None);
        Click("buy-confirm", () =>
                             {
                                 int price = prices[selection] * (int)qty.Value;
                                 if (price > wallet)
                                 {
                                     Text("shop-balance", "余额不足 · " + wallet);
                                     return;
                                 }
                                 wallet -= price;
                                 page.Get<Yio.ProgressBar>("shop-credit").Value = wallet;
                                 Text("shop-balance", "余额 " + wallet);
                                 dialog.Style.Display = DisplayMode.None;
                             });
    }
    static MeshInstance3D Mesh(Mesh mesh, string color, Vector3 position)
    {
        return new MeshInstance3D { Mesh = mesh, Position = position,
                                    MaterialOverride =
                                        new StandardMaterial3D { AlbedoColor = new Color(color), Roughness = .72f } };
    }
    static Node3D Portrait()
    {
        var root = new Node3D();
        root.AddChild(new Camera3D { Position = new Vector3(0, 0, 4), Current = true,
                                     Projection = Camera3D.ProjectionType.Orthogonal, Size = 3 });
        root.AddChild(new DirectionalLight3D { RotationDegrees = new Vector3(-35, -28, 0), LightEnergy = 1.8f });
        root.AddChild(new OmniLight3D { Position = new Vector3(-1, 1, 2), LightEnergy = 1.4f });
        return root;
    }
    void Character()
    {
        var root = Portrait();
        var figure = new Node3D();
        root.AddChild(figure);
        figure.AddChild(Mesh(new CapsuleMesh { Radius = .44f, Height = 1.1f }, "408d98", new Vector3(0, -.18f, 0)));
        figure.AddChild(Mesh(new SphereMesh { Radius = .38f, Height = .7f }, "e4b970", new Vector3(0, .56f, 0)));
        figure.AddChild(
            Mesh(new BoxMesh { Size = new Vector3(.55f, .16f, .18f) }, "163a46", new Vector3(0, .60f, .29f)));
        figure.AddChild(Mesh(new CylinderMesh { TopRadius = .57f, BottomRadius = .43f, Height = .18f }, "cb9c46",
                             new Vector3(0, -.78f, 0)));
        var tween = figure.CreateTween().SetLoops();
        tween.TweenProperty(figure, "rotation:y", Mathf.Tau, 6);
        tween.TweenProperty(figure, "rotation:y", 0, 0);
        mounts.Add(stage.BindNativeScene(page.Get<Yio.Image>("native-slot"), root));
    }
    static readonly string[] EffectNames = { "fire", "sparks", "magic", "electricity", "hearts", "smoke" };

    void Effects()
    {
        var sprites = new[] { "smoke_07", "trace_02_rotated", "star_06", "spark_05_rotated", "symbol_01", "smoke_01" };
        var colors = new[] { "ff863e", "ffca72", "bc89ff", "58dfff", "ff92b2", "c0d3d8" };
        var emitters = new List<CpuParticles3D>();
        var shader = GD.Load<Shader>("res://effects/particle.gdshader");
        for (int i = 0; i < EffectNames.Length; i++)
        {
            var root = Portrait();
            var material = new ShaderMaterial { Shader = shader };
            material.SetShaderParameter("tint", new Color(colors[i]));
            material.SetShaderParameter("mask_texture", GD.Load<Texture2D>($"res://effects/{sprites[i]}.png"));
            var fade = new Gradient();
            fade.SetColor(0, Colors.White);
            fade.SetColor(1, new Color(1, 1, 1, 0));
            var particles = new CpuParticles3D
            {
                Amount = 32 + i * 4,
                UseFixedSeed = true,
                Seed = (uint)(103 + i),
                Lifetime = 1.4,
                Preprocess = 1.4,
                Direction = Vector3.Up,
                Spread = 18 + i * 7,
                Gravity = new Vector3(0, -.5f, 0),
                InitialVelocityMin = 1,
                InitialVelocityMax = 2.5f,
                ColorRamp = fade,
                Position = new Vector3(0, -.8f, 0),
                Mesh = new QuadMesh { Size = new Vector2(.68f, .68f), Material = material },
                Emitting = true
            };
            root.AddChild(particles);
            emitters.Add(particles);
            mounts.Add(stage.BindNativeScene(page.Get<Yio.Image>("fx-" + EffectNames[i]), root));
        }
        bool paused = false;
        Click("btn-fx-toggle", () =>
        {
            paused = !paused;
            foreach (var particles in emitters) particles.SpeedScale = paused ? 0 : 1;
            Text("fx-toggle-val", paused ? "已暂停" : "播放中");
        });
    }

    void Textures()
    {
        void Stats()
        {
            Text("ro-alive", "存活页：" + stage.Backend.ResidentAtlasPages);
            Text("ro-evicted", "累计逐出：" + stage.Backend.AtlasEvictions);
        }
        foreach (var group in new[] { "a", "b", "c" })
        {
            var strip = page.Get<Panel>("sprites-" + group);
            var button = page.Get<Btn>("btn-grp-" + group);
            bool hide = false;
            button.Clicked += () =>
            {
                hide = !hide;
                strip.Style.Display = hide ? DisplayMode.None : DisplayMode.Flex;
                button.TextContent = (hide ? "显示 " : "隐藏 ") + group.ToUpperInvariant() + " 组";
                Stats();
            };
        }
        Click("btn-refresh", Stats);
        Stats();
    }
    void CreateWorld()
    {
        scene = new Node3D();
        AddChild(scene);
        camera = new Camera3D { Position = new Vector3(0, 0, 6), Current = true };
        scene.AddChild(camera);
        scene.AddChild(new DirectionalLight3D { RotationDegrees = new Vector3(-35, -30, 0), LightEnergy = 1.7f });
    }
    void Hud(Panel hud)
    {
        clock = hud.Get<TextElement>("mh-clock");
        hud.Get<Btn>("btn-mh").Clicked += () => hud.Get<TextElement>("mh-read").TextContent =
            "点击 " + (++upperClicks) + " 次";
        hud.Get<Btn>("hud-close").Clicked += () =>
        {
            if (overlay != null)
                CloseOverlay();
            else
                Show("home");
        };
    }
    void World()
    {
        CreateWorld();
        worldTime = 0;
        hp = 100;
        upperClicks = lowerClicks = 0;
        scene.AddChild(Mesh(new BoxMesh { Size = new Vector3(18, .18f, 9) }, "293d4a", new Vector3(0, -1.2f, -3)));
        scene.AddChild(Mesh(new BoxMesh { Size = new Vector3(.7f, 1.7f, .28f) }, "63717e", new Vector3(1.65f, -.2f, 1.6f)));
        for (int i = 0; i < 3; i++)
        {
            var target = Mesh(new BoxMesh { Size = new Vector3(.85f, 1.2f, .7f) },
                              new[] { "658b8a", "a37b53", "61799d" }[i], new Vector3(i * 1.5f - .8f, 0, -i * .45f));
            target.RotationDegrees = new Vector3(0, 22, 0);
            scene.AddChild(target);
            targets.Add(target);
            var bar = Spawn("wp-bar");
            bars.Add(bar);
            mounts.Add(stage.FollowWorld(bar, target, camera, new Vector2(-24, -36)));
        }
        Text("wp-count-read", "锚点 3");
        Click("btn-wp-hp", () =>
                           {
                               hp = hp <= 25 ? 100 : hp - 25;
                               foreach (var bar in bars)
                                   bar.Get<Panel>("wp-fill").Style.Width = Length.Px(1.2f * hp);
                               Text("wp-hp-read", "血量 " + hp + "%");
                           });
        Click("btn-wp-dmg", () =>
                            {
                                for (int i = 0; i < targets.Count; i++)
                                {
                                    var damage = Spawn("wp-dmg");
                                    var follow = stage.FollowWorld(damage, targets[i], camera, new Vector2(0, -48));
                                    damage.Get<TextElement>("wp-dmg-text").TextContent = "-" + (90 + 7 * i);
                                    page.Context.CallLater(.7f, () =>
                                                                {
                                                                    follow.Dispose();
                                                                    if (!damage.IsDisposed)
                                                                        damage.Dispose();
                                                                });
                                }
                                Text("wp-dmg-read", "跳字 ×3");
                            });
        IDisposable plateMount = null;
        Panel plate = null;
        Click("btn-wp-mount", () =>
                              {
                                  if (plateMount != null)
                                  {
                                      plateMount.Dispose();
                                      plateMount = null;
                                      Text("wp-mount-read", "已回到屏幕");
                                  }
                                  else
                                  {
                                      plate ??= Spawn("wp-plate");
                                      plateMount = stage.MountInWorld(plate, targets[1], .009f);
                                      mounts.Add(plateMount);
                                      Text("wp-mount-read", "已挂载");
                                  }
                              });
        Click("btn-wp-probe", () => Text("wp-probe-read", "点击 " + (++lowerClicks) + " 次"));
        Click("btn-wp-stage", () =>
                              {
                                  overlay = new GodotStageDriver { StageOrder = 10 };
                                  AddChild(overlay);
                                  Hud(overlay.Instantiate("showcase", "mini-hud"));
                                  Text("wp-stage-read", "舞台 2");
                              });
    }
    void Stress()
    {
        CreateWorld();
        Click("btn-st-make", () =>
                             {
                                 if (bars.Count != 0)
                                     return;
                                 var template = page.GetTemplate("st-bar");
                                 for (int i = 0; i < 500; i++)
                                 {
                                     var xy = new Vector2(360 + i % 20 * 75, 88 + i / 20 * 36);
                                     var bar = template.Instantiate();
                                     page.AddChild(bar);
                                     bars.Add(bar);
                                     bar.Transform.Position = new YioVector2(xy.X, xy.Y);
                                     var target = new Node3D();
                                     scene.AddChild(target);
                                     targets.Add(target);
                                     target.GlobalPosition = camera.ProjectPosition(stage.ToViewport(xy), 6);
                                     bar.Get<Panel>("st-fill").Style.Width = Length.Px(18 + i % 68);
                                 }
                                 Text("st-read", "500 条 · 已生成");
                             });
        Click("btn-st-follow", () =>
                               {
                                   if (tracking.Count == 0)
                                   {
                                       for (int i = 0; i < bars.Count; i++)
                                           tracking.Add(stage.FollowWorld(bars[i], targets[i], camera));
                                   }
                                   else
                                   {
                                       foreach (var b in tracking)
                                           b.Dispose();
                                       tracking.Clear();
                                   }
                                   Text("st-read", $"{bars.Count} 条 · 跟随 {tracking.Count}");
                               });
        Click("btn-st-hide", () =>
                             {
                                 hidden = !hidden;
                                 for (int i = 0; i < bars.Count / 2; i++)
                                     bars[i].Style.Display = hidden ? DisplayMode.None : DisplayMode.Block;
                                 Text("st-read", $"{bars.Count} 条 · 可见 {(hidden?bars.Count/2:bars.Count)}");
                             });
    }
}
