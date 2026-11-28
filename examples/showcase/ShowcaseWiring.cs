using System;
using Yio;

public sealed class ShowcaseWiring
{
    readonly Func<string, string, Container> _instantiate;
    readonly Func<string, byte[]> _readPackageBytes;
    readonly Action<string> _show;
    readonly Action<string> _log;
    readonly Func<string, bool> _setAdaptMode;

    Container _page;

    public ShowcaseWiring(
        Func<string, string, Container> instantiate,
        Func<string, byte[]> readPackageBytes,
        Action<string> show,
        Action<string> log,
        Func<string, bool> setAdaptMode)
    {
        _instantiate = instantiate;
        _readPackageBytes = readPackageBytes;
        _show = show;
        _log = log;
        _setAdaptMode = setAdaptMode;
    }

    void Log(string s) => _log(s);

    /// <summary>在实例化页面前注册组件工厂，已创建的组件保留原类型。</summary>
    public void Setup(UIContext ctx)
    {
        ctx.RegisterComponent("lifecycle-widget", (c, id) => new LifecycleWidget(c, id));
    }

    public void WirePage(Container page, string pageName)
    {
        _page = page;
        WireNav(page, pageName);
        WireControls(page, pageName);
        WireSettingsTabs(page, pageName);
        WireListViews(page, pageName);
    }

    /// <summary>宿主应在销毁页面前调用此方法，以撤销样式规则并解除静态事件订阅。</summary>
    public void TeardownPage()
    {
        TeardownRuntimeCssPage();
        TeardownComponentLabPage();
        _page = null;
    }

    static readonly (string cardId, string page)[] NAV_CARDS =
    {
        ("nav-settings", "settings"),
        ("nav-inventory", "inventory"),
        ("nav-mail", "mail"),
        ("nav-shop", "shop"),
        ("nav-character", "character"),
        ("nav-form", "form"),
        ("nav-lab", "lab"),
        ("nav-anim", "m2-animation"),
        ("nav-layout", "layout-anim"),
        ("nav-infra", "api-infra"),
        ("nav-rtcss", "runtime-css"),
        ("nav-comp", "component-lab"),
        ("nav-shape", "shape-mask"),
        ("nav-swipe", "swipe"),
        ("nav-tree", "tree"),
        ("nav-evict", "texture-lab"),
        ("nav-fx", "effects"),
        ("nav-world", "world"),
        ("nav-stress", "stress"),
        ("nav-adapt", "adapt"),
    };

    static readonly (string tabId, string panelId)[] SETTINGS_TABS =
    {
        ("tab-audio", "panel-audio"),
        ("tab-graphics", "panel-graphics"),
        ("tab-controls", "panel-controls"),
        ("tab-account", "panel-account"),
        ("tab-search", "panel-search"),
    };

    readonly System.Collections.Generic.List<IDisposable> _rtRegs = new();

    void WireNav(Container page, string pageName)
    {
        // 页面查询只在当前组件作用域内查找。嵌在 page-top 里的返回按钮要从该组件查询。
        if (!page.TryGet<Button>("back-home", out var back)
            && page.TryGet<CustomElement>("page-top", out var top))
        {
            top.TryGet<Button>("back-home", out back);
        }
        if (back != null)
            back.Clicked += () => _show("home");
        if (pageName == "m2-animation" && page.TryGet<Button>("btn-replay", out var replay))
            replay.Clicked += ReplayCurrentPage;
        if (pageName == "m2-animation")
            WireM2AnimationDrivers(page);
        if (pageName == "layout-anim")
            WireLayoutAnimDrivers(page);
        if (pageName == "api-infra")
            WireInfraDrivers(page);
        if (pageName == "adapt")
            WireAdaptModeSwitch(page);
        Container nav = pageName == "home" ? page : null;
        if (pageName == "component-lab" && page.TryGet<CustomElement>("cl-nav", out var sharedNav))
        {
            nav = sharedNav;
            sharedNav.Get<Button>("back-home").Clicked += () => _show("home");
        }
        if (nav != null)
        {
            foreach (var (id, target) in NAV_CARDS)
            {
                void Bind(string key)
                {
                    if (nav.TryGet<Button>(key, out var button))
                        button.Clicked += () => _show(target);
                }
                Bind(id);
                if (pageName == "home")
                {
                    Bind("quick-" + target);
                    Bind("hero-" + target);
                }
            }
        }
    }

    void WireAdaptModeSwitch(Container page)
    {
        if (!page.TryGet<TextElement>("adapt-readout", out var readout)) return;
        void SetMode(string mode)
        {
            if (_setAdaptMode(mode))
                readout.TextContent = mode;
        }
        if (page.TryGet<Button>("btn-mode-letterbox", out var lb)) lb.Clicked += () => SetMode("letterbox");
        if (page.TryGet<Button>("btn-mode-fit-width", out var fw)) fw.Clicked += () => SetMode("fit-width");
        if (page.TryGet<Button>("btn-mode-fit-height", out var fh)) fh.Clicked += () => SetMode("fit-height");
    }

    void WireLayoutAnimDrivers(Container page)
    {
        bool foldOpen = false;
        if (page.TryGet<Button>("btn-fold", out var bFold) && page.TryGet<Container>("fold-body", out var foldBody))
        {
            bFold.Clicked += () =>
            {
                foldOpen = !foldOpen;
                if (foldOpen) { foldBody.Classes.Add("open"); bFold.TextContent = "收起"; }
                else { foldBody.Classes.Remove("open"); bFold.TextContent = "展开"; }
            };
        }
        bool sideCollapsed = false;
        if (page.TryGet<Button>("btn-sidebar", out var bSide) && page.TryGet<Container>("sidebar-pair", out var pair))
        {
            bSide.Clicked += () =>
            {
                sideCollapsed = !sideCollapsed;
                if (sideCollapsed) { pair.Classes.Add("collapsed"); bSide.TextContent = "展开侧栏"; }
                else { pair.Classes.Remove("collapsed"); bSide.TextContent = "收起侧栏"; }
            };
        }
        bool vwWide = false;
        if (page.TryGet<Button>("btn-vw", out var bVw) && page.TryGet<Container>("vw-panel", out var vwPanel))
        {
            bVw.Clicked += () =>
            {
                vwWide = !vwWide;
                if (vwWide) { vwPanel.Classes.Add("wide"); bVw.TextContent = "缩回"; }
                else { vwPanel.Classes.Remove("wide"); bVw.TextContent = "拉宽"; }
            };
        }
        if (!page.TryGet<Button>("btn-tween", out var bTween) || !page.TryGet<Container>("tween-panel", out var tweenPanel))
            return;
        bool tweenTall = false;
        bTween.Clicked += () =>
        {
            tweenTall = !tweenTall;
            float from = tweenTall ? 60f : 220f;
            float to = tweenTall ? 220f : 60f;
            tweenPanel.Tween(TweenChannel.Height)
                .FromPx(from)
                .ToPx(to)
                .Duration(0.6f)
                .Ease(Yio.EaseKind.CubicOut)
                .Start();
        };
    }

