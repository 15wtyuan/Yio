using System;
using System.Collections.Generic;
using System.Linq;
using Yio;

var stageHost = new MockStageHost();
var ctx = new UIContext(stageHost);
var otherCtx = new UIContext(new MockStageHost());

// 1. Custom component registration & lifecycle
int connected = 0, disconnected = 0;
ctx.RegisterComponent("item-card", (c, id) => new CardWidget(c, id, () => connected++, () => disconnected++));
try { ctx.RegisterComponent("item-card", (c, id) => new CustomElement(c, id)); throw new Exception("Duplicate registration allowed"); }
catch (UIContractException) { }

// 2. Scoped lookup, identity, tree manipulation & cross-context guard
var page = new Container(ctx, 1);
var owner = new MockElement(page, NodeKind.Container);
var button = new Button(ctx, 2);
var target = new MockElement(button, NodeKind.Button) { NodeId = "button" };
var label = new TextElement(ctx, 3);
var labelEl = new MockElement(label, NodeKind.TextElement) { NodeId = "label" };
var card = (CardWidget)NodeFactory.CreateTyped(ctx, 4, NodeKind.CustomElement, "item-card");
var cardEl = new MockElement(card, NodeKind.CustomElement) { NodeId = "card", CustomTagValue = "item-card" };
card.FireConnected();

page.AddChild(button);
page.InsertChild(label, 0);
if (page.ChildCount != 2 || !ReferenceEquals(page.GetChildAt(0), label) || page.GetChildIndex(button) != 1)
    throw new Exception("Tree insert/index mismatch");
page.SetChildIndex(button, 0);
if (!ReferenceEquals(page.GetChildAt(0), button) || !ReferenceEquals(button.Parent, page))
    throw new Exception("SetChildIndex/Parent mismatch");
page.SwapChildrenAt(0, 1);
if (!ReferenceEquals(page.GetChildAt(0), label) || !ReferenceEquals(page.GetChildAt(1), button))
    throw new Exception("SwapChildrenAt mismatch");
page.AddChild(card);

var foreign = new Container(otherCtx, 99);
_ = new MockElement(foreign, NodeKind.Container);
try { page.AddChild(foreign); throw new Exception("Cross-context AddChild allowed"); }
catch (ArgumentException) { }

if (!ReferenceEquals(page.Get<Button>("button"), button) || page.TryGet<TextElement>("button", out _))
    throw new Exception("Scoped lookup lost type or identity");
if (page.Query<Button>()[0] != button || page.Query("button")[0].Id != "button" || page.Query<Image>().Count != 0)
    throw new Exception("Scoped queries lost identity or type");
if (connected != 1 || card.Tag != "item-card")
    throw new Exception("CustomElement connect/tag mismatch");

// 3. Inline styles, validation errors, variables & geometry
button.Style.Width = Length.Px(80);
button.Style.Padding = new Thickness(1, 2, 3, 4);
if (button.Style.Width.Value != 80 || owner.InlineWrites.Count != 0 || target.InlineWrites["width"] != "80px")
    throw new Exception("Inline style write mismatch");
try { button.Style.Gap = Length.Pct(25); throw new Exception("Invalid gap accepted"); }
catch (ArgumentException ex) when (ex.ParamName == "gap") { }
button.Style.Width = Length.Unset();
if (button.Style.Width.Unit != LengthUnit.Unset || target.InlineWrites.ContainsKey("width"))
    throw new Exception("Inline style unset mismatch");

button.Style.SetVar("--accent", new YioColor(1f, 0f, 0f, 1f));
if (target.Vars["--accent"] != "#FF0000FF") throw new Exception("SetVar color mismatch");
try { button.Style.SetVar("accent", "red"); throw new Exception("Invalid var accepted"); }
catch (UIContractException) { }
button.Style.RemoveVar("--accent");
if (target.Vars.ContainsKey("--accent")) throw new Exception("RemoveVar mismatch");

