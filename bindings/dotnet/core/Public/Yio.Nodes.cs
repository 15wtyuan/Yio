using System;
using System.Collections.Generic;
using System.Text;
using System.Linq;
using Yio.Bindings;

#pragma warning disable CS0169, CS0067, CS0649

namespace Yio
{
    /// <summary>舞台中的节点。几何和计算样式来自最近一次布局。</summary>
    public abstract unsafe class Node
    {
        internal readonly ulong _id;
        readonly UIContext _context;
        internal UIContext _ctx => _context ?? throw new NotSupportedException(
            "This SDK operation requires the managed stage. See the shared Godot page migration table.");
        internal IPageElement PageElement { get; private set; }
        internal bool _disposed;

        internal Node(UIContext ctx, ulong id)
        {
            _context = ctx;
            _id = id;
        }

        internal void AttachPageElement(IPageElement element) => PageElement = element;

        internal void RetirePageElement()
        {
            PageElement = null;
            Retire();
        }

        internal void Retire()
        {
            _disposed = true;
            _clicks?.Forget();
        }

        [NonSerialized] ClickSubscriptions _clicks;
        internal void AddClick(Action handler)
        {
            if (handler == null) return;
            ThrowIfDisposed();
            (_clicks ??= new ClickSubscriptions()).Add(handler, SubscribeClick);
        }
        internal void RemoveClick(Action handler) => _clicks?.Remove(handler);
        IDisposable SubscribeClick(Action callback) => PageElement != null
            ? PageElement.SubscribeClick(callback)
            : On<ClickEvent>(e => callback(), useCapture: false);

        public UIContext Context
        {
            get
            {
                ThrowIfDisposed();
                return _ctx;
            }
        }

        /// <summary>页面声明的 HTML id，未设置时为空字符串。</summary>
        public string Id
        {
            get
            {
                ThrowIfDisposed();
                if (PageElement != null) return PageElement.Id;
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                return TextControlFFI.ReadText(h, _id,
                    (hp, buf, cap, len) => Native.yio_stage_get_node_id_attr(hp, _id, buf, cap, len));
            }
        }