    void WireM2AnimationDrivers(Container page)
    {
        if (page.TryGet<Container>("b11-target", out var playTarget))
        {
            playTarget.On<ClickEvent>(_ =>
                playTarget.Play("m2-play-fade")
                    .OnEnd(() => Log("[Showcase] m2 #11 Play(m2-play-fade) end")));
        }
        if (page.TryGet<Container>("b11-hook", out var hookTarget))
        {
            hookTarget.On<ClickEvent>(_ =>
                hookTarget.Play("m2-hookanim")
                    .OnKey(0.5f, () => Log("[Showcase] m2 #11 OnKey(0.5) fired"))
                    .OnHook("half", () => Log("[Showcase] m2 #11 OnHook(half) fired")));
        }
        if (!page.TryGet<Container>("b12-target", out var handleTarget))
            return;
        Yio.AnimationHandle handle = null;
        if (page.TryGet<Button>("btn-h-play", out var bPlay))
            bPlay.Clicked += () =>
            {
                handle = handleTarget.Play("m2-play-fade");
                Log("[Showcase] m2 #12 Play -> new handle");
            };
        if (page.TryGet<Button>("btn-h-pause", out var bPause))
            bPause.Clicked += () =>
            {
                handle?.Pause();
                Log($"[Showcase] m2 #12 Pause @ t={(handle?.Time ?? -1f):F2}s");
            };
        if (page.TryGet<Button>("btn-h-resume", out var bResume))
            bResume.Clicked += () =>
            {
                handle?.Resume();
                Log("[Showcase] m2 #12 Resume");
            };
        if (page.TryGet<Button>("btn-h-stop", out var bStop))
            bStop.Clicked += () =>
            {
                handle?.Stop();
                Log("[Showcase] m2 #12 Stop（句柄失效）");
            };
        if (page.TryGet<Button>("btn-h-seek", out var bSeek))
            bSeek.Clicked += () =>
            {
                if (handle == null) return;
                handle.Time = 0.5f;
                Log("[Showcase] m2 #12 seek Time=0.5s");
            };
    }