var pt = button.Geometry.LocalToGlobal(new YioVector2(2, 3));
var back = button.Geometry.GlobalToLocal(pt);
if (Math.Abs(pt.X - 12) > 0.001f || Math.Abs(back.X - 2) > 0.001f)
    throw new Exception("Geometry transform mismatch");

// 4. Click deduplication & routed events (capture, stopPropagation, stopImmediatePropagation, once)
int count = 0;
void Click() => count++;
button.Clicked += Click;
button.Clicked += Click;
target.Click();
button.Clicked -= Click;
button.Clicked -= Click;
target.Click();
if (count != 1 || target.ClickSubscriptions != 1) throw new Exception("Duplicate subscription or missed removal");

var order = new List<string>();
using (page.On<ClickEvent>(e => { order.Add("cap-stop"); e.StopPropagation(); }, useCapture: true))
using (button.On<ClickEvent>(e => order.Add("target")))
{
    MockElement.Route(page, button, "click");
}
if (string.Join(",", order) != "cap-stop") throw new Exception("Capture StopPropagation failed: " + string.Join(",", order));

order.Clear();
int onceCalls = 0;
button.On<ClickEvent>(_ =>
{
    onceCalls++;
    if (onceCalls == 1) MockElement.Route(page, button, "click");
}, once: true);
MockElement.Route(page, button, "click");
if (onceCalls != 1) throw new Exception("Once re-entrancy failed: " + onceCalls);

order.Clear();
using (button.On<ClickEvent>(e => { order.Add("first"); e.StopImmediatePropagation(); }))
using (button.On<ClickEvent>(_ => order.Add("second")))
{
    MockElement.Route(page, button, "click");
}
if (string.Join(",", order) != "first") throw new Exception("StopImmediatePropagation failed");

// 5. Classes, controls, ListView, animations, tweens & StyleSheet
button.Classes.Toggle("wide");
button.Classes.Replace("wide", "tall");
if (button.Classes.Contains("wide") || !button.Classes.Contains("tall")) throw new Exception("Class replacement");

var field = new TextField(ctx, 5);
var fieldEl = new MockElement(field, NodeKind.TextField);
field.Value = "hi";
try { field.MaxLength = -1; throw new Exception("Negative MaxLength accepted"); }
catch (ArgumentOutOfRangeException) { }
string submitted = null;
field.Submitted += v => submitted = v;
MockElement.Route(field, field, "submitted", textValue: "hi!");
if (submitted != "hi!") throw new Exception("TextField.Submitted mismatch");

var list = new ListView(ctx, 6);
var listEl = new MockElement(list, NodeKind.ListView);
var tpl = new UITemplate(ctx, new MockTemplate("row", 42));
list.ItemTemplate = tpl;
int boundCount = 0;
list.BindItem = (row, idx) => { boundCount++; if (row.Index != idx) throw new Exception("Row index mismatch"); };
list.ItemCount = 3;
if (list.ItemCount != 3 || boundCount != 3) throw new Exception("ListView ItemCount/BindItem mismatch");
try { _ = list.Children; throw new Exception("ListView.Children allowed"); }
catch (UIContractException) { }
try { list.ScrollToItem(9); throw new Exception("Out-of-range ScrollToItem allowed"); }
catch (UIContractException) { }

try { button.Tween(TweenChannel.Width).FromPx(10).ToPct(50).Start(); throw new Exception("Mixed domain tween allowed"); }
catch (UIContractException) { }
try { button.Tween(TweenChannel.Opacity).EaseBezier(-0.1f, 0, 1, 1).Start(); throw new Exception("Invalid bezier allowed"); }
catch (UIContractException) { }
var anim = button.Play("fade", 0.5f);
if (!anim.IsPlaying || anim.Name != "fade") throw new Exception("AnimationHandle mismatch");
anim.Stop();
if (anim.IsPlaying) throw new Exception("AnimationHandle.Stop failed");