        // 根节点和未挂载节点的父级为 null。
        public Container Parent
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                ulong parentId = Native.yio_node_parent(h, _id);
                if (parentId == RootSentinel) return null;
                return (Container)_ctx._registry.GetOrCreate(parentId);
            }
        }

        internal NodeStyle _style;

        /// <summary>行内样式覆盖。读取已写入的值，解析后的值见 Computed。</summary>
        public NodeStyle Style
        {
            get
            {
                ThrowIfDisposed();
                _style ??= new NodeStyle(this);
                return _style;
            }
        }

        internal NodeTransform _transform;

        /// <summary>绘制变换不会改变布局占用的空间。</summary>
        public NodeTransform Transform
        {
            get
            {
                ThrowIfDisposed();
                _transform ??= new NodeTransform(this);
                return _transform;
            }
        }

        /// <summary>返回几何查询视图，读取时使用舞台最近的布局结果。</summary>
        public NodeGeometry Geometry
        {
            get
            {
                ThrowIfDisposed();
                return new NodeGeometry(_context, _id, PageElement);
            }
        }

        /// <summary>返回最近一次级联计算的样式快照。</summary>
        public NodeComputedStyle Computed
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                ComputedNodeStyleRepr repr;
                int rc = Native.yio_stage_get_node_computed_style(h, _id, &repr);
                if (rc != 0)
                    throw new InvalidOperationException($"get_node_computed_style failed (node {_id})");
                return new NodeComputedStyle(ref repr);
            }
        }

        // false 跳过本节点的命中测试，后代仍可命中。
        public bool Touchable
        {
            get { ThrowIfDisposed(); return GetNodeTouchable(); }
            set { ThrowIfDisposed(); SetNodeTouchable(value); }
        }
        // 控制节点是否进入 Tab 导航顺序。
        public bool Focusable
        {
            get { ThrowIfDisposed(); return GetNodeFocusable(); }
            set { ThrowIfDisposed(); SetNodeFocusable(value); }
        }
        public bool Draggable
        {
            get { ThrowIfDisposed(); return GetNodeDraggable(); }
            set { ThrowIfDisposed(); SetNodeDraggable(value); }
        }

        internal ClassList _classes;

        public ClassList Classes
        {
            get
            {
                ThrowIfDisposed();
                _classes ??= new ClassList(this);
                return _classes;
            }
        }

        public bool IsDisposed => _disposed;

        /// <summary>摘下节点后可重新挂载，已有订阅继续有效。</summary>
        public void RemoveFromParent()
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            ulong parentId = Native.yio_node_parent(h, _id);
            if (parentId == RootSentinel) return;
            Native.yio_stage_remove_child(h, parentId, _id);
        }

        /// <summary>递归销毁节点及其后代，并解除相应订阅。</summary>
        public void Dispose()
        {
            if (_disposed) return;
            if (PageElement != null)
            {
                PageElement.Dispose();
                return;
            }
            Native.yio_stage_remove_node((StageHandle*)_ctx._stage, _id);
            _ctx.PumpRemovedNodes();
        }

        /// <summary>按 HTML id 查找当前作用域内的后代。缺少节点或类型不匹配时抛出 UIContractException。</summary>
        public T Get<T>(string id) where T : Node
        {
            if (!TryGet<T>(id, out var node))
                throw new UIContractException(
                    $"node with id '{id ?? "<null>"}' not found in scope of ({GetType().Name} id={_id})" +
                    " (missing / outside subtree / wrong type)");
            return node;
        }

        /// <summary>找不到 id 或类型不匹配时返回 false。</summary>
        public bool TryGet<T>(string id, out T node) where T : Node
        {
            node = default;
            ThrowIfDisposed();
            if (string.IsNullOrEmpty(id)) return false;
            if (PageElement != null)
            {
                node = PageElement.Find(id) as T;
                return node != null;
            }

            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte[] idb = Encoding.UTF8.GetBytes(id);
            ulong candidate;
            fixed (byte* p = idb)
                candidate = Native.yio_stage_find_node_by_id_in_subtree(h, _id, p, (nuint)idb.Length);

            if (candidate == RootSentinel) return false;
            System.Diagnostics.Debug.Assert(IsInSubtree(h, candidate),
                $"find_node_by_id_in_subtree returned node {candidate} outside subtree of {_id}");

            Node found = _ctx._registry.GetOrCreate(candidate);
            if (found is T typed) { node = typed; return true; }
            return false;
        }

        /// <summary>按文档顺序匹配后代，匹配到嵌套作用域的根时止于该根。</summary>
        public IReadOnlyList<T> Query<T>() where T : Node
        {
            ThrowIfDisposed();
            if (PageElement != null) return PageElement.Query(null).OfType<T>().ToArray();
            var result = new List<T>();
            DfsPreOrder(n => { if (n is T t) result.Add(t); });
            return result;
        }

        /// <summary>支持标签名、.类名和标签名.类名。查找范围与按类型查询相同。</summary>
        public IReadOnlyList<Node> Query(string selector)
        {
            ThrowIfDisposed();
            var (tag, cls) = ParseSelector(selector);
            if (tag == null && cls == null) return Array.Empty<Node>();
            if (PageElement != null) return PageElement.Query(selector);
            var result = new List<Node>();
            DfsPreOrder(n =>
            {
                bool tagOk = tag == null || MatchesTag(n, tag);
                bool clsOk = cls == null || n.Classes.Contains(cls);
                if (tagOk && clsOk) result.Add(n);
            });
            return result;
        }

        /// <summary>播放已定义的关键帧，默认时长为 1 秒。动画名不存在时抛出 UIContractException。</summary>
        public AnimationHandle Play(string name)
        {
            ThrowIfDisposed();
            if (name == null) throw new ArgumentNullException(nameof(name));
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte[] nb = Encoding.UTF8.GetBytes(name);
            fixed (byte* np = nb)
            {
                ulong key = Native.yio_stage_play_animation(h, _id, np, (nuint)nb.Length);
                if (key == 0)
                    throw new UIContractException(
                        $"Play(\"{name}\"): no @keyframes with this name (keyframes table lookup failed)");
                var anim = new AnimationHandle(this, key, name);
                _ctx.RegisterAnimation(anim);
                return anim;
            }
        }

        /// <summary>指定播放时长（秒）。非正值或 NaN 使用 1 秒。</summary>
        public AnimationHandle Play(string name, float durationSeconds)
        {
            ThrowIfDisposed();
            if (name == null) throw new ArgumentNullException(nameof(name));
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte[] nb = Encoding.UTF8.GetBytes(name);
            fixed (byte* np = nb)
            {
                ulong key = Native.yio_stage_play_animation_dur(h, _id, np, (nuint)nb.Length, durationSeconds);
                if (key == 0)
                    throw new UIContractException(
                        $"Play(\"{name}\"): no @keyframes with this name (keyframes table lookup failed)");
                var anim = new AnimationHandle(this, key, name);
                _ctx.RegisterAnimation(anim);
                return anim;
            }
        }

        /// <summary>创建补间并在 Start 时提交。同一节点同一通道上的新补间会取代原补间。</summary>
        public TweenBuilder Tween(TweenChannel channel)
        {
            ThrowIfDisposed();
            return new TweenBuilder(this, channel);
        }

        // 在下一次舞台更新时请求焦点。程序可以聚焦未列入 Tab 导航顺序的节点。
        public void Focus()
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_request_focus(h, _id);
        }
        // 请求在下一次舞台更新时清除当前焦点。
        public void Blur()
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_blur(h);
        }

        /// <summary>在按下事件后用其 TouchId 捕获指针，移出节点后仍可接收事件，抬起时自动释放。</summary>
        public void SetPointerCapture(int touchId)
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_add_touch_monitor(h, touchId, _id);
        }

        /// <summary>取消本次按下对应的点击，touchId 取自触点事件。鼠标使用 -1。</summary>
        public void CancelClick(int touchId)
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_cancel_click(h, touchId);
        }

        public IDisposable OnUpdate(Action<float> cb)
        {
            ThrowIfDisposed();
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            return _ctx.RegisterUpdateHook(_id, cb);
        }
        /// <summary>默认沿冒泡路径触发。useCapture 改为捕获阶段，once 在第一次调用前退订。</summary>
        public EventRegistration On<T>(Action<T> handler, bool useCapture = false, bool once = false) where T : IRouteEvent
        {
            ThrowIfDisposed();
            if (handler == null) throw new ArgumentNullException(nameof(handler));
            return _ctx._eventBus.Subscribe<T>(_id, handler, useCapture, once);
        }

        internal const ulong RootSentinel = ulong.MaxValue;

        internal void ThrowIfDisposed()
        {
            if (_disposed || (_context != null && _context._stage == IntPtr.Zero))
                throw new ObjectDisposedException(GetType().Name);
        }

        private bool IsInSubtree(StageHandle* h, ulong candidateId)
        {
            ulong current = candidateId;
            for (int i = 0; i < 10_000; i++)
            {
                ulong parent = Native.yio_node_parent(h, current);
                if (parent == RootSentinel) return false;
                if (parent == _id) return true;
                if (parent == current) return false;
                current = parent;
            }
            return false;
        }

        private void DfsPreOrder(Action<Node> visit)
        {
            if (this is Container c)
            {
                // 作用域根可出现在查询结果中，其内部节点由该作用域自己查找。
                foreach (Node child in c.Children)
                {
                    visit(child);
                    if (!child.IsLookupScopeBoundary())
                        child.DfsPreOrder(visit);
                }
            }
        }

        internal bool IsLookupScopeBoundary()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            return Native.yio_node_is_lookup_scope(h, _id) == 1;
        }

        private static (string tag, string cls) ParseSelector(string selector)
        {
            if (string.IsNullOrWhiteSpace(selector)) return (null, null);
            string s = selector.Trim();
            int dot = s.IndexOf('.');
            if (dot < 0) return (s, null);
            string tagPart = dot > 0 ? s.Substring(0, dot) : null;
            string clsPart = dot < s.Length - 1 ? s.Substring(dot + 1) : null;
            return (tagPart, clsPart);
        }

        private static bool MatchesTag(Node n, string tag)
        {
            NodeKind? expected = TagToNodeKind(tag);
            if (expected == null) return false;
            StageHandle* h = (StageHandle*)n._ctx._stage.ToPointer();
            byte kind = 0xFF;
            int rc = Native.yio_stage_get_node_kind(h, n._id, &kind);
            if (rc != 0) return false;
            return (NodeKind)kind == expected.Value;
        }

        private static NodeKind? TagToNodeKind(string tag) => tag switch
        {
            "div" => NodeKind.Container,
            "span" => NodeKind.TextElement,
            "br" => NodeKind.LineBreak,
            "button" => NodeKind.Button,
            "img" => NodeKind.Image,
            "input" => NodeKind.TextField, // 无 type 的 input 按文本框匹配。
            "textarea" => NodeKind.TextArea,
            "select" => NodeKind.Dropdown,
            "option" => NodeKind.OptionItem,
            "progress" => NodeKind.ProgressBar,
            "ul" => NodeKind.ListView,
            "li" => NodeKind.ListItem,
            "slot" => NodeKind.Slot,
            _ => null,
        };

        void SetNodeTouchable(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_set_node_touchable(h, _id, v);
        }
        bool GetNodeTouchable()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte b = 0;
            int rc = Native.yio_stage_get_node_touchable(h, _id, &b);
            if (rc != 0) throw new InvalidOperationException($"get_node_touchable failed (node {_id})");
            return b != 0;
        }
        void SetNodeFocusable(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_set_node_focusable(h, _id, v);
        }
        bool GetNodeFocusable()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte b = 0;
            int rc = Native.yio_stage_get_node_focusable(h, _id, &b);
            if (rc != 0) throw new InvalidOperationException($"get_node_focusable failed (node {_id})");
            return b != 0;
        }
        void SetNodeDraggable(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_set_node_draggable(h, _id, v);
        }
        bool GetNodeDraggable()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte b = 0;
            int rc = Native.yio_stage_get_node_draggable(h, _id, &b);
            if (rc != 0) throw new InvalidOperationException($"get_node_draggable failed (node {_id})");
            return b != 0;
        }
    }

    /// <summary>Measured size in design pixels and the number of lines after wrapping.</summary>
    public readonly struct TextMetrics
    {
        public readonly float W, H;
        public readonly uint LineCount;

        internal TextMetrics(float w, float h, uint lines) { W = w; H = h; LineCount = lines; }
    }

    /// <summary>最近一次布局解析得到的级联样式快照。</summary>
    public readonly unsafe struct NodeComputedStyle
    {
        readonly DisplayMode _display;
        readonly FlexDirection _flexDirection;
        readonly Overflow _overflowX, _overflowY;
        readonly YioColor _color;
        readonly YioColor? _background;
        readonly float _opacity;
        readonly YioColor? _border;
        readonly float _fontSize;
        readonly int _fontWeight;
        readonly TextAlign _textAlign;
        readonly float _lineHeight;
        readonly float _letterSpacing;

        internal NodeComputedStyle(ref ComputedNodeStyleRepr r)
        {
            _display = r.display_mode switch
            {
                0 => DisplayMode.Flex, 1 => DisplayMode.Block, _ => DisplayMode.None,
            };
            _flexDirection = r.flex_direction switch
            {
                0 => FlexDirection.Row, 1 => FlexDirection.Column, 2 => FlexDirection.RowReverse,
                _ => FlexDirection.ColumnReverse,
            };
            _overflowX = MapOverflow(r.overflow_x);
            _overflowY = MapOverflow(r.overflow_y);
            _color = new YioColor(r.color[0], r.color[1], r.color[2], r.color[3]);
            _background = r.bg_present != 0
                ? (YioColor?)new YioColor(r.background_color[0], r.background_color[1], r.background_color[2], r.background_color[3])
                : null;
            _opacity = r.opacity;
            _border = r.border_present != 0
                ? (YioColor?)new YioColor(r.border_color[0], r.border_color[1], r.border_color[2], r.border_color[3])
                : null;
            _fontSize = r.font_size;
            _fontWeight = r.font_weight;
            _textAlign = (TextAlign)r.text_align;
            _lineHeight = r.line_height;
            _letterSpacing = r.letter_spacing;
        }

        static Overflow MapOverflow(byte v) => v switch
        {
            0 => Overflow.Visible, 1 => Overflow.Clip, 2 => Overflow.Scroll, _ => Overflow.Auto,
        };

        public DisplayMode Display => _display;
        public FlexDirection FlexDirection => _flexDirection;
        public Overflow OverflowX => _overflowX;
        public Overflow OverflowY => _overflowY;
        public YioColor Color => _color;
        /// <summary>未声明背景色时为 null。</summary>
        public YioColor? Background => _background;
        public float Opacity => _opacity;
        /// <summary>未声明边框色时为 null。</summary>
        public YioColor? Border => _border;
        public float FontSize => _fontSize;
        public int FontWeight => _fontWeight;
        public TextAlign TextAlign => _textAlign;
        public float LineHeight => _lineHeight;
        public float LetterSpacing => _letterSpacing;
    }

    /// <summary>Inline overrides set by the game. Use Node.Computed to read the resolved style.</summary>
    public sealed class NodeStyle
    {
        internal readonly Node _owner;
        internal readonly StyleMirror _mirror;
        internal NodeStyle(Node owner) { _owner = owner; _mirror = new StyleMirror(owner); }

        public Length Width
        {
            get => _mirror.Get<Length>("width") ?? Length.Unset();
            set => _mirror.Set("width", value);
        }
        public Length Height
        {
            get => _mirror.Get<Length>("height") ?? Length.Unset();
            set => _mirror.Set("height", value);
        }
        public Length MinWidth
        {
            get => _mirror.Get<Length>("min-width") ?? Length.Unset();
            set => _mirror.Set("min-width", value);
        }
        public Length MaxWidth
        {
            get => _mirror.Get<Length>("max-width") ?? Length.Unset();
            set => _mirror.Set("max-width", value);
        }
        public Length MinHeight
        {
            get => _mirror.Get<Length>("min-height") ?? Length.Unset();
            set => _mirror.Set("min-height", value);
        }
        public Length MaxHeight
        {
            get => _mirror.Get<Length>("max-height") ?? Length.Unset();
            set => _mirror.Set("max-height", value);
        }
        public Length Left
        {
            get => _mirror.Get<Length>("left") ?? Length.Unset();
            set => _mirror.Set("left", value);
        }
        public Length Top
        {
            get => _mirror.Get<Length>("top") ?? Length.Unset();
            set => _mirror.Set("top", value);
        }
        public Length Right
        {
            get => _mirror.Get<Length>("right") ?? Length.Unset();
            set => _mirror.Set("right", value);
        }
        public Length Bottom
        {
            get => _mirror.Get<Length>("bottom") ?? Length.Unset();
            set => _mirror.Set("bottom", value);
        }

        public Thickness Padding
        {
            get => _mirror.Get<Thickness>("padding") ?? default;
            set => _mirror.Set("padding", value);
        }
        public Thickness Margin
        {
            get => _mirror.Get<Thickness>("margin") ?? default;
            set => _mirror.Set("margin", value);
        }
        public Thickness BorderWidth
        {
            get => _mirror.Get<Thickness>("border-width") ?? default;
            set => _mirror.Set("border-width", value);
        }
        public Length Gap
        {
            get => _mirror.Get<Length>("gap") ?? Length.Unset();
            set => _mirror.Set("gap", value);
        }

        public DisplayMode Display
        {
            get => _mirror.Get<DisplayMode>("display") ?? DisplayMode.Unset;
            set => _mirror.Set("display", value);
        }
        public FlexDirection FlexDirection
        {
            get => _mirror.Get<FlexDirection>("flex-direction") ?? FlexDirection.Unset;
            set => _mirror.Set("flex-direction", value);
        }
        public FlexWrap FlexWrap
        {
            get => _mirror.Get<FlexWrap>("flex-wrap") ?? FlexWrap.Unset;
            set => _mirror.Set("flex-wrap", value);
        }
        public JustifyContent JustifyContent
        {
            get => _mirror.Get<JustifyContent>("justify-content") ?? JustifyContent.Unset;
            set => _mirror.Set("justify-content", value);
        }
        public AlignItems AlignItems
        {
            get => _mirror.Get<AlignItems>("align-items") ?? AlignItems.Unset;
            set => _mirror.Set("align-items", value);
        }

        public Overflow OverflowX
        {
            get => _mirror.Get<Overflow>("overflow-x") ?? Overflow.Unset;
            set => _mirror.Set("overflow-x", value);
        }
        public Overflow OverflowY
        {
            get => _mirror.Get<Overflow>("overflow-y") ?? Overflow.Unset;
            set => _mirror.Set("overflow-y", value);
        }
        public PositionMode Position
        {
            get => _mirror.Get<PositionMode>("position") ?? PositionMode.Unset;
            set => _mirror.Set("position", value);
        }

        public YioColor BackgroundColor
        {
            get => _mirror.Get<YioColor>("background-color") ?? YioColor.Unset;
            set => _mirror.Set("background-color", value);
        }
        public YioColor TextColor
        {
            get => _mirror.Get<YioColor>("color") ?? YioColor.Unset;
            set => _mirror.Set("color", value);
        }
        /// <summary>文字颜色的兼容别名。见 <see cref="TextColor"/>。</summary>
        [System.Obsolete("Use TextColor (same channel, clearer name).")]
        public YioColor YioColor
        {
            get => TextColor;
            set => TextColor = value;
        }
        // Opacity 读取上次行内写入的值，从未写入时为 0。
        public float Opacity
        {
            get => _mirror.Get<float>("opacity") ?? default;
            set => _mirror.Set("opacity", value);
        }

        public int ZIndex
        {
            get => _mirror.Get<int>("z-index") ?? 0;
            set => _mirror.Set("z-index", value);
        }

        // Custom properties are inherited by descendants. The stage owns their scope and resolution.
        public void SetVar(string n, Length v)
        {
            _owner.ThrowIfDisposed();
            if (v.Unit is not (LengthUnit.Px or LengthUnit.Percent))
                throw new UIContractException("SetVar(Length) requires Px or Pct");
            CallSetVar(n, CssValueConvert.ToCss(v));
        }
        public void SetVar(string n, YioColor v)
        {
            _owner.ThrowIfDisposed();
            if (v.IsUnset) throw new UIContractException("SetVar(YioColor) requires a color");
            CallSetVar(n, CssValueConvert.ToCss(v).ToUpperInvariant());
        }
        public void SetVar(string n, float v)
        {
            _owner.ThrowIfDisposed();
            CallSetVar(n, CssValueConvert.ToCss(v));
        }
        public void SetVar(string n, string v)
        {
            _owner.ThrowIfDisposed();
            CallSetVar(n, v ?? string.Empty);
        }
        /// <summary>移除本节点的变量覆盖，恢复级联值。</summary>
        public void RemoveVar(string n)
        {
            _owner.ThrowIfDisposed();
            FfiRemoveVar(_owner, n);
        }

        void CallSetVar(string name, string value)
        {
            if (string.IsNullOrEmpty(name) || !name.StartsWith("--", StringComparison.Ordinal) || name.Length <= 2)
                throw new UIContractException($"SetVar name \"{name}\" is not a custom property — names start with `--`");
            int rc = FfiSetVar(_owner, name, value);
            if (rc != 0)
                throw new InvalidOperationException("set_var FFI returned error (stale node).");
        }

        static unsafe int FfiSetVar(Node owner, string name, string value)
        {
            StageHandle* h = (StageHandle*)owner._ctx._stage.ToPointer();
            byte[] nb = Encoding.UTF8.GetBytes(name);
            byte[] vb = Encoding.UTF8.GetBytes(value);
            fixed (byte* np = nb)
            fixed (byte* vp = vb)
                return Native.yio_stage_node_set_var(h, owner._id, np, (nuint)nb.Length, vp, (nuint)vb.Length);
        }

        static unsafe void FfiRemoveVar(Node owner, string name)
        {
            StageHandle* h = (StageHandle*)owner._ctx._stage.ToPointer();
            byte[] nb = Encoding.UTF8.GetBytes(name ?? string.Empty);
            int rc;
            fixed (byte* p = nb)
                rc = Native.yio_stage_node_remove_var(h, owner._id, p, (nuint)nb.Length);
            if (rc != 0)
                throw new InvalidOperationException("remove_var FFI returned error (stale node).");
        }
    }

    /// <summary>在绘制阶段应用的局部变换。属性连写在下一次舞台更新时一并提交。</summary>
    public sealed unsafe class NodeTransform
    {
        internal readonly Node _owner;

        internal YioVector2 _position = YioVector2.Zero;
        internal YioVector2 _scale = YioVector2.One;
        internal float _rotation;
        internal YioVector2 _origin = YioVector2.Zero;
        internal bool _dirty;

        internal NodeTransform(Node owner) { _owner = owner; }

        public YioVector2 Position { get => _position; set => Store(ref _position, value); }
        public YioVector2 Scale { get => _scale; set => Store(ref _scale, value); }
        /// <summary>绕 Origin 旋转的弧度数。</summary>
        public float Rotation { get => _rotation; set => Store(ref _rotation, value); }
        /// <summary>旋转和缩放的原点，以局部设计像素计。</summary>
        public YioVector2 Origin { get => _origin; set => Store(ref _origin, value); }

        void Store<T>(ref T field, T value)
        {
            field = value;
            _dirty = true;
            _owner._ctx._registry.MarkTransformDirty(_owner);
        }

        internal void FlushTransform()
        {
            _dirty = false;
            StageHandle* h = (StageHandle*)_owner._ctx._stage.ToPointer();
            Native.yio_stage_set_transform(
                h, _owner._id,
                _position.X, _position.Y,
                _scale.X, _scale.Y,
                _rotation,
                _origin.X, _origin.Y);
        }
    }

    public readonly unsafe struct NodeGeometry
    {
        readonly UIContext _context;
        UIContext _ctx => _context ?? throw new NotSupportedException("Only WorldRect is bound on the shared page stage.");
        readonly IPageElement _pageElement;
        internal readonly ulong _id;
        internal NodeGeometry(UIContext ctx, ulong id, IPageElement pageElement = null)
        {
            _context = ctx;
            _id = id;
            _pageElement = pageElement;
        }

        /// <summary>节点在根布局坐标系中的矩形，以设计像素计，取应用绘制变换前的边界。</summary>
        public YioRect LayoutRect
        {
            get
            {
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                float x = 0, y = 0, w = 0, hh = 0;
                Native.yio_stage_get_node_layout_rect(h, _id, &x, &y, &w, &hh);
                return new YioRect(x, y, w, hh);
            }
        }

        /// <summary>包含节点变换后四角的世界轴对齐矩形。</summary>
        public YioRect WorldRect
        {
            get
            {
                if (_pageElement != null) return _pageElement.WorldRect;
                YioRect lr = LayoutRect;
                return LocalToGlobal(new YioRect(0, 0, lr.Width, lr.Height));
            }
        }

        public YioVector2 LocalToGlobal(YioVector2 p)
        {
            GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
            return new YioVector2(a * p.X + c * p.Y + tx, b * p.X + d * p.Y + ty);
        }

        /// <summary>逆矩阵退化时返回原坐标。</summary>
        public YioVector2 GlobalToLocal(YioVector2 p)
        {
            GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
            InverseAffine(a, b, c, d, tx, ty,
                          out float ia, out float ib, out float ic, out float id, out float itx, out float ity);
            return new YioVector2(ia * p.X + ic * p.Y + itx, ib * p.X + id * p.Y + ity);
        }

        /// <summary>将矩形四角变换到世界坐标，返回其轴对齐包围盒。</summary>
        public YioRect LocalToGlobal(YioRect r)
        {
            GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
            return TransformAABB(a, b, c, d, tx, ty, r);
        }

        /// <summary>将矩形四角变换到局部坐标，返回其轴对齐包围盒。</summary>
        public YioRect GlobalToLocal(YioRect r)
        {
            GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
            InverseAffine(a, b, c, d, tx, ty,
                          out float ia, out float ib, out float ic, out float id, out float itx, out float ity);
            return TransformAABB(ia, ib, ic, id, itx, ity, r);
        }

        void GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            float la = 1f, lb = 0f, lc = 0f, ld = 1f, ltx = 0f, lty = 0f;
            Native.yio_stage_get_node_world_matrix(h, _id, &la, &lb, &lc, &ld, &ltx, &lty);
            a = la; b = lb; c = lc; d = ld; tx = ltx; ty = lty;
        }

        static void InverseAffine(float a, float b, float c, float d, float tx, float ty,
                                  out float ia, out float ib, out float ic, out float id,
                                  out float itx, out float ity)
        {
            float det = a * d - b * c;
            if (Math.Abs(det) < 1e-12f)
            {
                ia = 1f; ib = 0f; ic = 0f; id = 1f; itx = 0f; ity = 0f;
                return;
            }
            float invDet = 1f / det;
            ia = d * invDet;
            ib = -b * invDet;
            ic = -c * invDet;
            id = a * invDet;
            itx = -(ia * tx + ic * ty);
            ity = -(ib * tx + id * ty);
        }

        static YioRect TransformAABB(float a, float b, float c, float d, float tx, float ty, YioRect r)
        {
            float x0 = r.X, y0 = r.Y;
            float x1 = r.X + r.Width, y1 = r.Y + r.Height;
            ApplyPoint(a, b, c, d, tx, ty, x0, y0, out float p0x, out float p0y);
            ApplyPoint(a, b, c, d, tx, ty, x1, y0, out float p1x, out float p1y);
            ApplyPoint(a, b, c, d, tx, ty, x0, y1, out float p2x, out float p2y);
            ApplyPoint(a, b, c, d, tx, ty, x1, y1, out float p3x, out float p3y);
            float minX = Math.Min(Math.Min(p0x, p1x), Math.Min(p2x, p3x));
            float minY = Math.Min(Math.Min(p0y, p1y), Math.Min(p2y, p3y));
            float maxX = Math.Max(Math.Max(p0x, p1x), Math.Max(p2x, p3x));
            float maxY = Math.Max(Math.Max(p0y, p1y), Math.Max(p2y, p3y));
            return new YioRect(minX, minY, maxX - minX, maxY - minY);
        }

        static void ApplyPoint(float a, float b, float c, float d, float tx, float ty,
                               float x, float y, out float ox, out float oy)
        {
            ox = a * x + c * y + tx;
            oy = b * x + d * y + ty;
        }
    }

    public unsafe class Container : Node
    {
        internal Container(UIContext ctx, ulong id) : base(ctx, id) { }

        public int ChildCount
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                int c = Native.yio_stage_get_child_count(h, _id);
                return c < 0 ? 0 : c;
            }
        }

        /// <summary>返回本次读取时的直接子节点列表。</summary>
        public IReadOnlyList<Node> Children
        {
            get
            {
                ThrowIfDisposed();
                return MaterializeChildren();
            }
        }

        /// <summary>读取后代文本的拼接值。写入会替换现有子树。已有单一文本子节点时保留该节点。</summary>
        public string TextContent
        {
            get
            {
                ThrowIfDisposed();
                if (PageElement != null) return PageElement.Text;
                var sb = new StringBuilder();
                AppendDescendantText(this, sb);
                return sb.ToString();
            }
            set
            {
                ThrowIfDisposed();
                if (PageElement != null)
                {
                    PageElement.Text = value ?? "";
                    return;
                }
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                string text = value ?? "";

                if (ChildCount == 1 && GetChildAt(0) is TextNode existing)
                {
                    existing.Text = text;
                    return;
                }

                ClearDirectChildrenFFI(h);

                byte[] tag = Encoding.UTF8.GetBytes("span");
                ulong textId;
                fixed (byte* tp = tag)
                    textId = Native.yio_stage_create_node(h, tp, (nuint)tag.Length, null, 0);
                if (textId == RootSentinel)
                    throw new InvalidOperationException("create_node(\"span\") failed (stage null / non-UTF-8)");

                byte[] tb = Encoding.UTF8.GetBytes(text);
                fixed (byte* tp = tb)
                {
                    int src = Native.yio_stage_set_text(h, textId, tp, (nuint)tb.Length);
                    if (src != 0)
                        throw new InvalidOperationException("set_text on fresh TextNode failed (non-TextNode kind)");
                }

                int arc = Native.yio_stage_append_child(h, _id, textId);
                if (arc != 0)
                    throw new InvalidOperationException("append_child(textNode) failed (child has existing parent)");

                _ = _ctx._registry.GetOrCreate(textId);
            }
        }

        void RequireChildContext(Node child)
        {
            if (child == null) throw new ArgumentNullException(nameof(child));
            child.ThrowIfDisposed();
            if (child._ctx != _ctx) throw new ArgumentException("The child belongs to another UI context.", nameof(child));
        }

        /// <summary>把无父节点的子项追加到末尾，并返回同一实例。</summary>
        public T AddChild<T>(T c) where T : Node
        {
            ThrowIfDisposed();
            RequireChildContext(c);
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_append_child(h, _id, c._id);
            if (rc != 0)
                throw new InvalidOperationException(
                    $"append_child(parent={_id}, child={c._id}) failed (child has existing parent?)");
            return c;
        }

        /// <summary>插入到指定索引之前，索引等于 ChildCount 时追加到末尾。</summary>
        public T InsertChild<T>(T c, int i) where T : Node
        {
            ThrowIfDisposed();
            RequireChildContext(c);

            var kids = MaterializeChildren();
            if ((uint)i > (uint)kids.Count)
                throw new ArgumentOutOfRangeException(nameof(i), i,
                    $"index {i} out of range [0, {kids.Count}]");

            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            ulong refId = (i == kids.Count) ? RootSentinel : kids[i]._id;
            int rc = Native.yio_stage_insert_before(h, _id, c._id, refId);
            if (rc != 0)
                throw new InvalidOperationException(
                    $"insert_before(parent={_id}, child={c._id}, ref={refId}) failed (child has existing parent?)");
            return c;
        }

        /// <summary>摘下直接子节点，保留其状态和订阅。</summary>
        public void RemoveChild(Node c)
        {
            ThrowIfDisposed();
            RequireChildContext(c);
            // 先检查实际父级，以免清除另一容器中节点的父指针。
            if (GetChildIndex(c) < 0)
                throw new ArgumentException(
                    $"node (id={c._id}) is not a child of container (id={_id})", nameof(c));

            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_remove_child(h, _id, c._id);
            if (rc != 0)
                throw new InvalidOperationException(
                    $"remove_child(parent={_id}, child={c._id}) failed (post-check race?)");
        }

        public Node GetChildAt(int i)
        {
            ThrowIfDisposed();
            var kids = MaterializeChildren();
            if ((uint)i >= (uint)kids.Count)
                throw new ArgumentOutOfRangeException(nameof(i), i,
                    $"index {i} out of range [0, {kids.Count})");
            return kids[i];
        }

        /// <summary>查找直接子节点的索引，找不到时返回 -1。</summary>
        public int GetChildIndex(Node c)
        {
            ThrowIfDisposed();
            RequireChildContext(c);

            var kids = MaterializeChildren();
            for (int i = 0; i < kids.Count; i++)
            {
                if (kids[i]._id == c._id) return i;
            }
            return -1;
        }

        /// <summary>将直接子节点移至新的零基索引。</summary>
        public void SetChildIndex(Node c, int i)
        {
            ThrowIfDisposed();
            if (c is null) throw new ArgumentNullException(nameof(c));
            c.ThrowIfDisposed();
            int n = ChildCount;
            if ((uint)i >= (uint)n)
                throw new ArgumentOutOfRangeException(nameof(i), i,
                    $"target index {i} out of range [0, {n - 1}]");

            RemoveChild(c);
            InsertChild(c, i);
        }

        public void SwapChildren(Node a, Node b)
        {
            ThrowIfDisposed();
            if (a is null) throw new ArgumentNullException(nameof(a));
            if (b is null) throw new ArgumentNullException(nameof(b));
            a.ThrowIfDisposed();
            b.ThrowIfDisposed();

            int ia = GetChildIndex(a), ib = GetChildIndex(b);
            if (ia < 0)
                throw new ArgumentException($"node (id={a._id}) is not a child of container (id={_id})", nameof(a));
            if (ib < 0)
                throw new ArgumentException($"node (id={b._id}) is not a child of container (id={_id})", nameof(b));
            if (ia == ib) return;

            // 先摘除高位子项，使低位索引仍然有效。
            int lower = Math.Min(ia, ib), upper = Math.Max(ia, ib);
            Node lowerChild = (ia < ib) ? a : b;
            Node upperChild = (ia < ib) ? b : a;

            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_remove_child(h, _id, upperChild._id);
            Native.yio_stage_remove_child(h, _id, lowerChild._id);
            InsertChild(upperChild, lower);
            InsertChild(lowerChild, upper);
        }

        public void SwapChildrenAt(int a, int b)
        {
            ThrowIfDisposed();
            Node ca = GetChildAt(a);
            Node cb = GetChildAt(b);
            SwapChildren(ca, cb);
        }
        /// <summary>重启子树中由 CSS 声明的动画，程序启动的动画继续播放。</summary>
        public void RestartAnimations()
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_restart_animations(h, _id);
        }

        /// <summary>以设计像素计的滚动位置，非滚动容器返回零向量。</summary>
        public YioVector2 ScrollPos
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                float x = 0f, y = 0f;
                Native.yio_stage_get_scroll_pos(h, _id, &x, &y);
                return new YioVector2(x, y);
            }
        }

        public void ScrollTo(YioVector2 p, ScrollBehavior b = ScrollBehavior.Smooth)
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_set_scroll_pos(h, _id, p.X, p.Y, (byte)(b == ScrollBehavior.Smooth ? 1 : 0));
        }

        /// <summary>已停靠的零基页码，无吸附点时为 -1。</summary>
        public int PageIndex
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                int idx = -1;
                Native.yio_stage_get_page_index(h, _id, &idx);
                return idx;
            }
        }

        /// <summary>页码会限制到有效吸附点范围，非吸附容器忽略调用。</summary>
        public void ScrollToPage(int index, ScrollBehavior b = ScrollBehavior.Smooth)
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_scroll_to_page(h, _id, index, (byte)(b == ScrollBehavior.Smooth ? 1 : 0));
        }

        [NonSerialized] Dictionary<Action<PageChangedEvent>, EventRegistration> _pageChangedBacking;
        public event Action<PageChangedEvent> PageChanged
        {
            add
            {
                if (value == null) return;
                if (_pageChangedBacking == null)
                    _pageChangedBacking = new Dictionary<Action<PageChangedEvent>, EventRegistration>();
                if (_pageChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlPageChangedEvent>(e => value(new PageChangedEvent { _container = this, _pageIndex = e.PageIndex }));
                _pageChangedBacking[value] = reg;
            }
            remove
            {
                if (_pageChangedBacking != null && _pageChangedBacking.TryGetValue(value, out var reg))
                {
                    _pageChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }
        [NonSerialized] Dictionary<Action<ScrollChangedEvent>, EventRegistration> _scrollHandlers;
        public event Action<ScrollChangedEvent> Scrolled
        {
            add
            {
                if (value == null) return;
                _scrollHandlers ??= new();
                if (_scrollHandlers.Remove(value, out var old)) old.Dispose();
                _scrollHandlers[value] = On<ScrollChangedEvent>(value);
            }
            remove
            {
                if (value != null && _scrollHandlers != null && _scrollHandlers.Remove(value, out var handler))
                    handler.Dispose();
            }
        }
        public UITemplate GetTemplate(string name)
        {
            ThrowIfDisposed();
            if (string.IsNullOrEmpty(name)) throw new ArgumentNullException(nameof(name));
            // 模板中的缩进也会生成文本节点，蓝图须取第一个元素子节点。
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte[] idb = Encoding.UTF8.GetBytes(name);
            ulong candidate;
            fixed (byte* p = idb)
                candidate = Native.yio_stage_find_node_by_id_in_subtree(h, _id, p, (nuint)idb.Length);
            const byte NodeKindTemplate = 18;
            const byte NodeKindTextNode = 1;
            if (candidate == RootSentinel)
                throw new UIContractException(
                    $"node with id '{name}' not found in scope of ({GetType().Name} id={_id}) (missing template)");
            byte kind = 0;
            Native.yio_stage_get_node_kind(h, candidate, &kind);
            if (kind != NodeKindTemplate)
                throw new UIContractException(
                    $"node with id '{name}' in scope of ({GetType().Name} id={_id}) is not a <template> " +
                    "(GetTemplate takes <template id> only)");
            int count = Native.yio_stage_get_child_count(h, candidate);
            ulong[] children = new ulong[Math.Max(count, 0)];
            ulong child = RootSentinel;
            fixed (ulong* cp = children)
                Native.yio_stage_get_children(h, candidate, cp, (nuint)children.Length);
            foreach (ulong c in children)
            {
                byte k = 0;
                Native.yio_stage_get_node_kind(h, c, &k);
                if (k == NodeKindTextNode) continue;
                child = c;
                break;
            }
            if (child == RootSentinel)
                throw new UIContractException(
                    $"<template id='{name}'> has no element child (fence requires exactly one role=listitem)");
            return new UITemplate(_ctx, child);
        }

        private List<Node> MaterializeChildren()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();

            int count = Native.yio_stage_get_child_count(h, _id);
            var list = new List<Node>(count > 0 ? count : 0);
            if (count <= 0) return list;

            ulong[] buf = new ulong[count];
            int written;
            fixed (ulong* bp = buf)
            {
                written = Native.yio_stage_get_children(h, _id, bp, (nuint)buf.Length);
            }
            if (written < 0) return list;
            if (written > buf.Length) written = buf.Length;

            for (int i = 0; i < written; i++)
            {
                list.Add(_ctx._registry.GetOrCreate(buf[i]));
            }
            return list;
        }

        private void ClearDirectChildrenFFI(StageHandle* stage)
        {
            int count = Native.yio_stage_get_child_count(stage, _id);
            if (count <= 0) return;
            var children = new ulong[count];
            fixed (ulong* buffer = children)
                count = Native.yio_stage_get_children(stage, _id, buffer, (nuint)count);
            for (int i = 0; i < count; i++)
                Native.yio_stage_remove_node(stage, children[i]);
            _ctx.PumpRemovedNodes();
        }

        static void AppendDescendantText(Container root, StringBuilder sb)
        {
            foreach (Node child in root.Children)
            {
                if (child is TextNode tn) sb.Append(tn.Text);
                else if (child is Container c) AppendDescendantText(c, sb);
            }
        }

    }

    public sealed class AbsolutePanel : Container
    {
        internal AbsolutePanel(UIContext ctx, ulong id) : base(ctx, id) { }
    }

    public unsafe class TextNode : Node
    {
        internal TextNode(UIContext ctx, ulong id) : base(ctx, id) { }

        public string Text
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                return TextControlFFI.ReadText(h, _id,
                    (hp, buf, cap, len) => Native.yio_stage_get_node_text(hp, _id, buf, cap, len));
            }
            set
            {
                ThrowIfDisposed();
                string v = value ?? "";
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                byte[] b = Encoding.UTF8.GetBytes(v);
                fixed (byte* p = b)
                {
                    _ = Native.yio_stage_set_text(h, _id, p, (nuint)b.Length);
                }
            }
        }
    }
    public unsafe class Image : Node
    {
        internal Image(UIContext ctx, ulong id) : base(ctx, id) { }

        /// <summary>工作区内的图片路径。更换路径后将在图集中重新定位。</summary>
        public string Src
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                return TextControlFFI.ReadText(h, _id,
                    (hp, buf, cap, len) => Native.yio_stage_get_src(hp, _id, buf, cap, len));
            }
            set
            {
                ThrowIfDisposed();
                string v = value ?? "";
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                byte[] b = Encoding.UTF8.GetBytes(v);
                fixed (byte* p = b)
                {
                    _ = Native.yio_stage_set_src(h, _id, p, (nuint)b.Length);
                }
            }
        }
    }

    public class TextElement : Container
    {
        internal TextElement(UIContext ctx, ulong id) : base(ctx, id) { }
    }

    /// <summary>富文本中的链接。游戏可根据 Href 处理点击。</summary>
    public unsafe class Link : Container
    {
        internal Link(UIContext ctx, ulong id) : base(ctx, id) { }

        /// <summary>打包时记录的链接标识，其含义由游戏解释。</summary>
        public string Href
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                string v = TextControlFFI.ReadTextOrNull(h, _id,
                    (hp, buf, cap, len) => Native.yio_stage_get_link_href(hp, _id, buf, cap, len));
                if (v == null)
                    throw new UIContractException(
                        $"Href 仅 Link 节点可读（node {_id} 非 Link 或无 href 条目）");
                return v;
            }
        }

        public event Action Clicked
        {
            add => AddClick(value);
            remove => RemoveClick(value);
        }
    }

    public class ListItem : Container
    {
        internal ListItem(UIContext ctx, ulong id) : base(ctx, id) { }
        // 每次绑定复用行时更新，行节点的身份不随数据索引变化。
        internal int _index;
        public int Index => _index;
    }

    public unsafe class Button : Container
    {
        internal Button(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }
        void SetNodeDisabled(bool v) { StageHandle* h = (StageHandle*)_ctx._stage.ToPointer(); Native.yio_stage_set_node_disabled(h, _id, v); }
        bool GetNodeDisabled() { StageHandle* h = (StageHandle*)_ctx._stage.ToPointer(); byte b = 0; Native.yio_stage_get_node_disabled(h, _id, &b); return b != 0; }

        public event Action Clicked
        {
            add => AddClick(value);
            remove => RemoveClick(value);
        }
    }

    internal static unsafe class TextControlFFI
    {
        internal static string GetControlText(StageHandle* h, ulong id) =>
            ReadText(h, id, (hp, buf, cap, len) => Native.yio_stage_get_control_text(hp, id, buf, cap, len));

        internal static void SetControlText(StageHandle* h, ulong id, string v)
        {
            byte[] b = Encoding.UTF8.GetBytes(v ?? "");
            fixed (byte* bp = b)
            {
                int rc = Native.yio_stage_set_control_text(h, id, bp, (nuint)b.Length);
                if (rc != 0) throw new InvalidOperationException($"set_control_text failed (node {id})");
            }
        }

        internal static string GetControlPlaceholder(StageHandle* h, ulong id) =>
            ReadText(h, id, (hp, buf, cap, len) => Native.yio_stage_get_control_placeholder(hp, id, buf, cap, len));

        internal static void SetControlPlaceholder(StageHandle* h, ulong id, string v)
        {
            byte[] b = Encoding.UTF8.GetBytes(v ?? "");
            fixed (byte* bp = b)
            {
                int rc = Native.yio_stage_set_control_placeholder(h, id, bp, (nuint)b.Length);
                if (rc != 0) throw new InvalidOperationException($"set_control_placeholder failed (node {id})");
            }
        }

        internal static TextSelection GetSelection(StageHandle* h, ulong id)
        {
            nuint start = 0, end = 0;
            int rc = Native.yio_stage_get_selection(h, id, &start, &end);
            if (rc != 0) throw new InvalidOperationException($"get_selection failed (node {id})");
            return new TextSelection((int)start, (int)end);
        }

        internal static void SetSelection(StageHandle* h, ulong id, int anchor, int cursor)
        {
            int rc = Native.yio_stage_set_selection(h, id, (nuint)anchor, (nuint)cursor);
            if (rc != 0) throw new InvalidOperationException($"set_selection failed (node {id})");
        }

        internal static void SetControlReadonly(StageHandle* h, ulong id, bool v)
        {
            int rc = Native.yio_stage_set_control_readonly(h, id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_readonly failed (node {id})");
        }

        internal static bool GetControlReadonly(StageHandle* h, ulong id)
        {
            byte b = 0;
            int rc = Native.yio_stage_get_control_readonly(h, id, &b);
            if (rc != 0) throw new InvalidOperationException($"get_control_readonly failed (node {id}, non-text?)");
            return b != 0;
        }

        internal static void SetNodeDisabled(StageHandle* h, ulong id, bool v)
        {
            Native.yio_stage_set_node_disabled(h, id, v);
        }

        internal static void SetControlMaxLength(StageHandle* h, ulong id, int v)
        {
            // 在转为无符号长度前拒绝负值。
            if (v < 0)
                throw new ArgumentOutOfRangeException(nameof(v), v, "MaxLength must be >= 0 (0 = unlimited)");
            int rc = Native.yio_stage_set_control_maxlength(h, id, (nuint)v);
            if (rc != 0) throw new InvalidOperationException($"set_control_maxlength failed (node {id})");
        }

        internal static int GetControlMaxLength(StageHandle* h, ulong id)
        {
            nuint v = 0;
            int rc = Native.yio_stage_get_control_maxlength(h, id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_maxlength failed (node {id}, non-text?)");
            return (int)v;
        }

        internal static bool GetNodeDisabled(StageHandle* h, ulong id)
        {
            byte b = 0;
            Native.yio_stage_get_node_disabled(h, id, &b);
            return b != 0;
        }

        // 先用栈缓冲读取 UTF-8，容量不足时按原生端返回的字节数重试。
        internal static string ReadText(StageHandle* h, ulong id, ReadTextFn fn)
        {
            nuint needed = 0;
            Span<byte> stackBuf = stackalloc byte[256];
            fixed (byte* sbp = stackBuf)
            {
                int rc = fn(h, sbp, (nuint)stackBuf.Length, &needed);
                if (rc == 0) return Encoding.UTF8.GetString(stackBuf.Slice(0, (int)needed));
                if (rc != -2) throw new InvalidOperationException($"read text failed rc={rc} (node {id})");
            }
            byte[] heapBuf = new byte[(int)needed];
            fixed (byte* hbp = heapBuf)
            {
                nuint written = 0;
                int rc = fn(h, hbp, (nuint)heapBuf.Length, &written);
                if (rc != 0) throw new InvalidOperationException($"read text retry failed rc={rc} (node {id})");
                return Encoding.UTF8.GetString(heapBuf, 0, (int)written);
            }
        }

        // 返回码 1 表示语义上的空值，例如下拉框尚无可选项。
        internal static string ReadTextOrNull(StageHandle* h, ulong id, ReadTextFn fn)
        {
            nuint needed = 0;
            Span<byte> stackBuf = stackalloc byte[256];
            fixed (byte* sbp = stackBuf)
            {
                int rc = fn(h, sbp, (nuint)stackBuf.Length, &needed);
                if (rc == 1) return null;
                if (rc == 0) return Encoding.UTF8.GetString(stackBuf.Slice(0, (int)needed));
                if (rc != -2) throw new InvalidOperationException($"read text failed rc={rc} (node {id})");
            }
            byte[] heapBuf = new byte[(int)needed];
            fixed (byte* hbp = heapBuf)
            {
                nuint written = 0;
                int rc = fn(h, hbp, (nuint)heapBuf.Length, &written);
                if (rc == 1) return null;
                if (rc != 0) throw new InvalidOperationException($"read text retry failed rc={rc} (node {id})");
                return Encoding.UTF8.GetString(heapBuf, 0, (int)written);
            }
        }

        internal delegate int ReadTextFn(StageHandle* h, byte* buf, nuint cap, nuint* outLen);
    }

    public unsafe class TextField : Node
    {
        internal TextField(UIContext ctx, ulong id) : base(ctx, id) { }

        // 程序设置会替换整个文本、将光标移到末尾。只读控件同样可写。
        public string Value
        {
            get { ThrowIfDisposed(); return GetControlText(); }
            set { ThrowIfDisposed(); SetControlText(value); }
        }
        public string Placeholder
        {
            get { ThrowIfDisposed(); return GetControlPlaceholder(); }
            set { ThrowIfDisposed(); SetControlPlaceholder(value); }
        }
        // 以 UTF-8 字节表示的半开区间，空选区两端相等。
        public TextSelection Selection
        {
            get { ThrowIfDisposed(); return GetSelection(); }
            set { ThrowIfDisposed(); SetSelection(value.Start, value.End); }
        }
        // 限制用户编辑，保留程序设置 Value 的能力。
        public bool ReadOnly
        {
            set { ThrowIfDisposed(); SetControlReadonly(value); }
            get { ThrowIfDisposed(); return GetControlReadonly(); }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }
        // 后续输入的字符数上限，0 表示不限。调整上限保留现有文本。
        public int MaxLength
        {
            get { ThrowIfDisposed(); return TextControlFFI.GetControlMaxLength(Handle(), _id); }
            set { ThrowIfDisposed(); TextControlFFI.SetControlMaxLength(Handle(), _id, value); }
        }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<string>>, EventRegistration> _valueChangedBacking;
        public event Action<ValueChangedEvent<string>> ValueChanged
        {
            add
            {
                if (value == null) return;
                if (_valueChangedBacking == null)
                    _valueChangedBacking = new Dictionary<Action<ValueChangedEvent<string>>, EventRegistration>();
                if (_valueChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlValueChangedEvent>(e =>
                    value(new ValueChangedEvent<string> { _newValue = GetControlText() }));
                _valueChangedBacking[value] = reg;
            }
            remove
            {
                if (_valueChangedBacking != null && _valueChangedBacking.TryGetValue(value, out var reg))
                {
                    _valueChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        // 单行框按回车时提交当前文本。
        [NonSerialized] Dictionary<Action<string>, EventRegistration> _submittedBacking;
        public event Action<string> Submitted
        {
            add
            {
                if (value == null) return;
                if (_submittedBacking == null)
                    _submittedBacking = new Dictionary<Action<string>, EventRegistration>();
                if (_submittedBacking.ContainsKey(value)) return;
                var reg = On<ControlSubmittedEvent>(e => value(GetControlText()));
                _submittedBacking[value] = reg;
            }
            remove
            {
                if (_submittedBacking != null && _submittedBacking.TryGetValue(value, out var reg))
                {
                    _submittedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        StageHandle* Handle() => (StageHandle*)_ctx._stage.ToPointer();
        string GetControlText() => TextControlFFI.GetControlText(Handle(), _id);
        void SetControlText(string v) => TextControlFFI.SetControlText(Handle(), _id, v);
        string GetControlPlaceholder() => TextControlFFI.GetControlPlaceholder(Handle(), _id);
        void SetControlPlaceholder(string v) => TextControlFFI.SetControlPlaceholder(Handle(), _id, v);
        TextSelection GetSelection() => TextControlFFI.GetSelection(Handle(), _id);
        void SetSelection(int anchor, int cursor) => TextControlFFI.SetSelection(Handle(), _id, anchor, cursor);
        void SetControlReadonly(bool v) => TextControlFFI.SetControlReadonly(Handle(), _id, v);
        bool GetControlReadonly() => TextControlFFI.GetControlReadonly(Handle(), _id);
        void SetNodeDisabled(bool v) => TextControlFFI.SetNodeDisabled(Handle(), _id, v);
        bool GetNodeDisabled() => TextControlFFI.GetNodeDisabled(Handle(), _id);
    }

    public unsafe class NumberField : Node
    {
        internal NumberField(UIContext ctx, ulong id) : base(ctx, id) { }

        // 输入值按范围和步长调整。
        public float Value
        {
            get { ThrowIfDisposed(); return GetNumberValue(); }
            set { ThrowIfDisposed(); SetNumberValue(value); }
        }
        public float Min { get { ThrowIfDisposed(); return GetControlMin(); } set { ThrowIfDisposed(); SetControlMin(value); } }
        public float Max { get { ThrowIfDisposed(); return GetControlMax(); } set { ThrowIfDisposed(); SetControlMax(value); } }
        public float Step { get { ThrowIfDisposed(); return GetControlStep(); } set { ThrowIfDisposed(); SetControlStep(value); } }
        public bool ReadOnly
        {
            set { ThrowIfDisposed(); SetControlReadonly(value); }
            get { ThrowIfDisposed(); return GetControlReadonly(); }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<float>>, EventRegistration> _valueChangedBacking;
        public event Action<ValueChangedEvent<float>> ValueChanged
        {
            add
            {
                if (value == null) return;
                if (_valueChangedBacking == null)
                    _valueChangedBacking = new Dictionary<Action<ValueChangedEvent<float>>, EventRegistration>();
                if (_valueChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlValueChangedEvent>(e => value(new ValueChangedEvent<float> { _newValue = e.Value }));
                _valueChangedBacking[value] = reg;
            }
            remove
            {
                if (_valueChangedBacking != null && _valueChangedBacking.TryGetValue(value, out var reg))
                {
                    _valueChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        float GetNumberValue()
        {
            StageHandle* h = Handle();
            float v = 0f; int rc = Native.yio_stage_get_number_value(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_number_value failed (node {_id})");
            return v;
        }
        void SetNumberValue(float v)
        {
            StageHandle* h = Handle();
            int rc = Native.yio_stage_set_number_value(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_number_value failed (node {_id})");
        }
        StageHandle* Handle() => (StageHandle*)_ctx._stage.ToPointer();
        void SetControlReadonly(bool v) => TextControlFFI.SetControlReadonly(Handle(), _id, v);
        bool GetControlReadonly() => TextControlFFI.GetControlReadonly(Handle(), _id);
        void SetNodeDisabled(bool v) => TextControlFFI.SetNodeDisabled(Handle(), _id, v);
        bool GetNodeDisabled() => TextControlFFI.GetNodeDisabled(Handle(), _id);
        float GetControlMin()
        {
            StageHandle* h = Handle();
            float v = 0f; int rc = Native.yio_stage_get_control_min(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_min failed (node {_id})");
            return v;
        }
        float GetControlMax()
        {
            StageHandle* h = Handle();
            float v = 0f; int rc = Native.yio_stage_get_control_max(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_max failed (node {_id})");
            return v;
        }
        float GetControlStep()
        {
            StageHandle* h = Handle();
            float v = 0f; int rc = Native.yio_stage_get_control_step(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_step failed (node {_id})");
            return v;
        }
        void SetControlMin(float v)
        {
            StageHandle* h = Handle();
            int rc = Native.yio_stage_set_control_min(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_min failed (node {_id})");
        }
        void SetControlMax(float v)
        {
            StageHandle* h = Handle();
            int rc = Native.yio_stage_set_control_max(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_max failed (node {_id})");
        }
        void SetControlStep(float v)
        {
            StageHandle* h = Handle();
            int rc = Native.yio_stage_set_control_step(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_step failed (node {_id})");
        }
    }

    public unsafe class Slider : Node
    {
        internal Slider(UIContext ctx, ulong id) : base(ctx, id) { }

        public float Value
        {
            get { ThrowIfDisposed(); return GetControlValue(); }
            set { ThrowIfDisposed(); SetControlValue(value); }
        }
        public float Min
        {
            get { ThrowIfDisposed(); return GetControlMin(); }
            set { ThrowIfDisposed(); SetControlMin(value); }
        }
        public float Max
        {
            get { ThrowIfDisposed(); return GetControlMax(); }
            set { ThrowIfDisposed(); SetControlMax(value); }
        }
        public float Step
        {
            get { ThrowIfDisposed(); return GetControlStep(); }
            set { ThrowIfDisposed(); SetControlStep(value); }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }

        // 拖动过程中随数值变化触发。
        [NonSerialized] Dictionary<Action<ValueChangedEvent<float>>, EventRegistration> _valueChangedBacking;
        public event Action<ValueChangedEvent<float>> ValueChanged
        {
            add
            {
                if (value == null) return;
                if (_valueChangedBacking == null)
                    _valueChangedBacking = new Dictionary<Action<ValueChangedEvent<float>>, EventRegistration>();
                if (_valueChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlValueChangedEvent>(e => value(new ValueChangedEvent<float> { _newValue = e.Value }));
                _valueChangedBacking[value] = reg;
            }
            remove
            {
                if (_valueChangedBacking != null && _valueChangedBacking.TryGetValue(value, out var reg))
                {
                    _valueChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        // 用户结束拖动时提交最终值。
        [NonSerialized] Dictionary<Action<float>, EventRegistration> _changeCommittedBacking;
        public event Action<float> ChangeCommitted
        {
            add
            {
                if (value == null) return;
                if (_changeCommittedBacking == null)
                    _changeCommittedBacking = new Dictionary<Action<float>, EventRegistration>();
                if (_changeCommittedBacking.ContainsKey(value)) return;
                var reg = On<ControlChangeCommittedEvent>(e => value(e.Value));
                _changeCommittedBacking[value] = reg;
            }
            remove
            {
                if (_changeCommittedBacking != null && _changeCommittedBacking.TryGetValue(value, out var reg))
                {
                    _changeCommittedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        float GetControlValue()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            float v = 0f; int rc = Native.yio_stage_get_control_value(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_value failed (node {_id})");
            return v;
        }
        void SetControlValue(float v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_value(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_value failed (node {_id})");
        }
        float GetControlMin()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            float v = 0f; int rc = Native.yio_stage_get_control_min(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_min failed (node {_id})");
            return v;
        }
        void SetControlMin(float v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_min(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_min failed (node {_id})");
        }
        float GetControlMax()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            float v = 0f; int rc = Native.yio_stage_get_control_max(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_max failed (node {_id})");
            return v;
        }
        void SetControlMax(float v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_max(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_max failed (node {_id})");
        }
        float GetControlStep()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            float v = 0f; int rc = Native.yio_stage_get_control_step(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_step failed (node {_id})");
            return v;
        }
        void SetControlStep(float v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_step(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_step failed (node {_id})");
        }
        void SetNodeDisabled(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_set_node_disabled(h, _id, v);
        }
        bool GetNodeDisabled()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte b = 0;
            Native.yio_stage_get_node_disabled(h, _id, &b);
            return b != 0;
        }
    }

    public unsafe class Toggle : Node
    {
        internal Toggle(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool IsChecked
        {
            get { ThrowIfDisposed(); return GetControlChecked(); }
            set { ThrowIfDisposed(); SetControlChecked(value); }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<bool>>, EventRegistration> _checkedChangedBacking;
        public event Action<ValueChangedEvent<bool>> CheckedChanged
        {
            add
            {
                if (value == null) return;
                if (_checkedChangedBacking == null)
                    _checkedChangedBacking = new Dictionary<Action<ValueChangedEvent<bool>>, EventRegistration>();
                if (_checkedChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlCheckedChangedEvent>(e => value(new ValueChangedEvent<bool> { _newValue = e.Checked }));
                _checkedChangedBacking[value] = reg;
            }
            remove
            {
                if (_checkedChangedBacking != null && _checkedChangedBacking.TryGetValue(value, out var reg))
                {
                    _checkedChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        bool GetControlChecked()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            bool v = false; int rc = Native.yio_stage_get_control_checked(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_checked failed (node {_id})");
            return v;
        }
        void SetControlChecked(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_checked(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_checked failed (node {_id})");
        }
        void SetNodeDisabled(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_set_node_disabled(h, _id, v);
        }
        bool GetNodeDisabled()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte b = 0;
            Native.yio_stage_get_node_disabled(h, _id, &b);
            return b != 0;
        }
    }

    public unsafe class RadioButton : Node
    {
        internal RadioButton(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool IsChecked
        {
            get { ThrowIfDisposed(); return GetControlChecked(); }
            set { ThrowIfDisposed(); SetControlChecked(value); }
        }
        // 单选分组名，同名按钮互斥。
        public string Name
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                return TextControlFFI.ReadText(h, _id,
                    (hp, buf, cap, len) => Native.yio_stage_get_radio_name(hp, _id, buf, cap, len));
            }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<bool>>, EventRegistration> _checkedChangedBacking;
        public event Action<ValueChangedEvent<bool>> CheckedChanged
        {
            add
            {
                if (value == null) return;
                if (_checkedChangedBacking == null)
                    _checkedChangedBacking = new Dictionary<Action<ValueChangedEvent<bool>>, EventRegistration>();
                if (_checkedChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlCheckedChangedEvent>(e => value(new ValueChangedEvent<bool> { _newValue = e.Checked }));
                _checkedChangedBacking[value] = reg;
            }
            remove
            {
                if (_checkedChangedBacking != null && _checkedChangedBacking.TryGetValue(value, out var reg))
                {
                    _checkedChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        bool GetControlChecked()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            bool v = false; int rc = Native.yio_stage_get_control_checked(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_checked failed (node {_id})");
            return v;
        }
        void SetControlChecked(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_checked(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_checked failed (node {_id})");
        }
        void SetNodeDisabled(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_set_node_disabled(h, _id, v);
        }
        bool GetNodeDisabled()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte b = 0;
            Native.yio_stage_get_node_disabled(h, _id, &b);
            return b != 0;
        }
    }

    public unsafe class TextArea : Node
    {
        internal TextArea(UIContext ctx, ulong id) : base(ctx, id) { }

        public string Value
        {
            get { ThrowIfDisposed(); return GetControlText(); }
            set { ThrowIfDisposed(); SetControlText(value); }
        }
        public string Placeholder
        {
            get { ThrowIfDisposed(); return GetControlPlaceholder(); }
            set { ThrowIfDisposed(); SetControlPlaceholder(value); }
        }
        public TextSelection Selection
        {
            get { ThrowIfDisposed(); return GetSelection(); }
            set { ThrowIfDisposed(); SetSelection(value.Start, value.End); }
        }
        public bool ReadOnly
        {
            set { ThrowIfDisposed(); SetControlReadonly(value); }
            get { ThrowIfDisposed(); return GetControlReadonly(); }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }
        // 后续输入的字符数上限，0 表示不限。调整上限保留现有文本。
        public int MaxLength
        {
            get { ThrowIfDisposed(); return TextControlFFI.GetControlMaxLength(Handle(), _id); }
            set { ThrowIfDisposed(); TextControlFFI.SetControlMaxLength(Handle(), _id, value); }
        }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<string>>, EventRegistration> _valueChangedBacking;
        public event Action<ValueChangedEvent<string>> ValueChanged
        {
            add
            {
                if (value == null) return;
                if (_valueChangedBacking == null)
                    _valueChangedBacking = new Dictionary<Action<ValueChangedEvent<string>>, EventRegistration>();
                if (_valueChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlValueChangedEvent>(e =>
                    value(new ValueChangedEvent<string> { _newValue = GetControlText() }));
                _valueChangedBacking[value] = reg;
            }
            remove
            {
                if (_valueChangedBacking != null && _valueChangedBacking.TryGetValue(value, out var reg))
                {
                    _valueChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        StageHandle* Handle() => (StageHandle*)_ctx._stage.ToPointer();
        string GetControlText() => TextControlFFI.GetControlText(Handle(), _id);
        void SetControlText(string v) => TextControlFFI.SetControlText(Handle(), _id, v);
        string GetControlPlaceholder() => TextControlFFI.GetControlPlaceholder(Handle(), _id);
        void SetControlPlaceholder(string v) => TextControlFFI.SetControlPlaceholder(Handle(), _id, v);
        TextSelection GetSelection() => TextControlFFI.GetSelection(Handle(), _id);
        void SetSelection(int anchor, int cursor) => TextControlFFI.SetSelection(Handle(), _id, anchor, cursor);
        void SetControlReadonly(bool v) => TextControlFFI.SetControlReadonly(Handle(), _id, v);
        bool GetControlReadonly() => TextControlFFI.GetControlReadonly(Handle(), _id);
        void SetNodeDisabled(bool v) => TextControlFFI.SetNodeDisabled(Handle(), _id, v);
        bool GetNodeDisabled() => TextControlFFI.GetNodeDisabled(Handle(), _id);
    }

    public unsafe class Dropdown : Node
    {
        internal Dropdown(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool IsOpen
        {
            get
            {
                ThrowIfDisposed();
                byte open = 0;
                if (Native.yio_stage_get_dropdown_open(Handle(), _id, &open) != 0)
                    throw new InvalidOperationException($"get_dropdown_open failed (node {_id})");
                return open != 0;
            }
        }

        public int SelectedIndex
        {
            get { ThrowIfDisposed(); return (int)GetDropdownSelectedIndex(); }
            set { ThrowIfDisposed(); SetDropdownSelectedIndex((uint)value); }
        }
        // 优先读取选项的 value 属性，省略时使用其文本。没有选项时为 null。
        public string SelectedValue
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                return TextControlFFI.ReadTextOrNull(h, _id,
                    (hp, buf, cap, len) => Native.yio_stage_get_dropdown_selected_value(hp, _id, buf, cap, len));
            }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }

        [NonSerialized] Dictionary<Action<SelectionChangedEvent>, EventRegistration> _selectionChangedBacking;
        public event Action<SelectionChangedEvent> SelectionChanged
        {
            add
            {
                if (value == null) return;
                if (_selectionChangedBacking == null)
                    _selectionChangedBacking = new Dictionary<Action<SelectionChangedEvent>, EventRegistration>();
                if (_selectionChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlSelectionChangedEvent>(e =>
                {
                    string nv = null;
                    try { nv = SelectedValue; } catch (InvalidOperationException) { }
                    value(new SelectionChangedEvent { _oldIndex = -1, _newIndex = e.NewIndex, _newValue = nv });
                });
                _selectionChangedBacking[value] = reg;
            }
            remove
            {
                if (_selectionChangedBacking != null && _selectionChangedBacking.TryGetValue(value, out var reg))
                {
                    _selectionChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        StageHandle* Handle() => (StageHandle*)_ctx._stage.ToPointer();
        uint GetDropdownSelectedIndex()
        {
            StageHandle* h = Handle();
            uint v = 0; int rc = Native.yio_stage_get_dropdown_selected_index(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_dropdown_selected_index failed (node {_id})");
            return v;
        }
        void SetDropdownSelectedIndex(uint v)
        {
            StageHandle* h = Handle();
            int rc = Native.yio_stage_set_dropdown_selected_index(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_dropdown_selected_index failed (node {_id})");
        }
        void SetNodeDisabled(bool v)
        {
            StageHandle* h = Handle();
            Native.yio_stage_set_node_disabled(h, _id, v);
        }
        bool GetNodeDisabled()
        {
            StageHandle* h = Handle();
            byte b = 0;
            Native.yio_stage_get_node_disabled(h, _id, &b);
            return b != 0;
        }
    }

    public unsafe class OptionItem : Container
    {
        internal OptionItem(UIContext ctx, ulong id) : base(ctx, id) { }

        // 已声明的 value 优先，否则使用选项文本。
        public string Value
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                return TextControlFFI.ReadText(h, _id,
                    (hp, buf, cap, len) => Native.yio_stage_get_option_value(hp, _id, buf, cap, len));
            }
        }
        // 选中状态由所属下拉框的选中索引决定。
        public bool Selected
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                int rc = Native.yio_stage_is_option_selected(h, _id);
                if (rc < 0)
                    throw new InvalidOperationException($"is_option_selected failed (node {_id}: not an option / no dropdown ancestor)");
                return rc == 1;
            }
        }
        /// <summary>所属下拉框内的零基声明顺序。</summary>
        public int Index
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                int idx = Native.yio_stage_get_option_index(h, _id);
                if (idx < 0)
                    throw new InvalidOperationException($"get_option_index failed (node {_id}: not an option / no dropdown ancestor)");
                return idx;
            }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }

        StageHandle* Handle() => (StageHandle*)_ctx._stage.ToPointer();
        void SetNodeDisabled(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_set_node_disabled(h, _id, v);
        }
        bool GetNodeDisabled()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte b = 0;
            Native.yio_stage_get_node_disabled(h, _id, &b);
            return b != 0;
        }
    }

    /// <summary>插槽在打包时展开，正常实例化的组件中没有独立插槽节点。</summary>
    public class Slot : Container
    {
        internal Slot(UIContext ctx, ulong id) : base(ctx, id) { }
    }

    public unsafe class CustomElement : Container
    {
        protected internal CustomElement(UIContext ctx, ulong id) : base(ctx, id) { }

        /// <summary>源页面中的自定义标签名。</summary>
        public string Tag
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                return TextControlFFI.ReadText(h, _id,
                    (hp, buf, cap, len) => Native.yio_stage_get_custom_tag(hp, _id, buf, cap, len));
            }
        }

        /// <summary>工厂完成构造后调用，可在这里连接子节点和事件。</summary>
        protected virtual void OnConnected() { }

        /// <summary>节点销毁后调用一次，用于释放组件持有的资源或外部订阅。</summary>
        protected virtual void OnDisconnected() { }

        internal void FireConnected() => OnConnected();
        internal void FireDisconnected() => OnDisconnected();
    }

    public unsafe class TabList : Container
    {
        internal TabList(UIContext ctx, ulong id) : base(ctx, id) { }

        public int SelectedIndex
        {
            get { ThrowIfDisposed(); return (int)GetTabListSelectedIndex(); }
            set { ThrowIfDisposed(); SetTabListSelectedIndex((uint)value); }
        }
        // 手动模式下方向键只移动焦点，Enter 或空格激活选项。
        public TabActivation Activation
        {
            get { ThrowIfDisposed(); return GetTabActivation() ? TabActivation.Manual : TabActivation.Automatic; }
            set { ThrowIfDisposed(); SetTabActivation(value == TabActivation.Manual); }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }

        [NonSerialized] Dictionary<Action<SelectionChangedEvent>, EventRegistration> _selectionChangedBacking;
        public event Action<SelectionChangedEvent> SelectionChanged
        {
            add
            {
                if (value == null) return;
                if (_selectionChangedBacking == null)
                    _selectionChangedBacking = new Dictionary<Action<SelectionChangedEvent>, EventRegistration>();
                if (_selectionChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlSelectionChangedEvent>(e => value(new SelectionChangedEvent { _oldIndex = -1, _newIndex = e.NewIndex }));
                _selectionChangedBacking[value] = reg;
            }
            remove
            {
                if (_selectionChangedBacking != null && _selectionChangedBacking.TryGetValue(value, out var reg))
                {
                    _selectionChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }

        StageHandle* Handle() => (StageHandle*)_ctx._stage.ToPointer();
        uint GetTabListSelectedIndex()
        {
            StageHandle* h = Handle();
            uint v = 0; int rc = Native.yio_stage_get_tablist_selected_index(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_tablist_selected_index failed (node {_id})");
            return v;
        }
        void SetTabListSelectedIndex(uint v)
        {
            StageHandle* h = Handle();
            int rc = Native.yio_stage_set_tablist_selected_index(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_tablist_selected_index failed (node {_id})");
        }
        bool GetTabActivation()
        {
            StageHandle* h = Handle();
            byte b = 0; int rc = Native.yio_stage_get_tab_activation(h, _id, &b);
            if (rc != 0) throw new InvalidOperationException($"get_tab_activation failed (node {_id})");
            return b != 0;
        }
        void SetTabActivation(bool manual)
        {
            StageHandle* h = Handle();
            int rc = Native.yio_stage_set_tab_activation(h, _id, manual);
            if (rc != 0) throw new InvalidOperationException($"set_tab_activation failed (node {_id})");
        }
        void SetNodeDisabled(bool v)
        {
            StageHandle* h = Handle();
            Native.yio_stage_set_node_disabled(h, _id, v);
        }
        bool GetNodeDisabled()
        {
            StageHandle* h = Handle();
            byte b = 0;
            Native.yio_stage_get_node_disabled(h, _id, &b);
            return b != 0;
        }
    }

    public unsafe class Tab : Container
    {
        internal Tab(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool Selected
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                int rc = Native.yio_stage_is_tab_selected(h, _id);
                if (rc < 0)
                    throw new InvalidOperationException($"is_tab_selected failed (node {_id}: not a tab / no tablist ancestor)");
                return rc == 1;
            }
        }
        public bool Disabled { set { ThrowIfDisposed(); SetNodeDisabled(value); } get { ThrowIfDisposed(); return GetNodeDisabled(); } }

        StageHandle* Handle() => (StageHandle*)_ctx._stage.ToPointer();
        void SetNodeDisabled(bool v)
        {
            StageHandle* h = Handle();
            Native.yio_stage_set_node_disabled(h, _id, v);
        }
        bool GetNodeDisabled()
        {
            StageHandle* h = Handle();
            byte b = 0;
            Native.yio_stage_get_node_disabled(h, _id, &b);
            return b != 0;
        }
    }

    public unsafe class Tree : Container
    {
        internal Tree(UIContext ctx, ulong id) : base(ctx, id) { }

        /// <summary>返回当前选中项，没有选中项时为 null。设置值须属于此树。</summary>
        public TreeItem SelectedItem
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                ulong item = 0;
                int rc = Native.yio_stage_get_tree_selected(h, _id, &item);
                if (rc < 0)
                    throw new InvalidOperationException($"get_tree_selected failed (node {_id}: not a tree)");
                if (rc == 1 || item == 0) return null;
                return (TreeItem)_ctx._registry.GetOrCreate(item);
            }
            set
            {
                ThrowIfDisposed();
                if (value == null) throw new ArgumentNullException("value");
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                int rc = Native.yio_stage_set_tree_selected(h, _id, value._id);
                if (rc != 0)
                    throw new InvalidOperationException($"set_tree_selected failed (node {_id}: item {value._id} not in this tree)");
            }
        }

        /// <summary>展开全部分支，程序设置不触发展开事件。</summary>
        public void ExpandAll() { SetAllExpanded(true); }
        /// <summary>折叠全部分支，程序设置不触发展开事件。</summary>
        public void CollapseAll() { SetAllExpanded(false); }
        void SetAllExpanded(bool expanded)
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_tree_set_all_expanded(h, _id, expanded ? (byte)1 : (byte)0);
            if (rc != 0)
                throw new InvalidOperationException($"tree_set_all_expanded failed (node {_id})");
        }

        [NonSerialized] Dictionary<Action<TreeSelectionChangedEvent>, EventRegistration> _selectionChangedBacking;
        public event Action<TreeSelectionChangedEvent> SelectionChanged
        {
            add
            {
                if (value == null) return;
                if (_selectionChangedBacking == null)
                    _selectionChangedBacking = new Dictionary<Action<TreeSelectionChangedEvent>, EventRegistration>();
                if (_selectionChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlSelectionChangedEvent>(e => value(new TreeSelectionChangedEvent { _tree = this }));
                _selectionChangedBacking[value] = reg;
            }
            remove
            {
                if (_selectionChangedBacking != null && _selectionChangedBacking.TryGetValue(value, out var reg))
                {
                    _selectionChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }
    }

    public sealed class TreeSelectionChangedEvent
    {
        internal Tree _tree;
        public Tree Tree { get { return _tree; } }
        public TreeItem SelectedItem { get { return _tree.SelectedItem; } }
    }

    public unsafe class TreeItem : Container
    {
        internal TreeItem(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool IsBranch
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                byte b = 0;
                int rc = Native.yio_stage_get_treeitem_expanded(h, _id, &b);
                return rc == 0;
            }
        }

        /// <summary>仅分支有展开状态，读写叶节点时抛出 InvalidOperationException。</summary>
        public bool Expanded
        {
            get
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                byte b = 0;
                int rc = Native.yio_stage_get_treeitem_expanded(h, _id, &b);
                if (rc != 0)
                    throw new InvalidOperationException($"get_treeitem_expanded failed (node {_id}: leaf has no expansion)");
                return b != 0;
            }
            set
            {
                ThrowIfDisposed();
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                int rc = Native.yio_stage_set_treeitem_expanded(h, _id, value ? (byte)1 : (byte)0);
                if (rc != 0)
                    throw new InvalidOperationException($"set_treeitem_expanded failed (node {_id}: leaf has no expansion)");
            }
        }

        public bool Selected
        {
            get
            {
                ThrowIfDisposed();
                Tree owner = OwnerTree();
                return owner != null && owner.SelectedItem != null && owner.SelectedItem._id == _id;
            }
        }

        /// <summary>以顶层条目为 1 计算树内层级。</summary>
        public int Level
        {
            get
            {
                ThrowIfDisposed();
                int level = 1;
                Node cur = Parent;
                for (int i = 0; i < 100000 && cur != null; i++)
                {
                    if (cur is Tree) return level;
                    if (cur is TreeItem) level++;
                    cur = cur.Parent;
                }
                return 0;
            }
        }

        public void Select()
        {
            ThrowIfDisposed();
            Tree owner = OwnerTree() ?? throw new InvalidOperationException($"treeitem {_id} has no tree ancestor");
            owner.SelectedItem = this;
        }

        Tree OwnerTree()
        {
            Node cur = Parent;
            for (int i = 0; i < 100000 && cur != null; i++)
            {
                if (cur is Tree t) return t;
                cur = cur.Parent;
            }
            return null;
        }

        [NonSerialized] Dictionary<Action<ExpandChangedEvent>, EventRegistration> _expandedChangedBacking;
        public event Action<ExpandChangedEvent> ExpandedChanged
        {
            add
            {
                if (value == null) return;
                if (_expandedChangedBacking == null)
                    _expandedChangedBacking = new Dictionary<Action<ExpandChangedEvent>, EventRegistration>();
                if (_expandedChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlExpandChangedEvent>(e => {
                    if (e.Target == this) value(new ExpandChangedEvent { _item = this, _expanded = e.Expanded });
                });
                _expandedChangedBacking[value] = reg;
            }
            remove
            {
                if (_expandedChangedBacking != null && _expandedChangedBacking.TryGetValue(value, out var reg))
                {
                    _expandedChangedBacking.Remove(value);
                    reg.Dispose();
                }
            }
        }
    }

    /// <summary>由用户交互引发的树分支展开或折叠事件。</summary>
    public sealed class ExpandChangedEvent
    {
        internal TreeItem _item;
        internal bool _expanded;
        public TreeItem Item { get { return _item; } }
        public bool Expanded { get { return _expanded; } }
    }

    public unsafe class ProgressBar : Node
    {
        internal ProgressBar(UIContext ctx, ulong id) : base(ctx, id) { }

        public float Value
        {
            get { ThrowIfDisposed(); return _animating ? _animTarget : GetControlValue(); }
            set { ThrowIfDisposed(); if (_animating) FinishAnim(writeFinal: false); SetControlValue(value); }
        }
        public float Max
        {
            get { ThrowIfDisposed(); return GetControlMax(); }
            set { ThrowIfDisposed(); SetControlMax(value); }
        }
        public float Min
        {
            get { ThrowIfDisposed(); return GetControlMin(); }
            set { ThrowIfDisposed(); SetControlMin(value); }
        }
        // 启用不确定进度样式时保留原有 Value。
        public bool IsIndeterminate
        {
            get { ThrowIfDisposed(); return GetControlIndeterminate(); }
            set { ThrowIfDisposed(); SetControlIndeterminate(value); }
        }

        IDisposable _animSub;
        float _animTarget, _animFrom, _animElapsed, _animDuration;
        bool _animating;

        /// <summary>在指定秒数内将进度过渡到目标值。再次调用会取代本节点上一次进度动画。</summary>
        public void AnimateValue(float target, float durationSec = 0.4f)
        {
            ThrowIfDisposed();
            if (durationSec <= 0f) { Value = target; return; }
            float min = GetControlMin(), max = GetControlMax();
            _animFrom = GetControlValue();
            _animTarget = Math.Clamp(target, Math.Min(min, max), Math.Max(min, max));
            _animElapsed = 0f;
            _animDuration = durationSec;
            if (!_animating)
            {
                _animating = true;
                _animSub = OnUpdate(AnimateStep);
            }
        }

        void AnimateStep(float dt)
        {
            if (!_animating) return;
            _animElapsed += dt;
            float t = _animElapsed / _animDuration;
            if (t >= 1f)
            {
                FinishAnim(writeFinal: true);
                return;
            }
            float e = 1f - (1f - t) * (1f - t) * (1f - t); // ease-out cubic。
            SetControlValue(_animFrom + (_animTarget - _animFrom) * e);
        }

        void FinishAnim(bool writeFinal)
        {
            _animating = false;
            _animSub?.Dispose();
            _animSub = null;
            if (writeFinal) SetControlValue(_animTarget);
        }

        bool GetControlIndeterminate()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte b = 0;
            int rc = Native.yio_stage_get_control_indeterminate(h, _id, &b);
            if (rc != 0) throw new InvalidOperationException($"get_control_indeterminate failed (node {_id})");
            return b != 0;
        }
        void SetControlIndeterminate(bool v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_indeterminate(h, _id, v ? (byte)1 : (byte)0);
            if (rc != 0) throw new InvalidOperationException($"set_control_indeterminate failed (node {_id})");
        }

        internal float GetControlValue()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            float v = 0f;
            int rc = Native.yio_stage_get_control_value(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_value failed (node {_id})");
            return v;
        }
        void SetControlValue(float v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_value(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_value failed (node {_id})");
        }
        float GetControlMax()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            float v = 0f;
            int rc = Native.yio_stage_get_control_max(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_max failed (node {_id})");
            return v;
        }
        void SetControlMax(float v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_max(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_max failed (node {_id})");
        }
        float GetControlMin()
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            float v = 0f;
            int rc = Native.yio_stage_get_control_min(h, _id, &v);
            if (rc != 0) throw new InvalidOperationException($"get_control_min failed (node {_id})");
            return v;
        }
        void SetControlMin(float v)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_stage_set_control_min(h, _id, v);
            if (rc != 0) throw new InvalidOperationException($"set_control_min failed (node {_id})");
        }
    }

    /// <summary>设置项数后进入数据驱动模式。行节点随滚动复用，业务数据按索引绑定。</summary>
    public unsafe class ListView : Container
    {
        internal ListView(UIContext ctx, ulong id) : base(ctx, id) { }

        int _itemCount;
        bool _firstItemCountSet;
        internal Action<ListItem, int> _bindItem;
        UITemplate _itemTemplate;
        Func<int, UITemplate> _templateSelector;
        ulong _templateSelectionVersion;

        /// <summary>首次设置项数会创建可见行。存在多个模板时，须先配置模板或选择器。</summary>
        public int ItemCount
        {
            get { ThrowIfDisposed(); return _itemCount; }
            set
            {
                ThrowIfDisposed();
                if (value < 0)
                    throw new ArgumentOutOfRangeException(nameof(value), "ItemCount must be non-negative");
                // 初次进入数据模式时，运行时必须已收到各项的模板选择。
                if (!TryApplyTemplates(0, value)) return;
                StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                int rc = Native.yio_list_set_item_count(h, _id, value);
                if (rc == -2)
                    throw new UIContractException(
                        $"list (node {_id}) has multiple <template> children but neither " +
                        "ItemTemplate nor TemplateSelector was set (multiple templates need a choice)");
                if (rc != 0)
                    throw new InvalidOperationException(
                        $"list_set_item_count failed (node {_id}): not a ListView / no template source");
                _itemCount = value;
                _ctx.RegisterListView(this);
                if (!_firstItemCountSet)
                {
                    _firstItemCountSet = true;
                    Native.yio_list_drain_now(h, _id);
                    _ctx.DrainPendingBinds();
                }
            }
        }

        /// <summary>设置列表行的默认场景模板。</summary>
        public UITemplate ItemTemplate
        {
            get { ThrowIfDisposed(); return _itemTemplate; }
            set
            {
                ThrowIfDisposed();
                _itemTemplate = value;
                if (value != null && value.IsSceneSubtree)
                {
                    StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                    int rc = Native.yio_list_set_template(h, _id, value._srcNodeId);
                    if (rc != 0)
                        throw new UIContractException(
                            $"ItemTemplate rejected (node {_id}): source subtree is stale " +
                            "(the source node was removed — GetTemplate taken before an enter that cleared it?)");
                }
            }
        }

        /// <summary>按逻辑索引选模板。设置选择器后，每项均须返回有效的场景模板。</summary>
        public Func<int, UITemplate> TemplateSelector
        {
            get { ThrowIfDisposed(); return _templateSelector; }
            set
            {
                ThrowIfDisposed();
                _templateSelector = value;
                if (_firstItemCountSet && _itemCount > 0)
                    TryApplyTemplates(0, _itemCount);
            }
        }

        bool TryApplyTemplates(int start, int count)
        {
            if (IsDisposed || _ctx._stage == IntPtr.Zero) return false;
            var version = ++_templateSelectionVersion;
            var select = _templateSelector;
            if (select == null) return true;
            if (count <= 0)
            {
                Native.yio_list_set_item_templates((StageHandle*)_ctx._stage, _id, start, null, 0);
                return true;
            }
            ulong[] ids = new ulong[count];
            for (int k = 0; k < count; k++)
            {
                UITemplate t = select(start + k);
                // A selector may close the stage, dispose this list, or start a newer selection.
                if (IsDisposed || _ctx._stage == IntPtr.Zero || version != _templateSelectionVersion ||
                    !ReferenceEquals(select, _templateSelector)) return false;
                if (t == null)
                    throw new UIContractException(
                        $"TemplateSelector returned null at index {start + k} (node {_id}): " +
                        "a set selector must answer every index (return the default UITemplate explicitly if intended)");
                if (!t.IsSceneSubtree)
                    throw new UIContractException(
                        $"TemplateSelector returned a package-component UITemplate at index {start + k} " +
                        $"(node {_id}): call Instantiate() first — cloning needs an in-scene subtree");
                ids[k] = t._srcNodeId;
            }
            fixed (ulong* p = ids)
            {
                int rc = Native.yio_list_set_item_templates((StageHandle*)_ctx._stage, _id, start, p, count);
                if (rc != 0)
                    throw new UIContractException(
                        $"TemplateSelector push failed (node {_id}, range [{start}, {start + count})): " +
                        "stale template source (node was removed)");
            }
            return true;
        }

        /// <summary>绑定可见行。相同的行节点可能先后代表不同的数据项。</summary>
        public Action<ListItem, int> BindItem
        {
            get { ThrowIfDisposed(); return _bindItem; }
            set { ThrowIfDisposed(); _bindItem = value; _ctx.RegisterListView(this); }
        }

        /// <summary>虚拟列表通过 BindItem 访问行，不支持枚举 Children。</summary>
        public new IReadOnlyList<Node> Children => throw new UIContractException("ListView 是虚拟化列表，Children 不可枚举——用 BindItem/ItemTemplate/ScrollToItem 操作项。");

        /// <summary>数据驱动模式返回逻辑项数，静态模式返回直接子节点数。</summary>
        public new int ChildCount
        {
            get
            {
                ThrowIfDisposed();
                if (_ctx.IsListViewRegistered(_id))
                    return _itemCount;
                return base.ChildCount;
            }
        }

        /// <summary>滚动到指定项并绑定新出现的行。索引越界时抛出异常。</summary>
        public void ScrollToItem(int i, ScrollBehavior b = ScrollBehavior.Smooth)
        {
            ThrowIfDisposed();
            if (i < 0 || i >= _itemCount)
                throw new UIContractException(
                    $"ScrollToItem index {i} out of range [0, {_itemCount})");
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte behavior = (byte)(b == ScrollBehavior.Smooth ? 1 : 0);
            int rc = Native.yio_list_scroll_to(h, _id, i, behavior);
            if (rc != 0)
                throw new UIContractException(
                    $"ScrollToItem failed (node {_id}, index {i}): not a data-driven ListView");
            _ctx.DrainPendingBinds();
        }

        /// <summary>重新绑定指定项，仅对当前可见的行生效。</summary>
        public void RefreshItem(int i)
        {
            ThrowIfDisposed();
            if (i < 0 || i >= _itemCount)
                throw new UIContractException(
                    $"RefreshItem index {i} out of range [0, {_itemCount})");
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_list_refresh(h, _id, i, 1);
            if (rc != 0)
                throw new UIContractException(
                    $"RefreshItem failed (node {_id}, index {i}): not a data-driven ListView");
            _ctx.DrainPendingBinds();
        }

        /// <summary>重新绑定所有可见行。</summary>
        public void RefreshItems()
        {
            ThrowIfDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_list_refresh(h, _id, 0, _itemCount);
            if (rc != 0)
                throw new UIContractException(
                    $"RefreshItems failed (node {_id}): not a data-driven ListView");
            _ctx.DrainPendingBinds();
        }

        /// <summary>在索引 i 处插入 c 项后通知列表，后续项的逻辑索引相应移动。</summary>
        public void NotifyInserted(int i, int c = 1)
        {
            ThrowIfDisposed();
            if (i < 0 || i > _itemCount)
                throw new UIContractException(
                    $"NotifyInserted at {i} out of range [0, {_itemCount}]");
            if (c < 0)
                throw new ArgumentOutOfRangeException(nameof(c), c, "count must be non-negative");
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_list_notify(h, _id, (byte)0, i, c);
            if (rc != 0)
                throw new UIContractException(
                    $"NotifyInserted failed (node {_id}): not a data-driven ListView");
            _itemCount += c;
            TryApplyTemplates(i, _itemCount - i);
        }

        /// <summary>移除从索引 i 起的 c 项。下一帧按剩余数据重新绑定受影响的行。</summary>
        public void NotifyRemoved(int i, int c = 1)
        {
            ThrowIfDisposed();
            if (i < 0 || c < 0 || i + c > _itemCount)
                throw new UIContractException(
                    $"NotifyRemoved range [{i}, {i + c}) out of bounds [0, {_itemCount})");
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_list_notify(h, _id, (byte)1, i, c);
            if (rc != 0)
                throw new UIContractException(
                    $"NotifyRemoved failed (node {_id}): not a data-driven ListView");
            _itemCount -= c;
            TryApplyTemplates(i, _itemCount - i);
        }

        /// <summary>通知列表将一项从索引 f 移到索引 t。</summary>
        public void NotifyMoved(int f, int t)
        {
            ThrowIfDisposed();
            if (f < 0 || f >= _itemCount || t < 0 || t >= _itemCount)
                throw new UIContractException(
                    $"NotifyMoved from {f} / to {t} out of range [0, {_itemCount})");
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            int rc = Native.yio_list_notify(h, _id, (byte)2, f, t);
            if (rc != 0)
                throw new UIContractException(
                    $"NotifyMoved failed (node {_id}): not a data-driven ListView");
            int lo = f < t ? f : t;
            TryApplyTemplates(lo, _itemCount - lo);
        }

        string _exitClass;
        /// <summary>CSS class applied to each visible removed row until its exit effect finishes.</summary>
        public string ItemExitClass
        {
            get { ThrowIfDisposed(); return _exitClass; }
            set
            {
                ThrowIfDisposed();
                byte[] bytes = Encoding.UTF8.GetBytes(value ?? "");
                fixed (byte* name = bytes)
                {
                    if (Native.yio_list_set_exit_class((StageHandle*)_ctx._stage.ToPointer(),
                        _id, name, (nuint)bytes.Length) != 0)
                        throw new UIContractException("ItemExitClass must be a single CSS class name.");
                }
                _exitClass = value;
            }
        }
    }

    /// <summary>句柄对应一次播放。播放结束或显式停止后，句柄失效。</summary>
    public sealed unsafe class AnimationHandle
    {
        internal readonly ulong _playerKey;
        internal readonly Node _node;
        internal readonly string _name;
        internal bool _disposed;

        internal List<Action> _onStart;
        internal List<Action> _onEnd;
        internal List<(float pct, Action cb)> _onKeys;
        internal List<(string name, Action cb)> _onHooks;

        internal AnimationHandle(Node node, ulong playerKey, string name)
        {
            _node = node;
            _playerKey = playerKey;
            _name = name;
        }

        public string Name => _name;

        public bool IsPlaying
        {
            get
            {
                if (_disposed) return false;
                if (_node._disposed)
                {
                    Invalidate();
                    return false;
                }
                StageHandle* h = (StageHandle*)_node._ctx._stage.ToPointer();
                byte state = Native.yio_stage_get_animation_state(h, _playerKey);
                if (state == 255)
                {
                    Invalidate();
                    return false;
                }
                return state == 0;
            }
        }

        /// <summary>时间轴位置以秒计，包含延迟。设置后于下一帧采样。</summary>
        public float Time
        {
            get
            {
                if (_disposed || _node._disposed) return 0f;
                StageHandle* h = (StageHandle*)_node._ctx._stage.ToPointer();
                return Native.yio_stage_get_animation_time(h, _playerKey);
            }
            set
            {
                if (_disposed || _node._disposed) return;
                StageHandle* h = (StageHandle*)_node._ctx._stage.ToPointer();
                Native.yio_stage_set_animation_time(h, _playerKey, value);
            }
        }

        public void Pause()
        {
            if (_disposed || _node._disposed) return;
            StageHandle* h = (StageHandle*)_node._ctx._stage.ToPointer();
            Native.yio_stage_pause_animation(h, _playerKey);
        }

        public void Resume()
        {
            if (_disposed || _node._disposed) return;
            StageHandle* h = (StageHandle*)_node._ctx._stage.ToPointer();
            Native.yio_stage_resume_animation(h, _playerKey);
        }

        /// <summary>停止本次播放并使句柄失效。</summary>
        public void Stop()
        {
            if (_disposed || _node._disposed) return;
            StageHandle* h = (StageHandle*)_node._ctx._stage.ToPointer();
            Native.yio_stage_stop_animation(h, _playerKey);
            Invalidate();
        }

        public AnimationHandle OnStart(Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (_disposed || _node._disposed) return this;
            (_onStart ??= new List<Action>()).Add(cb);
            return this;
        }

        /// <summary>正常播放结束时回调，然后释放句柄。</summary>
        public AnimationHandle OnEnd(Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (_disposed || _node._disposed) return this;
            (_onEnd ??= new List<Action>()).Add(cb);
            return this;
        }

        /// <summary>播放进度跨过指定阈值时回调，pct 取 0 至 1。</summary>
        public AnimationHandle OnKey(float pct, Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (_disposed || _node._disposed) return this;
            StageHandle* h = (StageHandle*)_node._ctx._stage.ToPointer();
            Native.yio_stage_animation_on_key(h, _playerKey, pct);
            var list = _onKeys ??= new List<(float, Action)>();
            list.Add((pct, cb));
            return this;
        }

        /// <summary>播放跨过指定名称的关键帧标记时回调。</summary>
        public AnimationHandle OnHook(string name, Action cb)
        {
            if (name == null) throw new ArgumentNullException(nameof(name));
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (_disposed || _node._disposed) return this;
            (_onHooks ??= new List<(string, Action)>()).Add((name, cb));
            return this;
        }

        internal void FireStart()
        {
            if (_onStart == null) return;
            var cbs = _onStart.ToArray();
            for (int i = 0; i < cbs.Length; i++) cbs[i]();
        }

        internal void FireEnd()
        {
            try
            {
                if (_onEnd != null)
                {
                    var cbs = _onEnd.ToArray();
                    for (int i = 0; i < cbs.Length; i++) cbs[i]();
                }
            }
            finally
            {
                Invalidate();
            }
        }

        internal void FireKey(float percent)
        {
            if (_onKeys == null) return;
            var keys = _onKeys.ToArray();
            for (int i = 0; i < keys.Length; i++)
            {
                if (keys[i].pct == percent) keys[i].cb();
            }
        }

        internal void FireHook(string hookName)
        {
            if (_onHooks == null) return;
            var hooks = _onHooks.ToArray();
            for (int i = 0; i < hooks.Length; i++)
            {
                if (hooks[i].name == hookName) hooks[i].cb();
            }
        }

        internal void Invalidate()
        {
            if (_disposed) return;
            _disposed = true;
            _node._ctx.UnregisterAnimation(_playerKey);
        }
    }

    public sealed unsafe class ClassList
    {
        internal readonly Node _owner;
        internal ClassList(Node owner) { _owner = owner; }

        public void Add(string name) { _owner.ThrowIfDisposed(); CallAdd(name); }
        public void Remove(string name) { _owner.ThrowIfDisposed(); CallRemove(name); }
        public bool Contains(string name)
        {
            _owner.ThrowIfDisposed();
            if (_owner.PageElement != null) return _owner.PageElement.HasClass(name);
            int rc = CallHas(name);
            if (rc < 0) throw new InvalidOperationException("has_class FFI returned error (stale node / null stage / non-UTF-8).");
            return rc == 1;
        }
        public void Toggle(string name) { _owner.ThrowIfDisposed(); if (Contains(name)) Remove(name); else Add(name); }
        public void Set(string name, bool on)
        {
            if (Contains(name) == on) return;
            if (on) CallAdd(name); else CallRemove(name);
        }
        public void Replace(string oldName, string newName)
        {
            _owner.ThrowIfDisposed();
            ArgumentNullException.ThrowIfNull(oldName);
            ArgumentNullException.ThrowIfNull(newName);
            if (_owner.PageElement != null)
            {
                _owner.PageElement.ReplaceClass(oldName, newName);
                return;
            }
            var stage = (StageHandle*)_owner._ctx._stage.ToPointer();
            byte[] oldToken = Encoding.UTF8.GetBytes(oldName), newToken = Encoding.UTF8.GetBytes(newName);
            fixed (byte* oldPtr = oldToken, newPtr = newToken)
                if (Native.yio_stage_replace_class(stage, _owner._id, oldPtr, (nuint)oldToken.Length, newPtr, (nuint)newToken.Length) != 0)
                    throw new InvalidOperationException($"replace_class failed for node {_owner._id}");
        }

        void CallAdd(string name)
        {
            if (_owner.PageElement != null) { _owner.PageElement.SetClass(name, true); return; }
            StageHandle* h = (StageHandle*)_owner._ctx._stage.ToPointer();
            byte[] b = Encoding.UTF8.GetBytes(name);
            fixed (byte* p = b)
                Native.yio_stage_add_class(h, _owner._id, p, (nuint)b.Length);
        }

        void CallRemove(string name)
        {
            if (_owner.PageElement != null) { _owner.PageElement.SetClass(name, false); return; }
            StageHandle* h = (StageHandle*)_owner._ctx._stage.ToPointer();
            byte[] b = Encoding.UTF8.GetBytes(name);
            fixed (byte* p = b)
                Native.yio_stage_remove_class(h, _owner._id, p, (nuint)b.Length);
        }

        int CallHas(string name)
        {
            StageHandle* h = (StageHandle*)_owner._ctx._stage.ToPointer();
            byte[] b = Encoding.UTF8.GetBytes(name);
            fixed (byte* p = b)
                return Native.yio_stage_has_class(h, _owner._id, p, (nuint)b.Length);
        }
    }

    public unsafe class StyleSheet
    {
        internal readonly UIContext _ctx;
        internal StyleSheet(UIContext ctx) { _ctx = ctx; }

        void ThrowIfCtxDisposed()
        {
            if (_ctx._stage == IntPtr.Zero)
                throw new ObjectDisposedException(nameof(UIContext));
        }

        /// <summary>注入 CSS 规则，释放返回的句柄即可撤销本批。解析失败时抛出带行列的 UIStyleException。</summary>
        public IDisposable Add(string css) { ThrowIfCtxDisposed(); return DoAdd(css); }

        /// <summary>清除运行时添加的规则，保留页面包自带的样式。</summary>
        public void Clear()
        {
            ThrowIfCtxDisposed();
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            Native.yio_stage_style_sheet_clear(h);
        }

        RuleSetRegistration DoAdd(string css)
        {
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            byte[] b = Encoding.UTF8.GetBytes(css ?? string.Empty);
            ulong setId = 0;
            int rc;
            fixed (byte* p = b)
                rc = Native.yio_stage_style_sheet_add(h, p, (nuint)b.Length, &setId);
            if (rc == 1)
            {
                uint line = 0, col = 0;
                byte* msgPtr = Native.yio_stage_style_sheet_last_error(h, &line, &col);
                string msg = ReadUtf8Nul(msgPtr);
                throw new UIStyleException(msg, line, col);
            }
            if (rc != 0)
                throw new InvalidOperationException("style_sheet_add FFI returned error (null stage / non-UTF-8).");
            return new RuleSetRegistration(_ctx, setId);
        }

        static string ReadUtf8Nul(byte* p)
        {
            if (p == null) return string.Empty;
            int n = 0;
            while (p[n] != 0) n++;
            return n == 0 ? string.Empty : Encoding.UTF8.GetString(p, n);
        }

        sealed class RuleSetRegistration : IDisposable
        {
            UIContext _ctx;
            ulong _setId;
            internal RuleSetRegistration(UIContext ctx, ulong setId) { _ctx = ctx; _setId = setId; }
            public void Dispose()
            {
                if (_ctx == null) return;
                if (_ctx._stage != IntPtr.Zero)
                {
                    StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
                    Native.yio_stage_style_sheet_remove(h, _setId);
                }
                _ctx = null;
            }
        }
    }

    public sealed unsafe class UITemplate
    {
        internal readonly UIContext _ctx;
        internal readonly string _pkg;
        internal readonly string _path;

        // 模板可以来自包，也可以引用用作蓝图的场景子树。
        internal readonly ulong _srcNodeId = Node.RootSentinel;
        internal bool IsSceneSubtree => _srcNodeId != Node.RootSentinel;

        internal UITemplate(UIContext ctx, string pkg, string path)
        {
            _ctx = ctx; _pkg = pkg; _path = path;
        }

        internal UITemplate(UIContext ctx, ulong srcNodeId)
        {
            _ctx = ctx; _pkg = string.Empty; _path = string.Empty;
            _srcNodeId = srcNodeId;
        }

        public string Name => _path;
        public Container Instantiate()
        {
            if (_ctx._stage == IntPtr.Zero)
                throw new ObjectDisposedException(nameof(UIContext));
            return IsSceneSubtree
                ? DoInstantiateSubtree(_ctx, _srcNodeId)
                : DoInstantiate(_ctx, _pkg, _path);
        }

        internal static Container DoInstantiateSubtree(UIContext ctx, ulong srcNodeId)
        {
            StageHandle* h = (StageHandle*)ctx._stage.ToPointer();
            ulong rootId = Native.yio_stage_clone_subtree(h, srcNodeId);
            if (rootId == Node.RootSentinel)
                throw new UIPackageException(
                    "clone_subtree failed: invalid source node / no scene created");
            return ConnectInstance(ctx, rootId);
        }

        internal static Container DoInstantiate(UIContext ctx, string pkg, string path, bool viewportPage = false)
        {
            StageHandle* h = (StageHandle*)ctx._stage.ToPointer();
            byte[] pb = Encoding.UTF8.GetBytes(pkg);
            byte[] cb = Encoding.UTF8.GetBytes(path);
            ulong rootId;
            fixed (byte* pp = pb)
            fixed (byte* cp = cb)
                rootId = viewportPage
                    ? Native.yio_stage_instantiate_page(h, pp, (nuint)pb.Length, cp, (nuint)cb.Length)
                    : Native.yio_stage_instantiate(h, pp, (nuint)pb.Length, cp, (nuint)cb.Length);
            if (rootId == Node.RootSentinel)
                throw new UIPackageException(
                    $"instantiate failed: pkg='{pkg}' comp='{path}' " +
                    "(package not loaded / component not found / no scene created)");
            return ConnectInstance(ctx, rootId);
        }

        static Container ConnectInstance(UIContext ctx, ulong rootId)
        {
            try
            {
                var root = (Container)ctx._registry.GetOrCreate(rootId);
                ctx.MaterializeCustomElements(rootId);
                return root;
            }
            catch
            {
                if (ctx._stage != IntPtr.Zero)
                {
                    Native.yio_stage_remove_node((StageHandle*)ctx._stage, rootId);
                    ctx.PumpRemovedNodes();
                }
                throw;
            }
        }
    }

    /// <summary>释放订阅即可停止更新回调。节点被销毁时，订阅也随之清理。</summary>
    internal sealed class UpdateSubscription : IDisposable
    {
        UIContext _ctx;
        ulong _nodeId;
        Action<float> _cb;
        bool _disposed;
        internal UpdateSubscription(UIContext ctx, ulong nodeId, Action<float> cb)
        {
            _ctx = ctx; _nodeId = nodeId; _cb = cb;
        }
        internal Action<float> Callback => _cb;
        internal bool IsDisposed => _disposed;
        public void Dispose()
        {
            if (_disposed) return;
            _disposed = true;
            _ctx?.RemoveUpdateHook(_nodeId, this);
            _ctx = null;
            _cb = null;
        }
    }

    /// <summary>配置在 Start 时提交，同一节点同一属性仅保留最近一次提交的补间。</summary>
    public sealed unsafe class TweenBuilder
    {
        private readonly Node _node;
        private readonly float[] _start = new float[8];
        private readonly float[] _end = new float[8];
        private YioTweenSpec _spec;
        private Action<Node> _onComplete;
        private TweenShadow[] _shadowStart;
        private TweenShadow[] _shadowEnd;

        internal TweenBuilder(Node node, TweenChannel channel)
        {
            _node = node;
            _spec = new YioTweenSpec
            {
                prop = (uint)channel,
                ease_kind = (uint)EaseKind.CubicBezier,
                duration = 0.3f,
                yoyo = 0,
            };
            unsafe
            {
                _spec.ease_params[0] = 0.25f;
                _spec.ease_params[1] = 0.1f;
                _spec.ease_params[2] = 0.25f;
                _spec.ease_params[3] = 1.0f;
            }
        }

        /// <summary>设置补间起点。省略的分量补 0。</summary>
        /// <param name="values">平移和缩放传 [x, y]，Transform 传 [tx, ty, sx, sy, 旋转弧度]，颜色传 [r, g, b, a]。
        /// 宽高传 [数值, LenDomain 单位码]，省略单位时为 Px，两端单位须相同。透明度、旋转弧度和 FlexGrow 各传一个数。</param>
        public TweenBuilder From(params float[] values)
        {
            CopyValues(_start, values);
            return this;
        }

        /// <summary>设置补间终点，分量顺序和缺省值同 <see cref="From(float[])"/>。</summary>
        public TweenBuilder To(params float[] values)
        {
            CopyValues(_end, values);
            return this;
        }

        // 宽高补间两端须使用相同的长度单位。
        public TweenBuilder FromPx(float v) => From(v, (float)LenDomain.Px);
        public TweenBuilder ToPx(float v) => To(v, (float)LenDomain.Px);
        public TweenBuilder FromPct(float v) => From(v, (float)LenDomain.Pct);
        public TweenBuilder ToPct(float v) => To(v, (float)LenDomain.Pct);
        public TweenBuilder FromVw(float v) => From(v, (float)LenDomain.Vw);
        public TweenBuilder ToVw(float v) => To(v, (float)LenDomain.Vw);

        /// <summary>设置起始阴影。起点和终点各需 1 至 12 层，任一端没有阴影层时补间不会启动。</summary>
        public TweenBuilder FromShadow(params TweenShadow[] shadows)
        {
            _shadowStart = shadows ?? Array.Empty<TweenShadow>();
            return this;
        }

        /// <summary>设置终点的 1 至 12 层阴影。</summary>
        public TweenBuilder ToShadow(params TweenShadow[] shadows)
        {
            _shadowEnd = shadows ?? Array.Empty<TweenShadow>();
            return this;
        }

        public TweenBuilder Duration(float seconds)
        {
            _spec.duration = seconds;
            return this;
        }

        public TweenBuilder Delay(float seconds)
        {
            _spec.delay = seconds;
            return this;
        }

        public TweenBuilder Ease(EaseKind kind)
        {
            _spec.ease_kind = (uint)kind;
            return this;
        }

        /// <summary>两个控制点的 x 坐标须在 0 到 1 之间。</summary>
        public TweenBuilder EaseBezier(float x1, float y1, float x2, float y2)
        {
            _spec.ease_kind = (uint)EaseKind.CubicBezier;
            unsafe
            {
                _spec.ease_params[0] = x1;
                _spec.ease_params[1] = y1;
                _spec.ease_params[2] = x2;
                _spec.ease_params[3] = y2;
            }
            return this;
        }

        /// <summary>extraRepeats 为首次播放后的额外次数，yoyo 在奇数次重复时反向播放。</summary>
        public TweenBuilder Repeat(uint extraRepeats, bool yoyo)
        {
            _spec.repeat = extraRepeats;
            _spec.yoyo = yoyo ? (byte)1 : (byte)0;
            return this;
        }

        public TweenBuilder Tag(uint tag)
        {
            _spec.tag = tag;
            return this;
        }

        /// <summary>完成时触发一次。未显式设置 tag 时由运行时分配。</summary>
        public TweenBuilder OnComplete(Action<Node> onComplete)
        {
            _onComplete = onComplete;
            return this;
        }

        public void Start()
        {
            _node.ThrowIfDisposed();
            if (_onComplete != null && _spec.tag == 0) _spec.tag = _node._ctx.AllocTweenTag();
            if (_spec.ease_kind == (uint)EaseKind.CubicBezier)
            {
                float x1, x2;
                unsafe { x1 = _spec.ease_params[0]; x2 = _spec.ease_params[2]; }
                if (x1 < 0f || x1 > 1f || x2 < 0f || x2 > 1f)
                    throw new UIContractException(
                        $"EaseBezier x1/x2 must be in [0,1] (got x1={x1}, x2={x2})");
            }
            StageHandle* h = (StageHandle*)_node._ctx._stage.ToPointer();
            if (_spec.prop == (uint)TweenChannel.BoxShadow)
            {
                if (_shadowStart == null || _shadowEnd == null)
                    throw new UIContractException(
                        "BoxShadow tween requires FromShadow(...) and ToShadow(...) list endpoints");
                if (_shadowStart.Length > 12 || _shadowEnd.Length > 12)
                    throw new UIContractException(
                        $"BoxShadow tween supports at most 12 layers per endpoint (got {_shadowStart.Length}/{_shadowEnd.Length})");
                float[] sp = PackShadows(_shadowStart);
                float[] ep = PackShadows(_shadowEnd);
                YioTweenSpec spec = _spec;
                fixed (float* sPtr = sp)
                fixed (float* ePtr = ep)
                {
                    Native.yio_stage_tween_shadow(h, _node._id, &spec,
                        sPtr, (uint)_shadowStart.Length, ePtr, (uint)_shadowEnd.Length);
                }
                _node._ctx.TrackTween(_node._id, _spec.prop, _spec.tag, _onComplete);
                return;
            }
            if ((_spec.prop == (uint)TweenChannel.Width || _spec.prop == (uint)TweenChannel.Height)
                && _start[1] != _end[1])
            {
                throw new UIContractException(
                    $"Width/Height tween endpoints must share one length domain (start domain code {_start[1]}, end {_end[1]}) — px↔px / %↔% / vw↔vw");
            }
            fixed (float* sp = _start)
            fixed (float* ep = _end)
            {
                YioTweenSpec spec = _spec;
                Native.yio_stage_tween_spec(h, _node._id, &spec, sp, ep);
            }
            _node._ctx.TrackTween(_node._id, _spec.prop, _spec.tag, _onComplete);
        }

        private static float[] PackShadows(TweenShadow[] shadows)
        {
            float[] buf = new float[shadows.Length * 9];
            for (int i = 0; i < shadows.Length; i++)
            {
                var s = shadows[i];
                int b = i * 9;
                buf[b] = s.OffsetX; buf[b + 1] = s.OffsetY;
                buf[b + 2] = s.Spread; buf[b + 3] = s.Blur;
                buf[b + 4] = s.R; buf[b + 5] = s.G; buf[b + 6] = s.B; buf[b + 7] = s.A;
                buf[b + 8] = s.Inset ? 1f : 0f;
            }
            return buf;
        }

        private static void CopyValues(float[] dst, float[] src)
        {
            if (src == null) throw new ArgumentNullException(nameof(src));
            int n = Math.Min(src.Length, 8);
            for (int i = 0; i < n; i++) dst[i] = src[i];
            for (int i = n; i < 8; i++) dst[i] = 0f;
        }
    }

    public sealed unsafe class UIContext
    {
        internal IntPtr _stage;

        internal readonly NodeRegistry _registry;

        internal readonly EventBus _eventBus;

        internal readonly EventDemuxer _eventDemuxer;

        internal ulong _rootId = Node.RootSentinel;

        internal readonly HashSet<string> _loadedPackages = new HashSet<string>();

        internal readonly Dictionary<ulong, ListView> _listViews = new Dictionary<ulong, ListView>();

        readonly Dictionary<(ulong node, uint channel), (uint tag, Action<Node> callback)> tweenCallbacks = new();
        internal uint _nextTweenTag = 1;

        internal readonly Dictionary<ulong, AnimationHandle> _animations = new Dictionary<ulong, AnimationHandle>();

        StyleSheet _styleSheet;

        internal readonly Dictionary<string, Func<UIContext, ulong, CustomElement>> _componentFactories = new();

        internal readonly Dictionary<ulong, List<UpdateSubscription>> _updateHooks = new();
        internal readonly List<(float Due, Action Cb)> _timers = new();
        internal readonly Queue<Action> _nextFrame = new();
        internal readonly Queue<Action> _afterLayout = new();

        internal UIContext(IntPtr stage)
        {
            _stage = stage;
            _registry = new NodeRegistry(this);
            _eventBus = new EventBus(this);
            _eventDemuxer = new EventDemuxer(this);
        }

        internal void FlushPendingWrites()
        {
            _registry.FlushDirtyStyles();
            _registry.FlushDirtyTransforms();
        }

        /// <summary>为自定义标签注册组件工厂。同一标签只允许注册一次。</summary>
        public void RegisterComponent(string tag, Func<UIContext, ulong, CustomElement> factory)
        {
            if (string.IsNullOrEmpty(tag))
                throw new UIContractException("RegisterComponent: tag must be non-empty");
            if (factory == null)
                throw new UIContractException($"RegisterComponent('{tag}'): factory must be non-null");
            if (_componentFactories.ContainsKey(tag))
                throw new UIContractException(
                    $"RegisterComponent: tag '{tag}' already registered (re-register hides wiring bugs; fail loud)");
            _componentFactories[tag] = factory;
        }

        public void PumpRemovedNodes()
        {
            if (_stage == IntPtr.Zero) return;
            nuint count;
            var ids = Native.yio_stage_drain_removed_nodes((StageHandle*)_stage, &count);
            if (ids != null) _registry.Retire(new ReadOnlySpan<ulong>(ids, checked((int)count)));
        }

        internal void ReleaseNode(ulong id)
        {
            if (_rootId == id) _rootId = Node.RootSentinel;
            _eventBus.RemoveNode(id);
            _listViews.Remove(id);
            ReleaseAnimations(id);
            if (_updateHooks.Remove(id, out var hooks))
                foreach (var sub in hooks) sub.Dispose();
        }

        internal void Close()
        {
            _stage = IntPtr.Zero;
            _rootId = Node.RootSentinel;
            _timers.Clear();
            _nextFrame.Clear();
            _afterLayout.Clear();
            _componentFactories.Clear();
            _registry.RetireAll();
        }

        internal void MaterializeCustomElements(ulong rootId)
        {
            var stage = (StageHandle*)_stage;
            var pending = new Stack<ulong>();
            var children = Array.Empty<ulong>();
            pending.Push(rootId);
            while (pending.TryPop(out var node) && _stage != IntPtr.Zero)
            {
                if (node != rootId)
                {
                    byte kind;
                    if (Native.yio_stage_get_node_kind(stage, node, &kind) != 0) continue;
                    if ((NodeKind)kind == NodeKind.CustomElement) _registry.GetOrCreate(node);
                    if (_stage == IntPtr.Zero) return;
                }
                int count = Native.yio_stage_get_child_count(stage, node);
                if (count <= 0) continue;
                if (children.Length < count) Array.Resize(ref children, count);
                fixed (ulong* buffer = children)
                    count = Native.yio_stage_get_children(stage, node, buffer, (nuint)children.Length);
                for (int i = count - 1; i >= 0; i--) pending.Push(children[i]);
            }
        }

        /// <summary>逻辑回调在样式提交前运行，本帧布局可读取其写入的值。</summary>
        internal void PumpLogic(float dt)
        {
            if (_nextFrame.Count > 0)
            {
                Action[] due = _nextFrame.ToArray();
                _nextFrame.Clear();
                foreach (var cb in due) InvokeLogicGuarded(cb);
            }
            if (_updateHooks.Count > 0)
            {
                // 回调可以取消或新增订阅，本轮只遍历快照。
                var snapshot = new List<UpdateSubscription>();
                foreach (var list in _updateHooks.Values)
                    snapshot.AddRange(list);
                for (int i = 0; i < snapshot.Count; i++)
                {
                    var sub = snapshot[i];
                    if (sub.IsDisposed) continue;
                    InvokeLogicGuarded(() => sub.Callback(dt));
                }
            }
            if (_timers.Count > 0)
            {
                List<Action> fired = null;
                for (int i = _timers.Count - 1; i >= 0; i--)
                {
                    var t = _timers[i];
                    if (t.Due - dt <= 0f)
                    {
                        _timers.RemoveAt(i);
                        (fired ??= new List<Action>()).Add(t.Cb);
                    }
                    else
                    {
                        _timers[i] = (t.Due - dt, t.Cb);
                    }
                }
                if (fired != null)
                    for (int i = fired.Count - 1; i >= 0; i--)
                        InvokeLogicGuarded(fired[i]);
            }
        }

        void InvokeLogicGuarded(Action cb)
        {
            try { cb(); }
            catch (Exception ex)
            {
                System.Diagnostics.Debug.WriteLine($"[Yio] logic callback threw: {ex}");
            }
        }

        /// <summary>布局后回调看到本帧的新几何，回调中再次排队的任务留到下一轮。</summary>
        internal void PumpAfterLayout()
        {
            if (_afterLayout.Count == 0) return;
            Action[] due = _afterLayout.ToArray();
            _afterLayout.Clear();
            foreach (var cb in due) InvokeLogicGuarded(cb);
        }

        internal UpdateSubscription RegisterUpdateHook(ulong nodeId, Action<float> cb)
        {
            if (!_updateHooks.TryGetValue(nodeId, out var list))
            {
                list = new List<UpdateSubscription>();
                _updateHooks[nodeId] = list;
            }
            var sub = new UpdateSubscription(this, nodeId, cb);
            list.Add(sub);
            return sub;
        }

        internal void RemoveUpdateHook(ulong nodeId, UpdateSubscription sub)
        {
            if (_updateHooks.TryGetValue(nodeId, out var list))
            {
                list.Remove(sub);
                if (list.Count == 0) _updateHooks.Remove(nodeId);
            }
        }

        internal void RegisterListView(ListView lv) => _listViews[lv._id] = lv;
        internal bool IsListViewRegistered(ulong id) => _listViews.ContainsKey(id);

        internal void RegisterAnimation(AnimationHandle a) => _animations[a._playerKey] = a;
        internal AnimationHandle ResolveAnimation(ulong playerKey) =>
            _animations.TryGetValue(playerKey, out var a) ? a : null;
        internal void UnregisterAnimation(ulong playerKey) => _animations.Remove(playerKey);

        internal uint AllocTweenTag() => _nextTweenTag++;
        internal void TrackTween(ulong node, uint channel, uint tag, Action<Node> callback)
        {
            if (callback == null) tweenCallbacks.Remove((node,channel));
            else tweenCallbacks[(node,channel)] = (tag,callback);
        }
        internal void FireTweenComplete(ulong nodeId, uint channel, uint tag)
        {
            var key = (nodeId, channel);
            if (tag == 0 || !tweenCallbacks.TryGetValue(key, out var completion) || completion.tag != tag)
                return;
            tweenCallbacks.Remove(key);
            if (_registry.TryGet(nodeId, out var node)) completion.callback(node);
        }
        internal void ReleaseAnimations(ulong node)
        {
            if (_animations.Count != 0)
                foreach (var handle in _animations.Values.Where(a => a._node._id == node).ToArray())
                    handle.Invalidate();
            if (tweenCallbacks.Count != 0)
                foreach(var key in tweenCallbacks.Keys.Where(k => k.node == node).ToArray())
                    tweenCallbacks.Remove(key);
        }

        /// <summary>逐批分发原生端已排队的列表绑定，单次调用的剩余项留至下次读取。</summary>
        internal void DrainPendingBinds()
        {
            if (_listViews.Count == 0 || _stage == IntPtr.Zero) return;
            const int Cap = 1024;
            ulong* nodes = stackalloc ulong[Cap];
            int* indices = stackalloc int[Cap];
            uint len = 0;
            int rc = Native.yio_list_take_pending_binds((StageHandle*)_stage, nodes, indices, Cap, &len);
            if (rc != 0) return;
            // BindItem may synchronously close the host between two rows.
            for (int i = 0; i < len && _stage != IntPtr.Zero; i++)
            {
                ulong slotNode = nodes[i];
                int itemIndex = indices[i];
                ListView lv = FindListViewAncestor(slotNode);
                if (lv == null || lv._bindItem == null) continue;
                ListItem item = (ListItem)_registry.GetOrCreate(slotNode);
                item._index = itemIndex;
                try { lv._bindItem(item, itemIndex); }
                catch (Exception ex)
                {
                    System.Diagnostics.Debug.WriteLine(
                        $"[Yio] ListView BindItem threw for item {itemIndex} (slot node {slotNode}): {ex}");
                }
            }
        }

        ListView FindListViewAncestor(ulong slotNode)
        {
            StageHandle* h = (StageHandle*)_stage;
            ulong cur = slotNode;
            for (int i = 0; i < 100_000; i++)
            {
                if (cur == Node.RootSentinel) return null;
                if (_listViews.TryGetValue(cur, out var lv)) return lv;
                cur = Native.yio_node_parent(h, cur);
            }
            return null;
        }

        public Container Root
        {
            get
            {
                if (_rootId == Node.RootSentinel)
                    throw new InvalidOperationException(
                        "Root accessed before create_root (harness/integration layer must create_root first)");
                return (Container)_registry.GetOrCreate(_rootId);
            }
        }

        public Node FocusedNode
        {
            get
            {
                if (_stage == IntPtr.Zero) return null;
                StageHandle* h = (StageHandle*)_stage.ToPointer();
                ulong id = Native.yio_stage_focused_node(h);
                if (id == Node.RootSentinel) return null;
                return _registry.GetOrCreate(id);
            }
        }

        public StyleSheet StyleSheet
        {
            get
            {
                _styleSheet ??= new StyleSheet(this);
                return _styleSheet;
            }
        }

        /// <summary>使用已注册字体测量文本。maxWidth 非正时不换行，未知字体会抛出 UIContractException。</summary>
        public TextMetrics MeasureText(string text, string fontFamily, float sizePx, float maxWidth = 0f)
        {
            if (string.IsNullOrEmpty(fontFamily))
                throw new ArgumentNullException(nameof(fontFamily));
            text ??= "";
            if (float.IsNaN(sizePx) || sizePx <= 0f)
                throw new UIContractException($"MeasureText: invalid font size {sizePx}");
            if (float.IsNaN(maxWidth))
                throw new UIContractException($"MeasureText: invalid maxWidth {maxWidth}");

            StageHandle* h = (StageHandle*)_stage.ToPointer();
            byte[] tb = Encoding.UTF8.GetBytes(text);
            byte[] fb = Encoding.UTF8.GetBytes(fontFamily);
            float w = 0f, ht = 0f;
            uint lines = 0;
            int rc;
            fixed (byte* tp = tb)
            fixed (byte* fp = fb)
                rc = Native.yio_stage_measure_text(
                    h, tp, (nuint)tb.Length, fp, (nuint)fb.Length, sizePx, maxWidth, &w, &ht, &lines);
            switch (rc)
            {
                case 0:
                    return new TextMetrics(w, ht, lines);
                case -2:
                    throw new UIContractException(
                        $"MeasureText: family '{fontFamily}' is not registered. Register it with " +
                        "YioHost.RegisterFont (or the runtime manifest) first — measure must use " +
                        "the same font that will render the text.");
                default:
                    throw new UIContractException("MeasureText failed (invalid arguments)");
            }
        }

        /// <summary>在当前舞台注册包内模板。同名重复加载抛出 UIContractException。</summary>
        public UIPackage LoadPackage(string name, byte[] bytes)
        {
            if (string.IsNullOrEmpty(name))
                throw new ArgumentNullException(nameof(name));
            if (bytes == null || bytes.Length == 0)
                throw new ArgumentNullException(nameof(bytes));
            if (_loadedPackages.Contains(name))
                throw new UIContractException(
                    $"package '{name}' is already loaded. Unload it first or use a different name.");

            StageHandle* h = (StageHandle*)_stage.ToPointer();
            byte[] nb = Encoding.UTF8.GetBytes(name);
            int rc;
            fixed (byte* np = nb)
            fixed (byte* bp = bytes)
                rc = Native.yio_stage_load_package(h, np, (nuint)nb.Length, bp, (nuint)bytes.Length);
            if (rc != 0)
            {
                if (rc == 1 || rc == 2)
                {
                    uint pkgVer = Native.yio_stage_last_pkg_load_version(h);
                    uint runtimeVer = Native.yio_pkg_format_version();
                    string dir = rc == 1 ? "older" : "newer";
                    throw new UIPackageException(
                        $"load_package '{name}' failed: pkg format v{pkgVer} is {dir} than this " +
                        $"runtime's v{runtimeVer}. In the game workspace, run `yio upgrade` and `yio build` " +
                        "with the same Yio toolkit.");
                }
                throw new UIPackageException(
                    $"load_package '{name}' failed (malformed pkg.bin / duplicate pkg id / missing resources)");
            }

            _loadedPackages.Add(name);
            return new UIPackage(this, name);
        }

        /// <summary>移除包的模板。已创建的节点持有自己的实例数据。</summary>
        public void UnloadPackage(string name)
        {
            if (string.IsNullOrEmpty(name))
                throw new ArgumentNullException(nameof(name));
            if (!_loadedPackages.Contains(name))
                throw new UIContractException($"package '{name}' is not loaded. Load it first.");

            StageHandle* h = (StageHandle*)_stage.ToPointer();
            byte[] nb = Encoding.UTF8.GetBytes(name);
            int rc;
            fixed (byte* np = nb)
                rc = Native.yio_stage_unload_package(h, np, (nuint)nb.Length);
            if (rc != 0)
                throw new UIPackageException($"unload_package '{name}' failed (stage null / non-UTF-8)");
            _loadedPackages.Remove(name);
        }

        /// <summary>创建尚未挂载的 Container、AbsolutePanel、TextNode 或 Image。控件通过模板实例化。</summary>
        public T Create<T>() where T : Node
        {
            Type t = typeof(T);
            string tag;
            if (t == typeof(Container) || t == typeof(AbsolutePanel))
                tag = "div";
            else if (t == typeof(TextNode))
                tag = "span";
            else if (t == typeof(Image))
                tag = "img";
            else
                throw new UIContractException(
                    $"Create<{t.Name}> is not allowed. Create<T> whitelist: " +
                    "Container, AbsolutePanel, TextNode, Image. " +
                    "Controls (Button, Slider, Toggle, ...) must be Instantiate'd, not Create'd.");

            StageHandle* h = (StageHandle*)_stage.ToPointer();
            byte[] tb = Encoding.UTF8.GetBytes(tag);
            ulong id;
            fixed (byte* tp = tb)
                id = Native.yio_stage_create_node(h, tp, (nuint)tb.Length, null, 0);
            if (id == Node.RootSentinel)
                throw new InvalidOperationException(
                    $"create_node(\"{tag}\") failed (stage null / non-UTF-8 / unknown kind)");

            if (t == typeof(AbsolutePanel))
            {
                var panel = new AbsolutePanel(this, id);
                _registry.Register(id, panel);
                return (T)(Node)panel;
            }
            return (T)_registry.GetOrCreate(id);
        }

        /// <summary>返回世界坐标处最上层的可交互节点，未命中时为 null。</summary>
        public Node Pick(YioVector2 globalPoint)
        {
            StageHandle* h = (StageHandle*)_stage.ToPointer();
            ulong id = 0;
            int rc = Native.yio_stage_hit_test(h, globalPoint.X, globalPoint.Y, &id);
            if (rc == 1) return null;
            if (rc != 0) throw new InvalidOperationException($"hit_test failed rc={rc} at ({globalPoint.X},{globalPoint.Y})");
            return _registry.GetOrCreate(id);
        }

        /// <summary>按帧计时的延迟（秒）。非正延迟在下一次逻辑更新时执行。</summary>
        public void CallLater(float d, Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (d <= 0f) { _nextFrame.Enqueue(cb); return; }
            _timers.Add((d, cb));
        }

        /// <summary>下一次逻辑更新时执行一次。</summary>
        public void CallNextFrame(Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            _nextFrame.Enqueue(cb);
        }

        /// <summary>下一次布局完成后执行一次，可读取新挂载节点的几何。</summary>
        public void CallAfterLayout(Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            _afterLayout.Enqueue(cb);
        }

        public bool IsPointerOnUI
        {
            get
            {
                if (_stage == IntPtr.Zero) return false;
                StageHandle* h = (StageHandle*)_stage.ToPointer();
                return Native.yio_stage_is_pointer_on_ui(h);
            }
        }

    }

    public sealed class UIPackage
    {
        internal readonly UIContext _ctx;
        internal readonly string _name;

        internal UIPackage(UIContext ctx, string name)
        {
            _ctx = ctx; _name = name;
        }

        public string Name => _name;

        /// <summary>克隆包内指定组件，返回尚未挂载的根节点。</summary>
        public Container Instantiate(string path)
        {
            if (string.IsNullOrEmpty(path))
                throw new ArgumentNullException(nameof(path));
            return UITemplate.DoInstantiate(_ctx, _name, path);
        }

        /// <summary>获取模板引用，实际克隆延迟到 Instantiate。</summary>
        public UITemplate GetTemplate(string path)
        {
            if (string.IsNullOrEmpty(path))
                throw new ArgumentNullException(nameof(path));
            return new UITemplate(_ctx, _name, path);
        }
    }
}