    /// <summary>UIContext 的延迟回调可能晚于页面销毁，执行前需检查目标节点。</summary>
    void WireInfraDrivers(Container page)
    {
        var ui = page.Context;

        if (page.TryGet<TextElement>("infra-clock", out var clock) &&
            page.TryGet<TextElement>("infra-frames", out var frames))
        {
            float elapsed = 0f;
            long pumps = 0;
            void Tick(float dt)
            {
                elapsed += dt;
                pumps++;
                clock.TextContent = elapsed.ToString("F1") + " s";
                frames.TextContent = pumps + " 帧";
            }
            var sub = page.OnUpdate(Tick);
            if (page.TryGet<Button>("btn-clock-toggle", out var toggle))
                toggle.Clicked += () =>
                {
                    if (sub == null) sub = page.OnUpdate(Tick);
                    else { sub.Dispose(); sub = null; }
                };
        }

        if (page.TryGet<Button>("btn-later", out var laterBtn) &&
            page.TryGet<TextElement>("infra-later", out var later))
        {
            laterBtn.Clicked += () =>
            {
                later.Classes.Remove("done");
                InfraCountdown(later, ui, 3);
            };
        }

        if (page.TryGet<Button>("btn-nf", out var nfBtn) &&
            page.TryGet<TextElement>("infra-nf", out var nf) &&
            page.TryGet<TextElement>("infra-nf-count", out var nfCount))
        {
            int fired = 0;
            nfBtn.Clicked += () =>
            {
                nf.TextContent = "已点击（本帧受理）→ 等待下一帧…";
                ui.CallNextFrame(() =>
                {
                    if (nf.IsDisposed) return;
                    fired++;
                    nf.TextContent = "下一帧回调已触发 ✓（帧头 fire）";
                    nfCount.TextContent = fired + " 次";
                });
            };
        }

        if (page.TryGet<Dropdown>("infra-dd", out var dd) &&
            page.TryGet<TextElement>("dd-sel", out var ddSel) &&
            page.TryGet<TextElement>("dd-va", out var va) && page.TryGet<TextElement>("dd-sa", out var sa) &&
            page.TryGet<TextElement>("dd-vb", out var vb) && page.TryGet<TextElement>("dd-sb", out var sb) &&
            page.TryGet<TextElement>("dd-vc", out var vc) && page.TryGet<TextElement>("dd-sc", out var sc) &&
            page.TryGet<OptionItem>("opt-lang-a", out var oa) &&
            page.TryGet<OptionItem>("opt-lang-b", out var ob) &&
            page.TryGet<OptionItem>("opt-lang-c", out var oc))
        {
            void RefreshDd()
            {
                ddSel.TextContent = dd.SelectedValue ?? "(null)";
                va.TextContent = oa.Value; sa.TextContent = oa.Selected ? "true" : "false";
                vb.TextContent = ob.Value; sb.TextContent = ob.Selected ? "true" : "false";
                vc.TextContent = oc.Value; sc.TextContent = oc.Selected ? "true" : "false";
            }
            RefreshDd();
            dd.SelectionChanged += _ => RefreshDd();
        }

        if (page.TryGet<TabList>("infra-tabs", out var tabs) &&
            page.TryGet<Tab>("itab-1", out var t1) && page.TryGet<Tab>("itab-2", out var t2) &&
            page.TryGet<Tab>("itab-3", out var t3) &&
            page.TryGet<TextElement>("tab-r1", out var r1) &&
            page.TryGet<TextElement>("tab-r2", out var r2) &&
            page.TryGet<TextElement>("tab-r3", out var r3))
        {
            void RefreshTabs()
            {
                r1.TextContent = t1.Selected ? "true" : "false";
                r2.TextContent = t2.Selected ? "true" : "false";
                r3.TextContent = t3.Selected ? "true" : "false";
            }
            RefreshTabs();
            tabs.SelectionChanged += _ => RefreshTabs();
        }

        if (page.TryGet<ListView>("infra-mt-list", out var mt) &&
            page.TryGet<TextElement>("infra-mt-status", out var mtStatus))
        {
            UITemplate rowNormal = mt.GetTemplate("row-tpl");
            UITemplate rowAccent = mt.GetTemplate("row-tpl-accent");
            System.Func<int, UITemplate> alternating = i => (i % 3 == 2) ? rowAccent : rowNormal;
            bool allAccent = false;
            mt.TemplateSelector = alternating;
            mt.BindItem = (item, i) =>
            {
                var spans = item.Query<TextElement>();
                if (spans.Count >= 2)
                {
                    spans[0].TextContent = string.Format("#{0:00}", i);
                    spans[1].TextContent = (i % 3 == 2) ? "强调行（蓝图切换）" : "普通行";
                }
            };
            mt.ItemCount = 30;
            if (page.TryGet<Button>("btn-mt-insert", out var mtInsert))
                mtInsert.Clicked += () =>
                {
                    mt.NotifyInserted(0, 3);
                    mtStatus.TextContent = "已插 3 @0 · 共 " + mt.ItemCount + " 项 · 模板按新 index 重排";
                };
            if (page.TryGet<Button>("btn-mt-remove", out var mtRemove))
                mtRemove.Clicked += () =>
                {
                    if (mt.ItemCount < 6) { mtStatus.TextContent = "项数不足，先插几批再删"; return; }
                    mt.NotifyRemoved(0, 3);
                    mtStatus.TextContent = "已删 [0,3) · 共 " + mt.ItemCount + " 项";
                };
            if (page.TryGet<Button>("btn-mt-allaccent", out var mtAll))
                mtAll.Clicked += () =>
                {
                    allAccent = !allAccent;
                    mt.TemplateSelector = allAccent ? (System.Func<int, UITemplate>)(_ => rowAccent) : alternating;
                    mtStatus.TextContent = (allAccent ? "全强调蓝图 ✓（换 selector 重物化）" : "恢复交替分派 ✓") + " · 共 " + mt.ItemCount + " 项";
                };
            if (page.TryGet<Button>("btn-mt-nullsel", out var mtNull))
                mtNull.Clicked += () =>
                {
                    // 选择器只对现有行求值，探测索引必须落在当前列表内。
                    if (mt.ItemCount == 0) { mtStatus.TextContent = "共 0 项——无 index 可探"; return; }
                    int probe = System.Math.Min(5, mt.ItemCount - 1);
                    var prev = mt.TemplateSelector;
                    try
                    {
                        mt.TemplateSelector = i => (i == probe) ? null : rowNormal;
                        mtStatus.TextContent = "未抛（✗ 严格派失效）";
                    }
                    catch (UIContractException)
                    {
                        mtStatus.TextContent = "null @" + probe + " 抛 UIContractException ✓ · 已恢复原状 · " + mt.ItemCount + " 项不变";
                    }
                    finally
                    {
                        mt.TemplateSelector = prev;
                    }
                };
        }

        if (page.TryGet<Container>("infra-ul-stage", out var ulStage) &&
            page.TryGet<TextElement>("infra-ul-status", out var ulStatus))
        {
            UIPackage copyPkg = null;
            const string CopyName = "infra-copy";
            Container InstantiateMiniWindow()
            {
                var win = copyPkg.Instantiate("api-infra");
                win.Style.Width = Length.Px(420);
                win.Style.Height = Length.Px(88);
                win.Style.OverflowX = Overflow.Clip;
                win.Style.OverflowY = Overflow.Clip;
                // 微缩窗只露出顶栏。隐藏正文可省去这棵子树的布局开销。
                foreach (var c in win.Query<Container>())
                {
                    if (c.Classes.Contains("body")) { c.Style.Display = DisplayMode.None; break; }
                }
                ulStage.AddChild(win);
                return win;
            }
            if (page.TryGet<Button>("btn-ul-load", out var ulLoad))
                ulLoad.Clicked += () =>
                {
                    try
                    {
                        if (copyPkg == null)
                            copyPkg = ui.LoadPackage(CopyName, _readPackageBytes("showcase"));
                        InstantiateMiniWindow();
                        ulStatus.TextContent = "已实例化（api-infra 微缩窗 · 舞台上 " + ulStage.ChildCount + " 个存活）";
                    }
                    catch (System.Exception ex)
                    {
                        ulStatus.TextContent = "Load/Instantiate 异常：" + ex.GetType().Name;
                    }
                };
            if (page.TryGet<Button>("btn-ul-unload", out var ulUnload))
                ulUnload.Clicked += () =>
                {
                    if (copyPkg == null) { ulStatus.TextContent = "副本未加载"; return; }
                    try
                    {
                        ui.UnloadPackage(CopyName);
                        bool staleThrew = false;
                        try { copyPkg.Instantiate("api-infra"); }
                        catch (UIPackageException) { staleThrew = true; }
                        ulStatus.TextContent = "模板已卸载 · 旧句柄 Instantiate 抛 = " + (staleThrew ? "✓" : "✗")
                            + " · 微缩窗独立存活 = " + (ulStage.ChildCount > 0 ? "✓" : "✗");
                        copyPkg = null;
                    }
                    catch (System.Exception ex)
                    {
                        ulStatus.TextContent = "Unload 异常：" + ex.GetType().Name;
                    }
                };
        }
    }

    void InfraCountdown(TextElement label, UIContext ui, int n)
    {
        if (label.IsDisposed) return;
        if (n == 0)
        {
            label.TextContent = "完成 ✓";
            label.Classes.Add("done");
            return;
        }
        label.TextContent = n.ToString();
        ui.CallLater(1f, () => InfraCountdown(label, ui, n - 1));
    }

    void ReplayCurrentPage()
    {
        _page?.RestartAnimations();
    }

    void TeardownComponentLabPage()
    {
        LifecycleWidget.OnLifecycleChanged -= RefreshComponentLabReadouts;
        _clPartReg?.Dispose();
        _clPartReg = null;
    }
    IDisposable _clPartReg;

    void RefreshComponentLabReadouts()
    {
        if (_page == null) return;
        if (_page.TryGet<TextElement>("cl-conn", out var conn))
            conn.TextContent = LifecycleWidget.Connected.ToString();
        if (_page.TryGet<TextElement>("cl-disc", out var disc))
            disc.TextContent = LifecycleWidget.Disconnected.ToString();
    }