using (var reg = ctx.StyleSheet.Add(".ok { opacity: 0.5; }"))
{
    if (stageHost.Rules.Count != 1) throw new Exception("StyleSheet.Add failed");
}
if (stageHost.Rules.Count != 0) throw new Exception("StyleSheet dispose failed");

// 6. Retirement & disposed access
button.Clicked += Click;
page.Dispose();
page.Dispose();
target.Click();
if (!page.IsDisposed || !button.IsDisposed || !card.IsDisposed || disconnected != 1 || count != 1)
    throw new Exception("Retired callback or disconnect mismatch");
try { page.Get<Button>("button"); }
catch (ObjectDisposedException) { Console.WriteLine("YIO_PAGE_BINDINGS_OK"); return; }
throw new Exception("Disposed page allowed lookup");

sealed class CardWidget(UIContext ctx, ulong id, Action onConn, Action onDisc) : CustomElement(ctx, id)
{
    protected override void OnConnected() => onConn();
    protected override void OnDisconnected() => onDisc();
}

sealed class MockStageHost : IStageHost
{
    public bool IsDisposed { get; private set; }
    public Container Root => null;
    public Node FocusedNode => null;
    public bool IsPointerOnUI => false;
    public readonly List<string> Rules = new();
    public IDisposable AddStyleSheet(string css) { Rules.Add(css); return new EventRegistration(() => Rules.Remove(css)); }
    public void ClearStyleSheet() => Rules.Clear();
    public TextMetrics MeasureText(string text, string fontFamily, float sizePx, float maxWidth) => new(text.Length * sizePx, sizePx, 1);
    public void LoadPackage(string name, byte[] bytes) { }
    public void UnloadPackage(string name) { }
    public bool HasPackageTemplate(string package, string path) => false;
    public Container InstantiatePackage(string package, string path) => null;
    public Node CreateNode(string tag, bool absolutePanel) => null;
    public Node Pick(YioVector2 globalPoint) => null;
    public void CallLater(float seconds, Action cb) => cb();
    public void CallNextFrame(Action cb) => cb();
    public void CallAfterLayout(Action cb) => cb();
    public void PumpRemovedNodes() { }
    public void Dispose() => IsDisposed = true;
}

sealed class MockTemplate(string name, ulong source) : ITemplateHandle
{
    public string Name => name;
    public bool IsSceneSubtree => true;
    public ulong SourceHandle => source;
    public Container Instantiate() => null;
}

sealed class MockAnimation(string name) : IAnimationHandle
{
    public string Name => name;
    public bool IsPlaying { get; private set; } = true;
    public float Time { get; set; }
    public void Pause() => IsPlaying = false;
    public void Resume() => IsPlaying = true;
    public void Stop() => IsPlaying = false;
    public void OnStart(Action cb) => cb();
    public void OnEnd(Action cb) { }
    public void OnKey(float pct, Action cb) { }
    public void OnHook(string hook, Action cb) { }
}

sealed class MockElement : IPageElement
{
    readonly Node node;
    readonly NodeKind kind;
    readonly List<Node> children = new();
    readonly HashSet<string> classes = new();
    readonly List<(string sig, Action<RouteEventPayload> cb, bool capture, bool once)> routes = new();
    Action clicked;
    Action<ListItem, int> bindItem;

    public string NodeId = "";
    public string CustomTagValue = "";
    public int ClickSubscriptions;
    public readonly Dictionary<string, string> InlineWrites = new();
    public readonly Dictionary<string, string> Vars = new();
    Container parent;

    public MockElement(Node node, NodeKind kind)
    {
        this.node = node;
        this.kind = kind;
        node.AttachPageElement(this);
    }