    void WireComponentLabPage(Container page)
    {
        var ui = page.Context;
        LifecycleWidget.OnLifecycleChanged += RefreshComponentLabReadouts;
        RefreshComponentLabReadouts();
        TextElement status = page.TryGet<TextElement>("cl-status", out var st) ? st : null;
        void Say(string s)
        {
            if (status != null) status.TextContent = s;
            Log($"[Showcase] comp: {s}");
        }

        if (page.TryGet<Container>("cl-stage", out var stage))
        {
            if (page.TryGet<Button>("cl-dup", out var dupBtn))
                dupBtn.Clicked += () =>
                {
                    try
                    {
                        ui.RegisterComponent("lifecycle-widget",
                            (c, id) => new LifecycleWidget(c, id));
                        Say("重复注册未拒?");
                    }
                    catch (UIContractException)
                    {
                        Say("重复注册→拒绝 ✓");
                    }
                };
            if (page.TryGet<Button>("cl-rt", out var rtBtn))
                rtBtn.Clicked += () =>
                {
                    _clPartReg?.Dispose();
                    // 使用与包内相同的选择器，后加入的规则才能以相同优先级覆盖标题色。
                    _clPartReg = ui.StyleSheet.Add(
                        ".lw-hot::part(title) { color: #e74c3c; }");
                    Say("已注入 ::part 红");
                };
            if (page.TryGet<ListView>("cl-list", out var lv))
            {
                // 设置 ItemCount 后模板会移出列表的查询作用域，须先取得模板句柄。
                UITemplate rowWidget = lv.GetTemplate("cl-row");
                UITemplate rowPlain = lv.GetTemplate("cl-row-plain");
                lv.ItemTemplate = rowWidget;
                lv.BindItem = (item, i) =>
                {
                    // 查询会创建 C# 组件实例，才能观察它的连接和断开回调。
                    var _ = item.Query<CustomElement>();
                };
                lv.ItemCount = 8;
                if (page.TryGet<Button>("cl-swap", out var swapBtn))
                {
                    ListView captured = lv;
                    swapBtn.Clicked += () =>
                    {
                        // 减少行数会回收行供复用。这里销毁列表，让示例中的组件真正断开。
                        captured.Dispose();
                        Say("列表已销毁（disc 跳增；重新进页复原）");
                    };
                }
            }
            if (page.TryGet<Button>("cl-pop", out var popBtn))
            {
                System.Collections.Generic.List<Container> added = new System.Collections.Generic.List<Container>();
                if (page.TryGet<Button>("cl-add", out var addBtn))
                    addBtn.Clicked += () =>
                    {
                        Container holder = _instantiate("showcase", "widget-holder");
                        if (holder == null) { Log("[Showcase] comp: widget-holder instantiate FAIL"); return; }
                        holder.RemoveFromParent();
                        stage.AddChild(holder);
                        added.Add(holder);
                        Log($"[Showcase] comp: +1 (conn={LifecycleWidget.Connected} disc={LifecycleWidget.Disconnected})");
                    };
                popBtn.Clicked += () =>
                {
                    if (added.Count == 0) { Say("没有动态组件可销毁（先点「再挂一个」）"); return; }
                    Container last = added[added.Count - 1];
                    added.RemoveAt(added.Count - 1);
                    last.Dispose();
                    Log($"[Showcase] comp: -1 (conn={LifecycleWidget.Connected} disc={LifecycleWidget.Disconnected})");
                };
            }
        }
    }

    void TeardownRuntimeCssPage()
    {
        foreach (var r in _rtRegs) r?.Dispose();
        _rtRegs.Clear();
    }

    void WireShapeMaskPage(Container page)
    {
        var ui = page.Context;
        var ss = ui.StyleSheet;
        if (page.TryGet<TextElement>("sm-status", out var status))
            status.TextContent = "待命";
        if (page.TryGet<TextElement>("sm-hit-c", out var hitC)
            && page.TryGet<TextElement>("sm-hit-x", out var hitX))
        {
            int c = 0, x = 0;
            if (page.TryGet<Button>("sm-center", out var centerBtn))
                centerBtn.Clicked += () => { c++; hitC.TextContent = c.ToString(); };
            if (page.TryGet<Button>("sm-corner", out var cornerBtn))
                cornerBtn.Clicked += () => { x++; hitX.TextContent = x.ToString(); };
        }
        if (page.TryGet<Button>("sm-rt", out var rtBtn))
            rtBtn.Clicked += () =>
            {
                foreach (var r in _rtRegs) r?.Dispose();
                _rtRegs.Clear();
                _rtRegs.Add(ss.Add(".sm-rt-img { clip-path: circle(50%); }"));
                if (status != null) status.TextContent = "已注入圆";
            };
        if (page.TryGet<Button>("sm-rt-off", out var offBtn))
            offBtn.Clicked += () =>
            {
                foreach (var r in _rtRegs) r?.Dispose();
                _rtRegs.Clear();
                if (status != null) status.TextContent = "已撤销";
            };
        if (page.TryGet<TextElement>("sm-rhit-c", out var rHitC)
            && page.TryGet<TextElement>("sm-rhit-x", out var rHitX))
        {
            int rc = 0, rx = 0;
            if (page.TryGet<Button>("sm-r-center", out var rCenterBtn))
                rCenterBtn.Clicked += () => { rc++; rHitC.TextContent = rc.ToString(); };
            if (page.TryGet<Button>("sm-r-corner", out var rCornerBtn))
                rCornerBtn.Clicked += () => { rx++; rHitX.TextContent = rx.ToString(); };
        }
        if (page.TryGet<Image>("sm-var-img", out var varImg))
        {
            bool round = false;
            if (page.TryGet<Button>("sm-var", out var varBtn))
                varBtn.Clicked += () =>
                {
                    round = !round;
                    varImg.Style.SetVar(
                        "--sm-mask",
                        round ? "circle(50%)" : "polygon(25% 0%, 75% 0%, 100% 50%, 75% 100%, 25% 100%, 0% 50%)");
                    if (status != null) status.TextContent = round ? "var·圆" : "var·六边";
                };
        }
    }

    void WireSwipePage(Container page)
    {
        var dots = new TextElement[4];
        for (int i = 0; i < 4; i++)
            page.TryGet<TextElement>($"sw-dot-{i}", out dots[i]);
        if (page.TryGet<TextElement>("sw-idx", out var idx)) idx.TextContent = "0";
        if (page.TryGet<TextElement>("sw-evcount", out var ev)) ev.TextContent = "0 / –";
        if (page.TryGet<Container>("sw-banner", out var banner))
        {
            int count = 0;
            banner.PageChanged += e =>
            {
                count++;
                if (ev != null) ev.TextContent = $"{count} / {e.PageIndex}";
                if (idx != null) idx.TextContent = e.PageIndex.ToString();
                for (int i = 0; i < 4; i++)
                    dots[i]?.Classes.Set("sw-dot-on", i == e.PageIndex);
            };
            if (page.TryGet<Button>("sw-fwd", out var fwd))
                fwd.Clicked += () => banner.ScrollToPage(banner.PageIndex + 1);
            if (page.TryGet<Button>("sw-back", out var back))
                back.Clicked += () => banner.ScrollToPage(banner.PageIndex - 1);
            if (page.TryGet<Button>("sw-end", out var end))
                end.Clicked += () => banner.ScrollToPage(3, ScrollBehavior.Instant);
            if (page.TryGet<Button>("sw-home", out var home))
                home.Clicked += () => banner.ScrollToPage(0, ScrollBehavior.Instant);
        }
    }

    void WireRuntimeCssPage(Container page)
    {
        var ui = page.Context;
        var ss = ui.StyleSheet;
        if (!page.TryGet<TextElement>("rt-status", out var status)) return;
        void Say(string s) { status.TextContent = s; Log($"[Showcase] rt-css: {s}"); }
        void DropRegs()
        {
            foreach (var r in _rtRegs) r?.Dispose();
            _rtRegs.Clear();
        }

        if (page.TryGet<Button>("rt-add", out var addBtn))
            addBtn.Clicked += () =>
            {
                DropRegs();
                _rtRegs.Add(ss.Add(".rt-target { background-color: #c0392b; border-color: #c0392b; }"));
                Say("已注入红");
            };
        if (page.TryGet<Button>("rt-dispose", out var disBtn))
            disBtn.Clicked += () =>
            {
                DropRegs();
                Say("已撤销");
            };
        if (page.TryGet<Button>("rt-later", out var laterBtn))
            laterBtn.Clicked += () =>
            {
                DropRegs();
                _rtRegs.Add(ss.Add(".rt-target { background-color: #2ecc71; border-color: #2ecc71; }"));
                _rtRegs.Add(ss.Add(".rt-target { background-color: #f39c12; border-color: #f39c12; }"));
                Say("后Add赢·橙");
            };
        if (page.TryGet<Button>("rt-clear", out var clearBtn))
            clearBtn.Clicked += () =>
            {
                DropRegs();
                ss.Clear();
                Say("已Clear");
            };
        if (page.TryGet<Button>("rt-bad", out var badBtn))
            badBtn.Clicked += () =>
            {
                try
                {
                    ss.Add("@keyframes fade { from { opacity: 0 } }");
                    Say("未抛异常?");
                }
                catch (UIStyleException ex)
                {
                    Say($"UIStyleException L{ex.Line}C{ex.Column}");
                }
            };
        if (page.TryGet<Container>("rt-page", out var rtPage))
        {
            if (page.TryGet<Button>("rt-theme", out var themeBtn))
                themeBtn.Clicked += () =>
                {
                    rtPage.Style.SetVar("--rt-accent", new YioColor(0.37f, 0.71f, 0.83f, 1f));
                    Say("主题·亮青");
                };
            if (page.TryGet<Button>("rt-untheme", out var unthemeBtn))
                unthemeBtn.Clicked += () =>
                {
                    rtPage.Style.RemoveVar("--rt-accent");
                    Say("已回落");
                };
            if (page.TryGet<Button>("rt-chain", out var chainBtn))
                chainBtn.Clicked += () =>
                {
                    rtPage.Style.SetVar("--rt-chain-b", new YioColor(0.75f, 0.22f, 0.17f, 1f));
                    Say("链·红");
                };
        }
        if (page.TryGet<Container>("rt-w-block", out var wBlock)
            && page.TryGet<Button>("rt-w", out var wBtn))
        {
            bool thick = false;
            wBtn.Clicked += () =>
            {
                if (thick) { wBlock.Style.RemoveVar("--rt-border-w"); Say("边框·回落3px"); }
                else { wBlock.Style.SetVar("--rt-border-w", Length.Px(10)); Say("边框·10px"); }
                thick = !thick;
            };
        }
        if (page.TryGet<Container>("rt-fade-block", out var fadeBlock)
            && page.TryGet<Button>("rt-fade", out var fadeBtn))
        {
            bool faded = false;
            fadeBtn.Clicked += () =>
            {
                if (faded) { fadeBlock.Style.RemoveVar("--rt-alpha"); Say("透明·回落1"); }
                else { fadeBlock.Style.SetVar("--rt-alpha", 0.25f); Say("透明·0.25"); }
                faded = !faded;
            };
        }
        if (page.TryGet<Container>("rt-fb-swatch", out var fbSwatch)
            && page.TryGet<Button>("rt-fb", out var fbBtn))
        {
            bool injected = false;
            fbBtn.Clicked += () =>
            {
                if (injected) { fbSwatch.Style.RemoveVar("--rt-fb"); Say("字符串·回落fallback紫"); }
                else { fbSwatch.Style.SetVar("--rt-fb", "#c0392b"); Say("字符串·红"); }
                injected = !injected;
            };
        }
    }

    /// <summary>设置页面的面板按块布局垂直排列，重新显示时需恢复为 Block。</summary>
    void WireSettingsTabs(Container page, string pageName)
    {
        if (pageName != "settings") return;
        var tabs = new System.Collections.Generic.List<(Button tab, Container panel)>();
        foreach (var (tabId, panelId) in SETTINGS_TABS)
        {
            if (page.TryGet<Button>(tabId, out var tab) && page.TryGet<Container>(panelId, out var panel))
                tabs.Add((tab, panel));
        }
        if (tabs.Count == 0) return;
        Container initial = null;
        foreach (var (_, panel) in tabs)
        {
            if (panel.Style.Display != DisplayMode.None) { initial = panel; break; }
        }
        var active = new Container[] { initial };
        foreach (var (tab, panel) in tabs)
        {
            Container target = panel;
            tab.Clicked += () =>
            {
                if (active[0] == target) return;
                if (active[0] != null) active[0].Style.Display = DisplayMode.None;
                target.Style.Display = DisplayMode.Block;
                active[0] = target;
            };
        }
    }

    // 分支行先放折叠箭头，再放标签。跳过 HTML 缩进产生的空白文本节点。
    static string OwnTreeLabel(TreeItem item)
    {
        for (int i = 0; i < item.ChildCount; i++)
        {
            if (item.GetChildAt(i) is not Container child) continue;
            if (child.ChildCount >= 2 && child.GetChildAt(1) is TextElement lbl)
                return lbl.TextContent;
            return child.TextContent;
        }
        return item.Level + " 级条目";
    }