    public string Id => NodeId;
    public Container Parent => parent;
    public Node Find(string id) => children.FirstOrDefault(c => c.Id == id);
    public IReadOnlyList<Node> Query(string selector)
    {
        if (selector == null) return children.ToArray();
        if (selector == "button") return children.OfType<Button>().Cast<Node>().ToArray();
        return Array.Empty<Node>();
    }
    public YioRect LayoutRect => new(0, 0, 100, 40);
    public YioRect WorldRect => new(10, 20, 100, 40);
    public void GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty)
    { a = 1; b = 0; c = 0; d = 1; tx = 10; ty = 20; }
    public NodeComputedStyle Computed => default;
    public string Text { get; set; } = "";
    public bool HasClass(string name) => classes.Contains(name);
    public void SetClass(string name, bool enabled) { if (enabled) classes.Add(name); else classes.Remove(name); }
    public void ReplaceClass(string oldName, string newName) { if (classes.Remove(oldName)) classes.Add(newName); }
    public bool SetInlineProperty(string property, string cssValue)
    {
        if (property == "gap" && cssValue != null && cssValue.EndsWith("%")) return false;
        if (cssValue == null) InlineWrites.Remove(property);
        else InlineWrites[property] = cssValue;
        return true;
    }
    public void SetVar(string name, string value) => Vars[name] = value;
    public void RemoveVar(string name) => Vars.Remove(name);
    public YioVector2 TransformPosition { get; set; }
    public YioVector2 TransformScale { get; set; } = YioVector2.One;
    public float TransformRotation { get; set; }
    public YioVector2 TransformOrigin { get; set; }
    public bool Touchable { get; set; } = true;
    public bool Focusable { get; set; }
    public bool Draggable { get; set; }
    public bool Disabled { get; set; }
    public void Focus() { }
    public void Blur() { }
    public void SetPointerCapture(int touchId) { }
    public void CancelClick(int touchId) { }
    public IDisposable OnUpdate(Action<float> callback) => new EventRegistration(() => { });
    public EventRegistration SubscribeClick(Action callback)
    {
        ClickSubscriptions++;
        clicked += callback;
        return new EventRegistration(() => clicked -= callback);
    }
    public EventRegistration SubscribeRoute(string signalName, Action<RouteEventPayload> callback, bool useCapture, bool once)
    {
        var entry = (signalName, callback, useCapture, once);
        routes.Add(entry);
        return new EventRegistration(() => routes.Remove(entry));
    }
    public void Click() => clicked?.Invoke();
    public static void Route(Node root, Node target, string sig, string textValue = null)
    {
        bool stopped = false, immediate = false;
        var chain = ReferenceEquals(root, target) ? new[] { target } : new[] { root, target };
        void Invoke(MockElement el, bool capture)
        {
            foreach (var entry in el.routes.ToArray())
            {
                if (entry.sig != sig || entry.capture != capture) continue;
                if (entry.once) el.routes.Remove(entry);
                entry.cb(new RouteEventPayload(
                    target, el.node, textValue: textValue,
                    stopPropagation: () => stopped = true,
                    stopImmediatePropagation: () => { immediate = true; stopped = true; }));
                if (immediate) return;
            }
        }
        for (int i = 0; i < chain.Length - 1; i++)
        {
            Invoke((MockElement)chain[i].PageElement, true);
            if (stopped) return;
        }
        Invoke((MockElement)target.PageElement, true);
        if (!immediate) Invoke((MockElement)target.PageElement, false);
        if (stopped) return;
        for (int i = chain.Length - 2; i >= 0; i--)
        {
            Invoke((MockElement)chain[i].PageElement, false);
            if (stopped) return;
        }
    }

    public void RemoveFromParent() { parent?.RemoveChild(node); }
    public void Dispose()
    {
        foreach (var child in children.ToArray()) child.Dispose();
        children.Clear();
        clicked = null;
        routes.Clear();
        if (node is CustomElement c) c.FireDisconnected();
        node.RetirePageElement();
    }

    public int ChildCount => children.Count;
    public IReadOnlyList<Node> Children => children.ToArray();
    public Node GetChildAt(int index) => children[index];
    public int GetChildIndex(Node child) => children.IndexOf(child);
    public void AddChild(Node child) { ((MockElement)child.PageElement).parent = (Container)node; children.Add(child); }
    public void InsertChild(Node child, int index) { ((MockElement)child.PageElement).parent = (Container)node; children.Insert(index, child); }
    public void RemoveChild(Node child) { children.Remove(child); ((MockElement)child.PageElement).parent = null; }
    public void SetChildIndex(Node child, int index) { children.Remove(child); children.Insert(index, child); }
    public void SwapChildren(Node first, Node second)
    {
        int a = children.IndexOf(first), b = children.IndexOf(second);
        (children[a], children[b]) = (children[b], children[a]);
    }
    public void RestartAnimations() { }
    public YioVector2 ScrollPos => default;
    public void ScrollTo(YioVector2 pos, ScrollBehavior behavior) { }
    public int PageIndex => -1;
    public void ScrollToPage(int index, ScrollBehavior behavior) { }
    public ITemplateHandle GetTemplate(string name) => new MockTemplate(name, 100);
    public IAnimationHandle Play(string name, float durationSeconds) => new MockAnimation(name);
    public void StartTween(TweenRequest request, Action<Node> onComplete) => onComplete?.Invoke(node);
    public string ImageSrc { get; set; } = "";
    public string LinkHref => "href";
    public string CustomTag => CustomTagValue;
    public string ControlText { get; set; } = "";
    public string ControlPlaceholder { get; set; } = "";
    public TextSelection ControlSelection { get; set; }
    public bool ControlReadOnly { get; set; }
    public int ControlMaxLength { get; set; }
    public float NumberValue { get; set; }
    public float ControlValue { get; set; }
    public float ControlMin { get; set; }
    public float ControlMax { get; set; } = 100;
    public float ControlStep { get; set; } = 1;
    public bool ControlIndeterminate { get; set; }
    public bool ControlChecked { get; set; }
    public string RadioName => "";
    public bool DropdownOpen => false;
    public int DropdownSelectedIndex { get; set; }
    public string DropdownSelectedValue => null;
    public string OptionValue => "";
    public bool OptionSelected => false;
    public int OptionIndex => 0;
    public int TabListSelectedIndex { get; set; }
    public bool TabListManualActivation { get; set; }
    public bool TabSelected => false;
    public TreeItem TreeSelectedItem { get; set; }
    public void TreeSetAllExpanded(bool expanded) { }
    public bool TreeItemIsBranch => false;
    public bool TreeItemExpanded { get; set; }
    public bool TreeItemSelected => false;
    public int TreeItemLevel => 1;
    public void TreeItemSelect() { }
    public int ListRowIndex { get; set; } = -1;
    public int ListChildCount => children.Count;
    public bool ListNeedsTemplateChoice => false;
    int listItemCount;
    public bool SetListItemCount(int count) { listItemCount = count; return true; }
    public bool SetListTemplate(ulong sourceHandle) => true;
    public bool SetListTemplates(int start, ulong[] sourceHandles) => true;
    public string ListExitClass { get; set; } = "";
    public bool ListScrollToItem(int index, ScrollBehavior behavior) => true;
    public bool ListRefreshItems(int start, int count) => true;
    public bool ListNotifyInserted(int index, int count) => true;
    public bool ListNotifyRemoved(int index, int count) => true;
    public bool ListNotifyMoved(int fromIndex, int toIndex) => true;
    public void ListDrainNow()
    {
        for (int i = 0; i < listItemCount; i++)
        {
            var row = new ListItem(node._ctx, (ulong)(200 + i));
            _ = new MockElement(row, NodeKind.ListItem) { ListRowIndex = i };
            bindItem?.Invoke(row, i);
        }
    }
    public void ListDrainPendingBinds() { }
    public IDisposable SubscribeListBind(Action<ListItem, int> callback)
    {
        bindItem = callback;
        return new EventRegistration(() => bindItem = null);
    }
}