    static int CountExpanded(Yio.Tree tree)
    {
        int CountBranch(Container n)
        {
            int total = 0;
            for (int i = 0; i < n.ChildCount; i++)
            {
                if (n.GetChildAt(i) is TreeItem ti && ti.IsBranch)
                {
                    if (ti.Expanded) total++;
                    total += CountBranch(ti);
                }
                else if (n.GetChildAt(i) is Container c) total += CountBranch(c);
            }
            return total;
        }
        return CountBranch(tree);
    }

    void WireControls(Container page, string pageName)
    {
        if (pageName == "tree")
        {
            if (page.TryGet<Yio.Tree>("inv-tree", out var tree)
                && page.TryGet<TextElement>("sel-readout", out var selRead)
                && page.TryGet<TextElement>("expand-readout", out var expRead))
            {
                System.Func<int> countExpanded = () => CountExpanded(tree);
                tree.SelectionChanged += e =>
                {
                    var item = e.SelectedItem;
                    selRead.TextContent = item != null ? OwnTreeLabel(item) : "（空）";
                    Log($"[Showcase] tree selection -> {selRead.TextContent}");
                };
                if (page.TryGet<Button>("btn-tree-expand-all", out var expBtn)) expBtn.Clicked += () => { tree.ExpandAll(); expRead.TextContent = countExpanded().ToString(); };
                if (page.TryGet<Button>("btn-tree-collapse-all", out var colBtn)) colBtn.Clicked += () => { tree.CollapseAll(); expRead.TextContent = countExpanded().ToString(); };
                // 批量展开或折叠不会触发逐项的 ExpandedChanged，按钮回调需自行刷新计数。
                foreach (var ti in tree.Query<TreeItem>())
                    ti.ExpandedChanged += _ => expRead.TextContent = countExpanded().ToString();
                selRead.TextContent = tree.SelectedItem != null ? OwnTreeLabel(tree.SelectedItem) : "（空）";
                expRead.TextContent = countExpanded().ToString();
            }
        }
        if (pageName == "runtime-css")
        {
            WireRuntimeCssPage(page);
        }
        if (pageName == "component-lab")
        {
            WireComponentLabPage(page);
        }
        if (pageName == "shape-mask")
        {
            WireShapeMaskPage(page);
        }
        if (pageName == "swipe")
        {
            WireSwipePage(page);
        }
        if (pageName == "lab")
        {
            if (page.TryGet<Button>("zi-btn", out var ziBtn)
                && page.TryGet<Container>("zi-b", out var ziB))
            {
                ziBtn.Clicked += () =>
                {
                    bool raised = ziB.Style.ZIndex > 0;
                    ziB.Style.ZIndex = raised ? 0 : 4;
                    Log($"[Showcase] lab #14 B z-index -> {ziB.Style.ZIndex}");
                };
            }
            if (page.TryGet<Container>("lp-target", out var lpTarget)
                && page.TryGet<TextElement>("lp-read", out var lpRead))
            {
                lpTarget.On<LongPressEvent>(e =>
                {
                    lpTarget.CancelClick(e.TouchId);
                    lpRead.TextContent = "长按触发 @" + (int)e.Position.X + "," + (int)e.Position.Y + "（click 已取消）";
                });
                lpTarget.On<ClickEvent>(e => { lpRead.TextContent = "click 触发（短按）"; });
            }
            if (page.TryGet<Container>("cap-target", out var capTarget)
                && page.TryGet<TextElement>("cap-read", out var capRead))
            {
                capTarget.On<PointerDownEvent>(e =>
                {
                    // 鼠标的 TouchId 为 -1，触屏使用触点编号。
                    capTarget.SetPointerCapture(e.TouchId);
                    capRead.TextContent = "down（已 capture，touchId=" + e.TouchId + "）";
                });
                capTarget.On<PointerMoveEvent>(e =>
                {
                    capRead.TextContent = "move " + (int)e.Position.X + "," + (int)e.Position.Y;
                });
                capTarget.On<PointerUpEvent>(e => { capRead.TextContent = "up（capture 已自动释放）"; });
            }
            if (page.TryGet<Button>("tw-btn", out var twBtn)
                && page.TryGet<Container>("tw-target", out var twTarget)
                && page.TryGet<TextElement>("tw-read", out var twRead))
            {
                twBtn.Clicked += () =>
                {
                    twRead.TextContent = "tween 播放中（2 轮 yoyo）…";
                    twTarget.Tween(TweenChannel.Transform)
                        .From(0f, 0f, 1f, 1f, 0f)
                        .To(176f, 0f, 1f, 1f, 0f)
                        .Duration(0.5f)
                        .EaseBezier(0.25f, 0.1f, 0.25f, 1f)
                        .Repeat(1, yoyo: true)
                        .OnComplete(_ => twRead.TextContent = "tween 完成（OnComplete 触发）")
                        .Start();
                };
            }
            if (page.TryGet<Button>("dyn-btn", out var dynBtn)
                && page.TryGet<Button>("dyn-sel-btn", out var dynSelBtn)
                && page.TryGet<Container>("dyn-list", out var dynList)
                && page.TryGet<TextElement>("dyn-read", out var dynRead))
            {
                var cards = new System.Collections.Generic.List<Container>();
                string[] names = { "哨塔", "兵营", "金矿" };
                int[] levels = { 3, 7, 12 };
                dynBtn.Clicked += () =>
                {
                    foreach (var c in cards) c.Dispose();
                    cards.Clear();
                    var tpl = page.GetTemplate("dyn-card");
                    for (int i = 0; i < names.Length; i++)
                    {
                        var card = tpl.Instantiate();
                        card.Get<TextElement>("dyn-name").TextContent = names[i];
                        card.Get<TextElement>("dyn-count").TextContent = "LV." + levels[i];
                        dynList.AddChild(card);
                        cards.Add(card);
                    }
                    dynRead.TextContent = "已实例化 " + cards.Count + " 节点（Query 注入完成）";
                };
                dynSelBtn.Clicked += () =>
                {
                    if (cards.Count < 2) { dynRead.TextContent = "先点「实例化 3 节点」"; return; }
                    var card = cards[1];
                    card.Classes.Toggle("dyn-selected");
                    var bg = card.Computed.Background;
                    string bgHex = bg.HasValue
                        ? string.Format("#{0:X2}{1:X2}{2:X2}",
                            (int)(bg.Value.R * 255f), (int)(bg.Value.G * 255f), (int)(bg.Value.B * 255f))
                        : "null";
                    dynRead.TextContent = "dyn-selected=" + card.Classes.Contains("dyn-selected")
                        + " computed bg=" + bgHex;
                };
            }
            if (page.TryGet<Link>("link-shop", out var linkShop)
                && page.TryGet<Link>("link-bag", out var linkBag)
                && page.TryGet<Link>("link-quest", out var linkQuest)
                && page.TryGet<Link>("link-custom", out var linkCustom)
                && page.TryGet<TextElement>("link-readout", out var linkRead))
            {
                linkShop.Clicked += () => { linkRead.TextContent = linkShop.Href; Log("[Showcase] link -> " + linkShop.Href); };
                linkBag.Clicked += () => { linkRead.TextContent = linkBag.Href; };
                linkQuest.Clicked += () => { linkRead.TextContent = linkQuest.Href; };
                linkCustom.Clicked += () => { linkRead.TextContent = linkCustom.Href; };
            }
            if (page.TryGet<Container>("drag-a", out var dragA)
                && page.TryGet<TextElement>("drag-a-read", out var dragARead))
            {
                int starts = 0; float ax = 0f, ay = 0f;
                dragA.On<DragStartEvent>(_ => { starts++; });
                dragA.On<DragMoveEvent>(e =>
                {
                    ax += e.DeltaX; ay += e.DeltaY;
                    dragA.Transform.Position = new YioVector2(ax, ay);
                    dragARead.TextContent = "拖拽 " + starts + " 次 · 累计 " + (int)ax + "," + (int)ay;
                });
            }
            if (page.TryGet<Container>("drag-b", out var dragB)
                && page.TryGet<Button>("drag-b-btn", out var dragBBtn)
                && page.TryGet<TextElement>("drag-b-read", out var dragBRead))
            {
                float bx = 0f, by = 0f;
                dragBBtn.Clicked += () =>
                {
                    dragB.Draggable = !dragB.Draggable;
                    dragBBtn.TextContent = dragB.Draggable ? "关闭拖拽" : "开启拖拽";
                    dragBRead.TextContent = dragB.Draggable ? "已开启（现在能拖）" : "已关闭";
                };
                dragB.On<DragMoveEvent>(e =>
                {
                    bx += e.DeltaX; by += e.DeltaY;
                    dragB.Transform.Position = new YioVector2(bx, by);
                    dragBRead.TextContent = "拖动中 · 累计 " + (int)bx + "," + (int)by;
                });
            }
            if (page.TryGet<Container>("drag-c", out var dragC)
                && page.TryGet<TextElement>("drag-c-read", out var dragCRead))
            {
                dragC.On<DragStartEvent>(_ => { dragCRead.TextContent = "!! 不应触发"; });
            }
            if (page.TryGet<TabList>("mtab-manual", out var mTabs)
                && page.TryGet<Tab>("mt-m1", out var m1)
                && page.TryGet<Tab>("mt-m2", out var m2)
                && page.TryGet<Tab>("mt-m3", out var m3)
                && page.TryGet<TextElement>("mtab-manual-read", out var mRead))
            {
                string mFocus = "—";
                string ManualSel() => m1.Selected ? "甲" : m2.Selected ? "乙" : m3.Selected ? "丙" : "—";
                void RefreshManual() { mRead.TextContent = "焦点 " + mFocus + " / 选中 " + ManualSel(); }
                m1.On<FocusEvent>(_ => { mFocus = "甲"; RefreshManual(); });
                m2.On<FocusEvent>(_ => { mFocus = "乙"; RefreshManual(); });
                m3.On<FocusEvent>(_ => { mFocus = "丙"; RefreshManual(); });
                mTabs.SelectionChanged += _ => RefreshManual();
                RefreshManual();
            }
            if (page.TryGet<TabList>("mtab-auto", out var aTabs)
                && page.TryGet<Tab>("mt-a1", out var a1)
                && page.TryGet<Tab>("mt-a2", out var a2)
                && page.TryGet<Tab>("mt-a3", out var a3)
                && page.TryGet<TextElement>("mtab-auto-read", out var aRead))
            {
                string aFocus = "—";
                string AutoSel() => a1.Selected ? "A" : a2.Selected ? "B" : a3.Selected ? "C" : "—";
                void RefreshAuto() { aRead.TextContent = "焦点 " + aFocus + " / 选中 " + AutoSel(); }
                a1.On<FocusEvent>(_ => { aFocus = "A"; RefreshAuto(); });
                a2.On<FocusEvent>(_ => { aFocus = "B"; RefreshAuto(); });
                a3.On<FocusEvent>(_ => { aFocus = "C"; RefreshAuto(); });
                aTabs.SelectionChanged += _ => RefreshAuto();
                RefreshAuto();
            }
            if (page.TryGet<TextField>("kr-input", out var krInput)
                && page.TryGet<Button>("kr-fill", out var krFill)
                && page.TryGet<TextElement>("kr-count", out var krCount))
            {
                int deletes = 0; string last = krInput.Value;
                krInput.ValueChanged += _ =>
                {
                    if (krInput.Value.Length < last.Length)
                    {
                        deletes++;
                        krCount.TextContent = "删除计数 " + deletes;
                    }
                    last = krInput.Value;
                };
                krFill.Clicked += () =>
                {
                    krInput.Value = "abcdefghijk l";
                    last = krInput.Value;
                    deletes = 0;
                    krCount.TextContent = "删除计数 0";
                };
            }
        }
        if (pageName == "settings")
        {
            if (page.TryGet<Slider>("vol-master", out var vol)
                && page.TryGet<TextElement>("vol-master-val", out var volVal))
            {
                vol.ValueChanged += e => volVal.TextContent = ((int)Math.Round(e.NewValue)).ToString();
            }
            if (page.TryGet<Toggle>("gfx-fullscreen", out var fs))
                fs.CheckedChanged += e => Log($"[Showcase] fullscreen = {e.NewValue}");
            if (page.TryGet<Dropdown>("gfx-res", out var res))
                res.SelectionChanged += e => Log($"[Showcase] gfx-res selected index = {e.NewIndex}");
            if (page.TryGet<NumberField>("snd-voices", out var voices))
                voices.ValueChanged += e => Log($"[Showcase] snd-voices = {e.NewValue}");
            if (page.TryGet<TextField>("key-custom", out var keyCustom))
                keyCustom.Submitted += v => Log($"[Showcase] key-custom submitted: \"{v}\"");
        }

        if (pageName == "character")
        {
            ProgressBar exp = null;
            TextElement expVal = null;
            if (page.TryGet<ProgressBar>("stat-exp", out var expDirect))
            {
                exp = expDirect;
                page.TryGet<TextElement>("stat-exp-val", out expVal);
            }
            else if (page.TryGet<CustomElement>("exp-bar", out var expBar))
            {
                expBar.TryGet<ProgressBar>("stat-exp", out exp);
                expBar.TryGet<TextElement>("stat-exp-val", out expVal);
            }
            if (page.TryGet<Button>("btn-train", out var train) && exp != null && expVal != null)
            {
                train.Clicked += () =>
                {
                    exp.Value = Math.Min(exp.Value + 10f, exp.Max);
                    expVal.TextContent = $"{(int)Math.Round(exp.Value)}%";
                };
            }

            ProgressBar lvl = null;
            TextElement lvlVal = null;
            if (page.TryGet<CustomElement>("min-bar2", out var lvlBar))
            {
                lvlBar.TryGet<ProgressBar>("stat-min", out lvl);
                lvlBar.TryGet<TextElement>("stat-min-val", out lvlVal);
            }
            if (page.TryGet<Button>("btn-rage", out var minBtn) && lvl != null && lvlVal != null)
            {
                minBtn.Clicked += () =>
                {
                    lvl.Min = 0f;
                    lvlVal.TextContent = $"{(int)Math.Round(lvl.Value)}/{(int)Math.Round(lvl.Max)} 起点0";
                };
            }
        }

        if (pageName == "form")
        {
            if (page.TryGet<TextField>("char-name", out var name))
            {
                name.ValueChanged += e => Log($"[Showcase] char-name: \"{e.NewValue}\"");
                name.Submitted += v => Log($"[Showcase] char-name submitted: \"{v}\"");
            }
            if (page.TryGet<TextField>("char-pass", out var pass))
                pass.ValueChanged += e => Log($"[Showcase] char-pass changed (len={(e.NewValue?.Length ?? 0)})");
            if (page.TryGet<TextField>("char-search", out var search))
                search.ValueChanged += e => Log($"[Showcase] char-search: \"{e.NewValue}\"");
            if (page.TryGet<Dropdown>("char-class", out var cls))
                cls.SelectionChanged += e => Log($"[Showcase] char-class selected index = {e.NewIndex}");
            string[] attrSliders = { "attr-str", "attr-agi", "attr-int" };
            foreach (string sid in attrSliders)
            {
                if (page.TryGet<Slider>(sid, out var attr)
                    && page.TryGet<TextElement>(sid + "-val", out var attrVal))
                {
                    Slider s = attr;
                    TextElement v = attrVal;
                    s.ValueChanged += e => v.TextContent = ((int)Math.Round(e.NewValue)).ToString();
                }
            }
            if (page.TryGet<TextArea>("char-bio", out var bio))
                bio.ValueChanged += e => Log($"[Showcase] char-bio changed (len={(e.NewValue?.Length ?? 0)})");
        }
    }

    /// <summary>列表复用行节点。点击事件只绑定一次，在点击时读取该行当前的 Index。</summary>
    void WireListViews(Container page, string pageName)
    {
        if (pageName == "inventory" && page.TryGet<ListView>("inv-list", out var invList))
        {
            string[] icons = { "item-potion", "item-chest", "item-gem", "item-scroll", "item-staff", "item-wand" };
            string[] names = { "治疗药水", "精铁宝箱", "潮汐宝石", "航海卷轴", "守望法杖", "月影魔杖" };
            int selected = 1;
            var known = new System.Collections.Generic.HashSet<ListItem>();
            invList.BindItem = (item, i) =>
            {
                item.Classes.Set("selected", i==selected);
                if (known.Add(item)) item.On<ClickEvent>(e => {
                    selected=item.Index;
                    foreach(var row in known) row.Classes.Set("selected",row.Index==selected);
                    page.Get<TextElement>("inv-name").TextContent=names[selected%names.Length];
                    page.Get<Image>("inv-icon").Src="res/icons/"+icons[selected%icons.Length]+".png";
                });
                var dur = item.Query<ProgressBar>();
                if (dur.Count > 0) dur[0].Value = (i * 7) % 100;
                var spans = item.Query<TextElement>();
                if (spans.Count > 0) spans[0].TextContent = "x" + ((i * 13) % 99 + 1);
                var img = item.Query<Image>();
                if (img.Count > 0) img[0].Src = "res/icons/" + icons[i % icons.Length] + ".png";
            };
            invList.ItemCount = 120;
        }

        if (pageName == "mail" && page.TryGet<ListView>("mail-list", out var mailList))
        {
            string[] senders = { "系统奖励", "竞技场", "公会战报", "好友留言", "商会通知", "赛季手册" };
            string[] subjects =
            {
                "每日登录奖励已发放", "本赛季排名结算完毕", "公会贡献度更新",
                "你的基地被探访了", "本周交易汇总已生成", "新赛季手册已解锁",
                "限时活动即将开启", "背包已满请及时清理"
            };
            var attached = new System.Collections.Generic.HashSet<ListItem>();
            page.Get<Button>("mail-send").Clicked+=()=>{
                var reply=page.Get<TextArea>("mail-reply");
                if(!string.IsNullOrWhiteSpace(reply.Value)){
                    page.Get<TextElement>("mail-status").TextContent="已发送："+reply.Value;
                    reply.Value="";
                }
            };
            mailList.BindItem = (item, i) =>
            {
                if(attached.Add(item)) item.On<ClickEvent>(e=>page.Get<TextElement>("mail-subject").TextContent=subjects[item.Index%subjects.Length]);
                var spans = item.Query<TextElement>();
                if (spans.Count >= 2)
                {
                    spans[0].TextContent = senders[i % senders.Length];
                    spans[1].TextContent = subjects[i % subjects.Length];
                }
            };
            mailList.ItemCount = 100;
        }
    }
}

public class LifecycleWidget : CustomElement
{
    public static int Connected;
    public static int Disconnected;
    public static event Action OnLifecycleChanged;

    public LifecycleWidget(UIContext ctx, ulong id) : base(ctx, id) { }

    protected override void OnConnected()
    {
        Connected++;
        OnLifecycleChanged?.Invoke();
    }

    protected override void OnDisconnected()
    {
        Disconnected++;
        OnLifecycleChanged?.Invoke();
    }
}
