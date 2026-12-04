using System;
using System.Collections.Generic;
using System.Linq;

#pragma warning disable CS0169, CS0067, CS0649

namespace Yio
{
    /// <summary>舞台中的节点。几何和计算样式来自最近一次布局。</summary>
    public abstract class Node
    {
        internal readonly ulong _id;
        internal readonly UIContext _ctx;
        internal IPageElement PageElement { get; private set; }
        internal IPageElement Element => PageElement ?? throw new ObjectDisposedException(GetType().Name);
        internal bool _disposed;

        internal Node(UIContext ctx, ulong id)
        {
            _ctx = ctx;
            _id = id;
        }

        internal void AttachPageElement(IPageElement element) => PageElement = element;

        // 宿主先发出节点释放通知，再断开放弃旧引用；托管层收到后立刻失效并清空订阅表。
        internal void RetirePageElement()
        {
            PageElement = null;
            Retire();
        }

        internal virtual void Retire()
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
        IDisposable SubscribeClick(Action callback) => Element.SubscribeClick(callback);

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
                return Element.Id;
            }
        }

        // 根节点和未挂载节点的父级为 null。
        public Container Parent
        {
            get
            {
                ThrowIfDisposed();
                return Element.Parent;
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
                return new NodeGeometry(Element);
            }
        }

        /// <summary>返回最近一次级联计算的样式快照。</summary>
        public NodeComputedStyle Computed
        {
            get
            {
                ThrowIfDisposed();
                return Element.Computed;
            }
        }

        // false 跳过本节点的命中测试，后代仍可命中。
        public bool Touchable
        {
            get { ThrowIfDisposed(); return Element.Touchable; }
            set { ThrowIfDisposed(); Element.Touchable = value; }
        }
        // 控制节点是否进入 Tab 导航顺序。
        public bool Focusable
        {
            get { ThrowIfDisposed(); return Element.Focusable; }
            set { ThrowIfDisposed(); Element.Focusable = value; }
        }
        public bool Draggable
        {
            get { ThrowIfDisposed(); return Element.Draggable; }
            set { ThrowIfDisposed(); Element.Draggable = value; }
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
            Element.RemoveFromParent();
        }

        /// <summary>递归销毁节点及其后代，并解除相应订阅。</summary>
        public void Dispose()
        {
            if (_disposed) return;
            Element.Dispose();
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
            node = Element.Find(id) as T;
            return node != null;
        }

        /// <summary>按文档顺序匹配后代，匹配到嵌套作用域的根时止于该根。</summary>
        public IReadOnlyList<T> Query<T>() where T : Node
        {
            ThrowIfDisposed();
            return Element.Query(null).OfType<T>().ToArray();
        }

        /// <summary>支持标签名、.类名和标签名.类名。查找范围与按类型查询相同。</summary>
        public IReadOnlyList<Node> Query(string selector)
        {
            ThrowIfDisposed();
            var (tag, cls) = ParseSelector(selector);
            if (tag == null && cls == null) return Array.Empty<Node>();
            return Element.Query(selector);
        }

        /// <summary>播放已定义的关键帧，默认时长为 1 秒。动画名不存在时抛出 UIContractException。</summary>
        public AnimationHandle Play(string name) => Play(name, 1.0f);

        /// <summary>指定播放时长（秒）。非正值或 NaN 使用 1 秒。</summary>
        public AnimationHandle Play(string name, float durationSeconds)
        {
            ThrowIfDisposed();
            if (name == null) throw new ArgumentNullException(nameof(name));
            var handle = Element.Play(name, durationSeconds);
            if (handle == null)
                throw new UIContractException(
                    $"Play(\"{name}\"): no @keyframes with this name (keyframes table lookup failed)");
            return new AnimationHandle(this, handle);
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
            Element.Focus();
        }
        // 请求在下一次舞台更新时清除当前焦点。
        public void Blur()
        {
            ThrowIfDisposed();
            Element.Blur();
        }

        /// <summary>在按下事件后用其 TouchId 捕获指针，移出节点后仍可接收事件，抬起时自动释放。</summary>
        public void SetPointerCapture(int touchId)
        {
            ThrowIfDisposed();
            Element.SetPointerCapture(touchId);
        }

        /// <summary>取消本次按下对应的点击，touchId 取自触点事件。鼠标使用 -1。</summary>
        public void CancelClick(int touchId)
        {
            ThrowIfDisposed();
            Element.CancelClick(touchId);
        }

        public IDisposable OnUpdate(Action<float> cb)
        {
            ThrowIfDisposed();
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            return Element.OnUpdate(cb);
        }

        /// <summary>默认沿冒泡路径触发。useCapture 改为捕获阶段，once 在第一次调用前退订。</summary>
        public EventRegistration On<T>(Action<T> handler, bool useCapture = false, bool once = false) where T : IRouteEvent
        {
            ThrowIfDisposed();
            if (handler == null) throw new ArgumentNullException(nameof(handler));
            if (!TryMapRouteEvent(typeof(T), out string signalName))
                throw new ArgumentException($"Unsupported Yio event type {typeof(T).Name}");
            return Element.SubscribeRoute(signalName, payload =>
            {
                if (BuildRouteEvent<T>(payload) is T typed)
                    handler(typed);
            }, useCapture, once);
        }

        internal const ulong RootSentinel = ulong.MaxValue;

        internal void ThrowIfDisposed()
        {
            if (_disposed || PageElement == null || (_ctx != null && _ctx.IsDisposed))
                throw new ObjectDisposedException(GetType().Name);
        }

        static (string tag, string cls) ParseSelector(string selector)
        {
            if (string.IsNullOrWhiteSpace(selector)) return (null, null);
            string s = selector.Trim();
            int dot = s.IndexOf('.');
            if (dot < 0) return (s, null);
            string tagPart = dot > 0 ? s.Substring(0, dot) : null;
            string clsPart = dot < s.Length - 1 ? s.Substring(dot + 1) : null;
            return (tagPart, clsPart);
        }

        static bool TryMapRouteEvent(Type type, out string signalName)
        {
            if (type == typeof(PointerDownEvent)) signalName = "down";
            else if (type == typeof(PointerUpEvent)) signalName = "up";
            else if (type == typeof(PointerMoveEvent)) signalName = "move";
            else if (type == typeof(PointerEnterEvent)) signalName = "roll_over";
            else if (type == typeof(PointerLeaveEvent)) signalName = "roll_out";
            else if (type == typeof(ClickEvent)) signalName = "click";
            else if (type == typeof(DragStartEvent)) signalName = "drag_start";
            else if (type == typeof(DragMoveEvent)) signalName = "drag_move";
            else if (type == typeof(DragEndEvent)) signalName = "drag_end";
            else if (type == typeof(LongPressEvent)) signalName = "long_press";
            else if (type == typeof(KeyDownEvent)) signalName = "key_down";
            else if (type == typeof(KeyUpEvent)) signalName = "key_up";
            else if (type == typeof(FocusEvent)) signalName = "focus_in";
            else if (type == typeof(BlurEvent)) signalName = "focus_out";
            else if (type == typeof(ScrollChangedEvent)) signalName = "scroll_changed";
            else if (type == typeof(AnimationStartEvent)) signalName = "animation_start";
            else if (type == typeof(AnimationEndEvent)) signalName = "animation_end";
            else if (type == typeof(AnimationIterationEvent)) signalName = "animation_iteration";
            else if (type == typeof(AnimationKeyEvent)) signalName = "animation_key";
            else if (type == typeof(AnimationHookEvent)) signalName = "animation_hook";
            else if (type == typeof(TransitionEndEvent)) signalName = "transition_end";
            else if (type == typeof(ControlValueChangedEvent)) signalName = "value_changed";
            else if (type == typeof(ControlCheckedChangedEvent)) signalName = "checked_changed";
            else if (type == typeof(ControlChangeCommittedEvent)) signalName = "change_committed";
            else if (type == typeof(ControlSubmittedEvent)) signalName = "submitted";
            else if (type == typeof(ControlSelectionChangedEvent)) signalName = "selection_changed";
            else if (type == typeof(ControlExpandChangedEvent)) signalName = "expanded_changed";
            else if (type == typeof(ControlPageChangedEvent)) signalName = "page_changed";
            else { signalName = null; return false; }
            return true;
        }

        static object BuildRouteEvent<T>(RouteEventPayload payload) where T : IRouteEvent
        {
            var core = new RouteEventCore
            {
                Target = payload.Target,
                CurrentTarget = payload.CurrentTarget,
                _onStopPropagation = payload.StopPropagation,
                _onStopImmediatePropagation = payload.StopImmediatePropagation,
            };
            Type type = typeof(T);
            if (type == typeof(PointerDownEvent))
                return new PointerDownEvent { _core = core, _position = payload.Position, _button = payload.Button, _touchId = payload.TouchId };
            if (type == typeof(PointerUpEvent))
                return new PointerUpEvent { _core = core, _position = payload.Position, _button = payload.Button, _touchId = payload.TouchId };
            if (type == typeof(PointerMoveEvent))
                return new PointerMoveEvent { _core = core, _position = payload.Position, _deltaX = payload.Delta.X, _deltaY = payload.Delta.Y, _touchId = payload.TouchId };
            if (type == typeof(PointerEnterEvent))
                return new PointerEnterEvent { _core = core, _position = payload.Position };
            if (type == typeof(PointerLeaveEvent))
                return new PointerLeaveEvent { _core = core, _position = payload.Position };
            if (type == typeof(ClickEvent))
                return new ClickEvent { _core = core, _position = payload.Position, _clickCount = payload.ClickCount };
            if (type == typeof(DragStartEvent))
                return new DragStartEvent { _core = core, _position = payload.Position, _startPosition = payload.Position };
            if (type == typeof(DragMoveEvent))
                return new DragMoveEvent { _core = core, _position = payload.Position, _deltaX = payload.Delta.X, _deltaY = payload.Delta.Y };
            if (type == typeof(DragEndEvent))
                return new DragEndEvent { _core = core, _position = payload.Position };
            if (type == typeof(LongPressEvent))
                return new LongPressEvent { _core = core, _position = payload.Position, _touchId = payload.TouchId };
            if (type == typeof(KeyDownEvent))
                return new KeyDownEvent { _core = core, _key = payload.Key, _modifiers = payload.Modifiers, _repeat = payload.Repeat };
            if (type == typeof(KeyUpEvent))
                return new KeyUpEvent { _core = core, _key = payload.Key, _modifiers = payload.Modifiers };
            if (type == typeof(FocusEvent))
                return new FocusEvent { _core = core };
            if (type == typeof(BlurEvent))
                return new BlurEvent { _core = core };
            if (type == typeof(ScrollChangedEvent))
                return new ScrollChangedEvent { _core = core, _scrollX = payload.Position.X, _scrollY = payload.Position.Y, _deltaScrollX = payload.Delta.X, _deltaScrollY = payload.Delta.Y };
            if (type == typeof(AnimationStartEvent))
                return new AnimationStartEvent { _core = core, _animationName = payload.StringValue };
            if (type == typeof(AnimationEndEvent))
                return new AnimationEndEvent { _core = core, _animationName = payload.StringValue };
            if (type == typeof(AnimationIterationEvent))
                return new AnimationIterationEvent { _core = core, _animationName = payload.StringValue, _iterationCount = payload.IntValue };
            if (type == typeof(AnimationKeyEvent))
                return new AnimationKeyEvent { _core = core, _animationName = payload.StringValue, _percent = payload.FloatValue };
            if (type == typeof(AnimationHookEvent))
                return new AnimationHookEvent { _core = core, _animationName = payload.StringValue, _hookName = payload.HookName };
            if (type == typeof(TransitionEndEvent))
                return new TransitionEndEvent { _core = core, _propertyName = payload.StringValue };
            if (type == typeof(ControlValueChangedEvent))
                return new ControlValueChangedEvent { _core = core, _value = payload.FloatValue };
            if (type == typeof(ControlCheckedChangedEvent))
                return new ControlCheckedChangedEvent { _core = core, _checked = payload.BoolValue };
            if (type == typeof(ControlChangeCommittedEvent))
                return new ControlChangeCommittedEvent { _core = core, _value = payload.FloatValue };
            if (type == typeof(ControlSubmittedEvent))
                return new ControlSubmittedEvent { _core = core };
            if (type == typeof(ControlSelectionChangedEvent))
                return new ControlSelectionChangedEvent { _core = core, _newIndex = payload.IntValue };
            if (type == typeof(ControlExpandChangedEvent))
                return new ControlExpandChangedEvent { _core = core, _expanded = payload.BoolValue };
            if (type == typeof(ControlPageChangedEvent))
                return new ControlPageChangedEvent { _core = core, _pageIndex = payload.IntValue };
            return null;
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
    public readonly struct NodeComputedStyle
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

        internal NodeComputedStyle(
            DisplayMode display,
            FlexDirection flexDirection,
            Overflow overflowX,
            Overflow overflowY,
            YioColor color,
            YioColor? background,
            float opacity,
            YioColor? border,
            float fontSize,
            int fontWeight,
            TextAlign textAlign,
            float lineHeight,
            float letterSpacing)
        {
            _display = display;
            _flexDirection = flexDirection;
            _overflowX = overflowX;
            _overflowY = overflowY;
            _color = color;
            _background = background;
            _opacity = opacity;
            _border = border;
            _fontSize = fontSize;
            _fontWeight = fontWeight;
            _textAlign = textAlign;
            _lineHeight = lineHeight;
            _letterSpacing = letterSpacing;
        }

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
            _owner.Element.RemoveVar(n ?? string.Empty);
        }

        void CallSetVar(string name, string value)
        {
            if (string.IsNullOrEmpty(name) || !name.StartsWith("--", StringComparison.Ordinal) || name.Length <= 2)
                throw new UIContractException($"SetVar name \"{name}\" is not a custom property — names start with `--`");
            _owner.Element.SetVar(name, value);
        }
    }

    /// <summary>在绘制阶段应用的局部变换。</summary>
    public sealed class NodeTransform
    {
        internal readonly Node _owner;

        internal NodeTransform(Node owner) { _owner = owner; }

        public YioVector2 Position
        {
            get { _owner.ThrowIfDisposed(); return _owner.Element.TransformPosition; }
            set { _owner.ThrowIfDisposed(); _owner.Element.TransformPosition = value; }
        }
        public YioVector2 Scale
        {
            get { _owner.ThrowIfDisposed(); return _owner.Element.TransformScale; }
            set { _owner.ThrowIfDisposed(); _owner.Element.TransformScale = value; }
        }
        /// <summary>绕 Origin 旋转的弧度数。</summary>
        public float Rotation
        {
            get { _owner.ThrowIfDisposed(); return _owner.Element.TransformRotation; }
            set { _owner.ThrowIfDisposed(); _owner.Element.TransformRotation = value; }
        }
        /// <summary>旋转和缩放的原点，以局部设计像素计。</summary>
        public YioVector2 Origin
        {
            get { _owner.ThrowIfDisposed(); return _owner.Element.TransformOrigin; }
            set { _owner.ThrowIfDisposed(); _owner.Element.TransformOrigin = value; }
        }
    }

    public readonly struct NodeGeometry
    {
        readonly IPageElement _pageElement;
        internal NodeGeometry(IPageElement pageElement)
        {
            _pageElement = pageElement;
        }

        /// <summary>节点在根布局坐标系中的矩形，以设计像素计，取应用绘制变换前的边界。</summary>
        public YioRect LayoutRect => _pageElement.LayoutRect;

        /// <summary>包含节点变换后四角的世界轴对齐矩形。</summary>
        public YioRect WorldRect => _pageElement.WorldRect;

        public YioVector2 LocalToGlobal(YioVector2 p)
        {
            _pageElement.GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
            return new YioVector2(a * p.X + c * p.Y + tx, b * p.X + d * p.Y + ty);
        }

        /// <summary>逆矩阵退化时返回原坐标。</summary>
        public YioVector2 GlobalToLocal(YioVector2 p)
        {
            _pageElement.GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
            InverseAffine(a, b, c, d, tx, ty,
                          out float ia, out float ib, out float ic, out float id, out float itx, out float ity);
            return new YioVector2(ia * p.X + ic * p.Y + itx, ib * p.X + id * p.Y + ity);
        }

        /// <summary>将矩形四角变换到世界坐标，返回其轴对齐包围盒。</summary>
        public YioRect LocalToGlobal(YioRect r)
        {
            _pageElement.GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
            return TransformAABB(a, b, c, d, tx, ty, r);
        }

        /// <summary>将矩形四角变换到局部坐标，返回其轴对齐包围盒。</summary>
        public YioRect GlobalToLocal(YioRect r)
        {
            _pageElement.GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
            InverseAffine(a, b, c, d, tx, ty,
                          out float ia, out float ib, out float ic, out float id, out float itx, out float ity);
            return TransformAABB(ia, ib, ic, id, itx, ity, r);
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

    public class Container : Node
    {
        internal Container(UIContext ctx, ulong id) : base(ctx, id) { }

        public int ChildCount
        {
            get
            {
                ThrowIfDisposed();
                return Element.ChildCount;
            }
        }

        /// <summary>返回本次读取时的直接子节点列表。</summary>
        public IReadOnlyList<Node> Children
        {
            get
            {
                ThrowIfDisposed();
                return Element.Children;
            }
        }

        /// <summary>读取后代文本的拼接值。写入会替换现有子树。已有单一文本子节点时保留该节点。</summary>
        public string TextContent
        {
            get
            {
                ThrowIfDisposed();
                return Element.Text;
            }
            set
            {
                ThrowIfDisposed();
                Element.Text = value ?? "";
            }
        }

        void RequireChildContext(Node child)
        {
            if (child == null) throw new ArgumentNullException(nameof(child));
            child.ThrowIfDisposed();
            if (!ReferenceEquals(child._ctx, _ctx))
                throw new ArgumentException("The child belongs to another UI context.", nameof(child));
        }

        /// <summary>把无父节点的子项追加到末尾，并返回同一实例。</summary>
        public T AddChild<T>(T c) where T : Node
        {
            ThrowIfDisposed();
            RequireChildContext(c);
            Element.AddChild(c);
            return c;
        }

        /// <summary>插入到指定索引之前，索引等于 ChildCount 时追加到末尾。</summary>
        public T InsertChild<T>(T c, int i) where T : Node
        {
            ThrowIfDisposed();
            RequireChildContext(c);
            int count = Element.ChildCount;
            if ((uint)i > (uint)count)
                throw new ArgumentOutOfRangeException(nameof(i), i, $"index {i} out of range [0, {count}]");
            Element.InsertChild(c, i);
            return c;
        }

        /// <summary>摘下直接子节点，保留其状态和订阅。</summary>
        public void RemoveChild(Node c)
        {
            ThrowIfDisposed();
            RequireChildContext(c);
            if (GetChildIndex(c) < 0)
                throw new ArgumentException($"node (id={c._id}) is not a child of container (id={_id})", nameof(c));
            Element.RemoveChild(c);
        }

        public Node GetChildAt(int i)
        {
            ThrowIfDisposed();
            int count = Element.ChildCount;
            if ((uint)i >= (uint)count)
                throw new ArgumentOutOfRangeException(nameof(i), i, $"index {i} out of range [0, {count})");
            return Element.GetChildAt(i);
        }

        /// <summary>查找直接子节点的索引，找不到时返回 -1。</summary>
        public int GetChildIndex(Node c)
        {
            ThrowIfDisposed();
            RequireChildContext(c);
            return Element.GetChildIndex(c);
        }

        /// <summary>将直接子节点移至新的零基索引。</summary>
        public void SetChildIndex(Node c, int i)
        {
            ThrowIfDisposed();
            RequireChildContext(c);
            int n = ChildCount;
            if ((uint)i >= (uint)n)
                throw new ArgumentOutOfRangeException(nameof(i), i, $"target index {i} out of range [0, {n - 1}]");
            if (GetChildIndex(c) < 0)
                throw new ArgumentException($"node (id={c._id}) is not a child of container (id={_id})", nameof(c));
            Element.SetChildIndex(c, i);
        }

        public void SwapChildren(Node a, Node b)
        {
            ThrowIfDisposed();
            RequireChildContext(a);
            RequireChildContext(b);
            int ia = GetChildIndex(a), ib = GetChildIndex(b);
            if (ia < 0)
                throw new ArgumentException($"node (id={a._id}) is not a child of container (id={_id})", nameof(a));
            if (ib < 0)
                throw new ArgumentException($"node (id={b._id}) is not a child of container (id={_id})", nameof(b));
            if (ia == ib) return;
            Element.SwapChildren(a, b);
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
            Element.RestartAnimations();
        }

        /// <summary>以设计像素计的滚动位置，非滚动容器返回零向量。</summary>
        public YioVector2 ScrollPos
        {
            get
            {
                ThrowIfDisposed();
                return Element.ScrollPos;
            }
        }

        public void ScrollTo(YioVector2 p, ScrollBehavior b = ScrollBehavior.Smooth)
        {
            ThrowIfDisposed();
            Element.ScrollTo(p, b);
        }

        /// <summary>已停靠的零基页码，无吸附点时为 -1。</summary>
        public int PageIndex
        {
            get
            {
                ThrowIfDisposed();
                return Element.PageIndex;
            }
        }

        /// <summary>页码会限制到有效吸附点范围，非吸附容器忽略调用。</summary>
        public void ScrollToPage(int index, ScrollBehavior b = ScrollBehavior.Smooth)
        {
            ThrowIfDisposed();
            Element.ScrollToPage(index, b);
        }

        [NonSerialized] Dictionary<Action<PageChangedEvent>, EventRegistration> _pageChangedBacking;
        public event Action<PageChangedEvent> PageChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _pageChangedBacking ??= new Dictionary<Action<PageChangedEvent>, EventRegistration>();
                if (_pageChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlPageChangedEvent>(e =>
                {
                    if (ReferenceEquals(e.Target, this)) value(new PageChangedEvent { _container = this, _pageIndex = e.PageIndex });
                });
                _pageChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _pageChangedBacking != null && _pageChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        [NonSerialized] Dictionary<Action<ScrollChangedEvent>, EventRegistration> _scrollHandlers;
        public event Action<ScrollChangedEvent> Scrolled
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _scrollHandlers ??= new();
                if (_scrollHandlers.Remove(value, out var old)) old.Dispose();
                _scrollHandlers[value] = On<ScrollChangedEvent>(e => { if (ReferenceEquals(e.Target, this)) value(e); });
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
            var handle = Element.GetTemplate(name);
            if (handle == null)
                throw new UIContractException(
                    $"template '{name}' not found in scope of ({GetType().Name} id={_id})");
            return new UITemplate(_ctx, handle);
        }

        internal override void Retire()
        {
            _pageChangedBacking?.Clear();
            _scrollHandlers?.Clear();
            base.Retire();
        }
    }

    public sealed class AbsolutePanel : Container
    {
        internal AbsolutePanel(UIContext ctx, ulong id) : base(ctx, id) { }
    }

    public class TextNode : Node
    {
        internal TextNode(UIContext ctx, ulong id) : base(ctx, id) { }

        public string Text
        {
            get { ThrowIfDisposed(); return Element.Text; }
            set { ThrowIfDisposed(); Element.Text = value ?? ""; }
        }
    }

    public class Image : Node
    {
        internal Image(UIContext ctx, ulong id) : base(ctx, id) { }

        /// <summary>工作区内的图片路径。更换路径后将在图集中重新定位。</summary>
        public string Src
        {
            get { ThrowIfDisposed(); return Element.ImageSrc; }
            set { ThrowIfDisposed(); Element.ImageSrc = value ?? ""; }
        }
    }

    public class TextElement : Container
    {
        internal TextElement(UIContext ctx, ulong id) : base(ctx, id) { }
    }

    /// <summary>富文本中的链接。游戏可根据 Href 处理点击。</summary>
    public class Link : Container
    {
        internal Link(UIContext ctx, ulong id) : base(ctx, id) { }

        /// <summary>打包时记录的链接标识，其含义由游戏解释。</summary>
        public string Href
        {
            get
            {
                ThrowIfDisposed();
                string v = Element.LinkHref;
                if (v == null)
                    throw new UIContractException($"Href 仅 Link 节点可读（node {_id} 非 Link 或无 href 条目）");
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
        internal int _index = -1;
        public int Index
        {
            get
            {
                ThrowIfDisposed();
                int live = Element.ListRowIndex;
                return live >= 0 ? live : _index;
            }
        }
    }

    public class Button : Container
    {
        internal Button(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }

        public event Action Clicked
        {
            add => AddClick(value);
            remove => RemoveClick(value);
        }
    }

    public class TextField : Node
    {
        internal TextField(UIContext ctx, ulong id) : base(ctx, id) { }

        // 程序设置会替换整个文本、将光标移到末尾。只读控件同样可写。
        public string Value
        {
            get { ThrowIfDisposed(); return Element.ControlText; }
            set { ThrowIfDisposed(); Element.ControlText = value ?? ""; }
        }
        public string Placeholder
        {
            get { ThrowIfDisposed(); return Element.ControlPlaceholder; }
            set { ThrowIfDisposed(); Element.ControlPlaceholder = value ?? ""; }
        }
        // 以 UTF-8 字节表示的半开区间，空选区两端相等。
        public TextSelection Selection
        {
            get { ThrowIfDisposed(); return Element.ControlSelection; }
            set { ThrowIfDisposed(); Element.ControlSelection = value; }
        }
        // 限制用户编辑，保留程序设置 Value 的能力。
        public bool ReadOnly
        {
            get { ThrowIfDisposed(); return Element.ControlReadOnly; }
            set { ThrowIfDisposed(); Element.ControlReadOnly = value; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }
        // 后续输入的字符数上限，0 表示不限。调整上限保留现有文本。
        public int MaxLength
        {
            get { ThrowIfDisposed(); return Element.ControlMaxLength; }
            set
            {
                ThrowIfDisposed();
                if (value < 0)
                    throw new ArgumentOutOfRangeException(nameof(value), value, "MaxLength must be >= 0 (0 = unlimited)");
                Element.ControlMaxLength = value;
            }
        }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<string>>, EventRegistration> _valueChangedBacking;
        public event Action<ValueChangedEvent<string>> ValueChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _valueChangedBacking ??= new Dictionary<Action<ValueChangedEvent<string>>, EventRegistration>();
                if (_valueChangedBacking.ContainsKey(value)) return;
                var reg = Element.SubscribeRoute("value_changed", payload =>
                    value(new ValueChangedEvent<string> { _newValue = payload.TextValue ?? Value }), false, false);
                _valueChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _valueChangedBacking != null && _valueChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        // 单行框按回车时提交当前文本。
        [NonSerialized] Dictionary<Action<string>, EventRegistration> _submittedBacking;
        public event Action<string> Submitted
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _submittedBacking ??= new Dictionary<Action<string>, EventRegistration>();
                if (_submittedBacking.ContainsKey(value)) return;
                var reg = Element.SubscribeRoute("submitted", payload =>
                    value(payload.TextValue ?? Value), false, false);
                _submittedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _submittedBacking != null && _submittedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _valueChangedBacking?.Clear();
            _submittedBacking?.Clear();
            base.Retire();
        }
    }

    public class NumberField : Node
    {
        internal NumberField(UIContext ctx, ulong id) : base(ctx, id) { }

        // 输入值按范围和步长调整。
        public float Value
        {
            get { ThrowIfDisposed(); return Element.NumberValue; }
            set { ThrowIfDisposed(); Element.NumberValue = value; }
        }
        public float Min
        {
            get { ThrowIfDisposed(); return Element.ControlMin; }
            set { ThrowIfDisposed(); Element.ControlMin = value; }
        }
        public float Max
        {
            get { ThrowIfDisposed(); return Element.ControlMax; }
            set { ThrowIfDisposed(); Element.ControlMax = value; }
        }
        public float Step
        {
            get { ThrowIfDisposed(); return Element.ControlStep; }
            set { ThrowIfDisposed(); Element.ControlStep = value; }
        }
        public bool ReadOnly
        {
            get { ThrowIfDisposed(); return Element.ControlReadOnly; }
            set { ThrowIfDisposed(); Element.ControlReadOnly = value; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }

        internal string EditorText
        {
            get { ThrowIfDisposed(); return Element.ControlText; }
        }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<float>>, EventRegistration> _valueChangedBacking;
        public event Action<ValueChangedEvent<float>> ValueChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _valueChangedBacking ??= new Dictionary<Action<ValueChangedEvent<float>>, EventRegistration>();
                if (_valueChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlValueChangedEvent>(e => value(new ValueChangedEvent<float> { _newValue = e.Value }));
                _valueChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _valueChangedBacking != null && _valueChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _valueChangedBacking?.Clear();
            base.Retire();
        }
    }

    public class Slider : Node
    {
        internal Slider(UIContext ctx, ulong id) : base(ctx, id) { }

        public float Value
        {
            get { ThrowIfDisposed(); return Element.ControlValue; }
            set { ThrowIfDisposed(); Element.ControlValue = value; }
        }
        public float Min
        {
            get { ThrowIfDisposed(); return Element.ControlMin; }
            set { ThrowIfDisposed(); Element.ControlMin = value; }
        }
        public float Max
        {
            get { ThrowIfDisposed(); return Element.ControlMax; }
            set { ThrowIfDisposed(); Element.ControlMax = value; }
        }
        public float Step
        {
            get { ThrowIfDisposed(); return Element.ControlStep; }
            set { ThrowIfDisposed(); Element.ControlStep = value; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }

        // 拖动过程中随数值变化触发。
        [NonSerialized] Dictionary<Action<ValueChangedEvent<float>>, EventRegistration> _valueChangedBacking;
        public event Action<ValueChangedEvent<float>> ValueChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _valueChangedBacking ??= new Dictionary<Action<ValueChangedEvent<float>>, EventRegistration>();
                if (_valueChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlValueChangedEvent>(e => value(new ValueChangedEvent<float> { _newValue = e.Value }));
                _valueChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _valueChangedBacking != null && _valueChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        // 用户结束拖动时提交最终值。
        [NonSerialized] Dictionary<Action<float>, EventRegistration> _changeCommittedBacking;
        public event Action<float> ChangeCommitted
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _changeCommittedBacking ??= new Dictionary<Action<float>, EventRegistration>();
                if (_changeCommittedBacking.ContainsKey(value)) return;
                var reg = On<ControlChangeCommittedEvent>(e => value(e.Value));
                _changeCommittedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _changeCommittedBacking != null && _changeCommittedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _valueChangedBacking?.Clear();
            _changeCommittedBacking?.Clear();
            base.Retire();
        }
    }

    public class Toggle : Node
    {
        internal Toggle(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool IsChecked
        {
            get { ThrowIfDisposed(); return Element.ControlChecked; }
            set { ThrowIfDisposed(); Element.ControlChecked = value; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<bool>>, EventRegistration> _checkedChangedBacking;
        public event Action<ValueChangedEvent<bool>> CheckedChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _checkedChangedBacking ??= new Dictionary<Action<ValueChangedEvent<bool>>, EventRegistration>();
                if (_checkedChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlCheckedChangedEvent>(e => value(new ValueChangedEvent<bool> { _newValue = e.Checked }));
                _checkedChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _checkedChangedBacking != null && _checkedChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _checkedChangedBacking?.Clear();
            base.Retire();
        }
    }

    public class RadioButton : Node
    {
        internal RadioButton(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool IsChecked
        {
            get { ThrowIfDisposed(); return Element.ControlChecked; }
            set { ThrowIfDisposed(); Element.ControlChecked = value; }
        }
        // 单选分组名，同名按钮互斥。
        public string Name
        {
            get { ThrowIfDisposed(); return Element.RadioName; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<bool>>, EventRegistration> _checkedChangedBacking;
        public event Action<ValueChangedEvent<bool>> CheckedChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _checkedChangedBacking ??= new Dictionary<Action<ValueChangedEvent<bool>>, EventRegistration>();
                if (_checkedChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlCheckedChangedEvent>(e => value(new ValueChangedEvent<bool> { _newValue = e.Checked }));
                _checkedChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _checkedChangedBacking != null && _checkedChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _checkedChangedBacking?.Clear();
            base.Retire();
        }
    }

    public class TextArea : Node
    {
        internal TextArea(UIContext ctx, ulong id) : base(ctx, id) { }

        public string Value
        {
            get { ThrowIfDisposed(); return Element.ControlText; }
            set { ThrowIfDisposed(); Element.ControlText = value ?? ""; }
        }
        public string Placeholder
        {
            get { ThrowIfDisposed(); return Element.ControlPlaceholder; }
            set { ThrowIfDisposed(); Element.ControlPlaceholder = value ?? ""; }
        }
        public TextSelection Selection
        {
            get { ThrowIfDisposed(); return Element.ControlSelection; }
            set { ThrowIfDisposed(); Element.ControlSelection = value; }
        }
        public bool ReadOnly
        {
            get { ThrowIfDisposed(); return Element.ControlReadOnly; }
            set { ThrowIfDisposed(); Element.ControlReadOnly = value; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }
        // 后续输入的字符数上限，0 表示不限。调整上限保留现有文本。
        public int MaxLength
        {
            get { ThrowIfDisposed(); return Element.ControlMaxLength; }
            set
            {
                ThrowIfDisposed();
                if (value < 0)
                    throw new ArgumentOutOfRangeException(nameof(value), value, "MaxLength must be >= 0 (0 = unlimited)");
                Element.ControlMaxLength = value;
            }
        }

        [NonSerialized] Dictionary<Action<ValueChangedEvent<string>>, EventRegistration> _valueChangedBacking;
        public event Action<ValueChangedEvent<string>> ValueChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _valueChangedBacking ??= new Dictionary<Action<ValueChangedEvent<string>>, EventRegistration>();
                if (_valueChangedBacking.ContainsKey(value)) return;
                var reg = Element.SubscribeRoute("value_changed", payload =>
                    value(new ValueChangedEvent<string> { _newValue = payload.TextValue ?? Value }), false, false);
                _valueChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _valueChangedBacking != null && _valueChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _valueChangedBacking?.Clear();
            base.Retire();
        }
    }

    public class Dropdown : Node
    {
        internal Dropdown(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool IsOpen
        {
            get { ThrowIfDisposed(); return Element.DropdownOpen; }
        }

        public int SelectedIndex
        {
            get { ThrowIfDisposed(); return Element.DropdownSelectedIndex; }
            set { ThrowIfDisposed(); Element.DropdownSelectedIndex = value; }
        }
        // 优先读取选项的 value 属性，省略时使用其文本。没有选项时为 null。
        public string SelectedValue
        {
            get { ThrowIfDisposed(); return Element.DropdownSelectedValue; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }

        [NonSerialized] Dictionary<Action<SelectionChangedEvent>, EventRegistration> _selectionChangedBacking;
        public event Action<SelectionChangedEvent> SelectionChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _selectionChangedBacking ??= new Dictionary<Action<SelectionChangedEvent>, EventRegistration>();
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
                if (value != null && _selectionChangedBacking != null && _selectionChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _selectionChangedBacking?.Clear();
            base.Retire();
        }
    }

    public class OptionItem : Container
    {
        internal OptionItem(UIContext ctx, ulong id) : base(ctx, id) { }

        // 已声明的 value 优先，否则使用选项文本。
        public string Value
        {
            get { ThrowIfDisposed(); return Element.OptionValue; }
        }
        // 选中状态由所属下拉框的选中索引决定。
        public bool Selected
        {
            get { ThrowIfDisposed(); return Element.OptionSelected; }
        }
        /// <summary>所属下拉框内的零基声明顺序。</summary>
        public int Index
        {
            get { ThrowIfDisposed(); return Element.OptionIndex; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }
    }

    /// <summary>插槽在打包时展开，正常实例化的组件中没有独立插槽节点。</summary>
    public class Slot : Container
    {
        internal Slot(UIContext ctx, ulong id) : base(ctx, id) { }
    }

    public class CustomElement : Container
    {
        bool _connected;
        bool _disconnected;

        protected internal CustomElement(UIContext ctx, ulong id) : base(ctx, id) { }

        /// <summary>源页面中的自定义标签名。</summary>
        public string Tag
        {
            get { ThrowIfDisposed(); return Element.CustomTag; }
        }

        /// <summary>工厂完成构造后调用，可在这里连接子节点和事件。</summary>
        protected virtual void OnConnected() { }

        /// <summary>节点销毁后调用一次，用于释放组件持有的资源或外部订阅。</summary>
        protected virtual void OnDisconnected() { }

        internal void FireConnected()
        {
            if (_connected) return;
            _connected = true;
            OnConnected();
        }

        internal void FireDisconnected()
        {
            if (!_connected || _disconnected) return;
            _disconnected = true;
            OnDisconnected();
        }
    }

    public class TabList : Container
    {
        internal TabList(UIContext ctx, ulong id) : base(ctx, id) { }

        public int SelectedIndex
        {
            get { ThrowIfDisposed(); return Element.TabListSelectedIndex; }
            set { ThrowIfDisposed(); Element.TabListSelectedIndex = value; }
        }
        // 手动模式下方向键只移动焦点，Enter 或空格激活选项。
        public TabActivation Activation
        {
            get { ThrowIfDisposed(); return Element.TabListManualActivation ? TabActivation.Manual : TabActivation.Automatic; }
            set { ThrowIfDisposed(); Element.TabListManualActivation = value == TabActivation.Manual; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }

        [NonSerialized] Dictionary<Action<SelectionChangedEvent>, EventRegistration> _selectionChangedBacking;
        public event Action<SelectionChangedEvent> SelectionChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _selectionChangedBacking ??= new Dictionary<Action<SelectionChangedEvent>, EventRegistration>();
                if (_selectionChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlSelectionChangedEvent>(e => value(new SelectionChangedEvent { _oldIndex = -1, _newIndex = e.NewIndex }));
                _selectionChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _selectionChangedBacking != null && _selectionChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _selectionChangedBacking?.Clear();
            base.Retire();
        }
    }

    public class Tab : Container
    {
        internal Tab(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool Selected
        {
            get { ThrowIfDisposed(); return Element.TabSelected; }
        }
        public bool Disabled
        {
            get { ThrowIfDisposed(); return Element.Disabled; }
            set { ThrowIfDisposed(); Element.Disabled = value; }
        }
    }

    public class Tree : Container
    {
        internal Tree(UIContext ctx, ulong id) : base(ctx, id) { }

        /// <summary>返回当前选中项，没有选中项时为 null。设置值须属于此树。</summary>
        public TreeItem SelectedItem
        {
            get { ThrowIfDisposed(); return Element.TreeSelectedItem; }
            set
            {
                ThrowIfDisposed();
                if (value == null) throw new ArgumentNullException(nameof(value));
                Element.TreeSelectedItem = value;
            }
        }

        /// <summary>展开全部分支，程序设置不触发展开事件。</summary>
        public void ExpandAll()
        {
            ThrowIfDisposed();
            Element.TreeSetAllExpanded(true);
        }

        /// <summary>折叠全部分支，程序设置不触发展开事件。</summary>
        public void CollapseAll()
        {
            ThrowIfDisposed();
            Element.TreeSetAllExpanded(false);
        }

        [NonSerialized] Dictionary<Action<TreeSelectionChangedEvent>, EventRegistration> _selectionChangedBacking;
        public event Action<TreeSelectionChangedEvent> SelectionChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _selectionChangedBacking ??= new Dictionary<Action<TreeSelectionChangedEvent>, EventRegistration>();
                if (_selectionChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlSelectionChangedEvent>(e =>
                {
                    if (ReferenceEquals(e.Target, this)) value(new TreeSelectionChangedEvent { _tree = this });
                });
                _selectionChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _selectionChangedBacking != null && _selectionChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _selectionChangedBacking?.Clear();
            base.Retire();
        }
    }

    public sealed class TreeSelectionChangedEvent
    {
        internal Tree _tree;
        public Tree Tree { get { return _tree; } }
        public TreeItem SelectedItem { get { return _tree.SelectedItem; } }
    }

    public class TreeItem : Container
    {
        internal TreeItem(UIContext ctx, ulong id) : base(ctx, id) { }

        public bool IsBranch
        {
            get { ThrowIfDisposed(); return Element.TreeItemIsBranch; }
        }

        /// <summary>仅分支有展开状态，读写叶节点时抛出 InvalidOperationException。</summary>
        public bool Expanded
        {
            get { ThrowIfDisposed(); return Element.TreeItemExpanded; }
            set { ThrowIfDisposed(); Element.TreeItemExpanded = value; }
        }

        public bool Selected
        {
            get { ThrowIfDisposed(); return Element.TreeItemSelected; }
        }

        /// <summary>以顶层条目为 1 计算树内层级。</summary>
        public int Level
        {
            get { ThrowIfDisposed(); return Element.TreeItemLevel; }
        }

        public void Select()
        {
            ThrowIfDisposed();
            Element.TreeItemSelect();
        }

        [NonSerialized] Dictionary<Action<ExpandChangedEvent>, EventRegistration> _expandedChangedBacking;
        public event Action<ExpandChangedEvent> ExpandedChanged
        {
            add
            {
                if (value == null) return;
                ThrowIfDisposed();
                _expandedChangedBacking ??= new Dictionary<Action<ExpandChangedEvent>, EventRegistration>();
                if (_expandedChangedBacking.ContainsKey(value)) return;
                var reg = On<ControlExpandChangedEvent>(e =>
                {
                    if (e.Target == this) value(new ExpandChangedEvent { _item = this, _expanded = e.Expanded });
                });
                _expandedChangedBacking[value] = reg;
            }
            remove
            {
                if (value != null && _expandedChangedBacking != null && _expandedChangedBacking.Remove(value, out var reg))
                    reg.Dispose();
            }
        }

        internal override void Retire()
        {
            _expandedChangedBacking?.Clear();
            base.Retire();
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

    public class ProgressBar : Node
    {
        internal ProgressBar(UIContext ctx, ulong id) : base(ctx, id) { }

        public float Value
        {
            get { ThrowIfDisposed(); return _animating ? _animTarget : Element.ControlValue; }
            set { ThrowIfDisposed(); if (_animating) FinishAnim(writeFinal: false); Element.ControlValue = value; }
        }
        public float Max
        {
            get { ThrowIfDisposed(); return Element.ControlMax; }
            set { ThrowIfDisposed(); Element.ControlMax = value; }
        }
        public float Min
        {
            get { ThrowIfDisposed(); return Element.ControlMin; }
            set { ThrowIfDisposed(); Element.ControlMin = value; }
        }
        // 启用不确定进度样式时保留原有 Value。
        public bool IsIndeterminate
        {
            get { ThrowIfDisposed(); return Element.ControlIndeterminate; }
            set { ThrowIfDisposed(); Element.ControlIndeterminate = value; }
        }

        IDisposable _animSub;
        float _animTarget, _animFrom, _animElapsed, _animDuration;
        bool _animating;

        /// <summary>在指定秒数内将进度过渡到目标值。再次调用会取代本节点上一次进度动画。</summary>
        public void AnimateValue(float target, float durationSec = 0.4f)
        {
            ThrowIfDisposed();
            if (durationSec <= 0f) { Value = target; return; }
            float min = Element.ControlMin, max = Element.ControlMax;
            _animFrom = Element.ControlValue;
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
            if (!_animating || _disposed) return;
            _animElapsed += dt;
            float t = _animElapsed / _animDuration;
            if (t >= 1f)
            {
                FinishAnim(writeFinal: true);
                return;
            }
            float e = 1f - (1f - t) * (1f - t) * (1f - t); // ease-out cubic。
            Element.ControlValue = _animFrom + (_animTarget - _animFrom) * e;
        }

        void FinishAnim(bool writeFinal)
        {
            _animating = false;
            _animSub?.Dispose();
            _animSub = null;
            if (writeFinal && !_disposed && PageElement != null)
                Element.ControlValue = _animTarget;
        }

        internal override void Retire()
        {
            _animating = false;
            _animSub = null;
            base.Retire();
        }
    }

    /// <summary>设置项数后进入数据驱动模式。行节点随滚动复用，业务数据按索引绑定。</summary>
    public class ListView : Container
    {
        internal ListView(UIContext ctx, ulong id) : base(ctx, id) { }

        int _itemCount;
        bool _firstItemCountSet;
        bool _dataDriven;
        Action<ListItem, int> _bindItem;
        IDisposable _bindSubscription;
        UITemplate _itemTemplate;
        Func<int, UITemplate> _templateSelector;
        ulong _templateSelectionVersion;
        string _exitClass;

        void EnsureBindSubscription()
        {
            if (_bindSubscription != null || _disposed || PageElement == null) return;
            _bindSubscription = Element.SubscribeListBind((item, index) =>
            {
                if (_disposed || item == null || item.IsDisposed) return;
                item._index = index;
                var cb = _bindItem;
                if (cb == null) return;
                try { cb(item, index); }
                catch (Exception ex)
                {
                    System.Diagnostics.Debug.WriteLine(
                        $"[Yio] ListView BindItem threw for item {index} (slot node {item._id}): {ex}");
                }
            });
        }

        /// <summary>首次设置项数会创建可见行。存在多个模板时，须先配置模板或选择器。</summary>
        public int ItemCount
        {
            get { ThrowIfDisposed(); return _itemCount; }
            set
            {
                ThrowIfDisposed();
                if (value < 0)
                    throw new ArgumentOutOfRangeException(nameof(value), "ItemCount must be non-negative");
                EnsureBindSubscription();
                // 初次进入数据模式时，运行时必须已收到各项的模板选择。
                if (!TryApplyTemplates(0, value)) return;
                if (Element.ListNeedsTemplateChoice)
                    throw new UIContractException(
                        $"list (node {_id}) has multiple <template> children but neither " +
                        "ItemTemplate nor TemplateSelector was set (multiple templates need a choice)");
                if (!Element.SetListItemCount(value))
                    throw new InvalidOperationException(
                        $"list_set_item_count failed (node {_id}): not a ListView / no template source");
                _itemCount = value;
                _dataDriven = true;
                if (!_firstItemCountSet)
                {
                    _firstItemCountSet = true;
                    Element.ListDrainNow();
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
                    if (!Element.SetListTemplate(value.SourceHandle))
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
            if (_disposed || PageElement == null || (_ctx != null && _ctx.IsDisposed)) return false;
            var version = ++_templateSelectionVersion;
            var select = _templateSelector;
            if (select == null) return true;
            if (count <= 0)
            {
                Element.SetListTemplates(start, Array.Empty<ulong>());
                return true;
            }
            ulong[] ids = new ulong[count];
            for (int k = 0; k < count; k++)
            {
                UITemplate t = select(start + k);
                // A selector may close the stage, dispose this list, or start a newer selection.
                if (_disposed || PageElement == null || (_ctx != null && _ctx.IsDisposed) ||
                    version != _templateSelectionVersion || !ReferenceEquals(select, _templateSelector))
                    return false;
                if (t == null)
                    throw new UIContractException(
                        $"TemplateSelector returned null at index {start + k} (node {_id}): " +
                        "a set selector must answer every index (return the default UITemplate explicitly if intended)");
                if (!t.IsSceneSubtree)
                    throw new UIContractException(
                        $"TemplateSelector returned a package-component UITemplate at index {start + k} " +
                        $"(node {_id}): call Instantiate() first — cloning needs an in-scene subtree");
                ids[k] = t.SourceHandle;
            }
            if (!Element.SetListTemplates(start, ids))
                throw new UIContractException(
                    $"TemplateSelector push failed (node {_id}, range [{start}, {start + count})): " +
                    "stale template source (node was removed)");
            return true;
        }

        /// <summary>绑定可见行。相同的行节点可能先后代表不同的数据项。</summary>
        public Action<ListItem, int> BindItem
        {
            get { ThrowIfDisposed(); return _bindItem; }
            set
            {
                ThrowIfDisposed();
                _bindItem = value;
                EnsureBindSubscription();
            }
        }

        /// <summary>虚拟列表通过 BindItem 访问行，不支持枚举 Children。</summary>
        public new IReadOnlyList<Node> Children => throw new UIContractException("ListView 是虚拟化列表，Children 不可枚举——用 BindItem/ItemTemplate/ScrollToItem 操作项。");

        /// <summary>数据驱动模式返回逻辑项数，静态模式返回直接子节点数。</summary>
        public new int ChildCount
        {
            get
            {
                ThrowIfDisposed();
                return _dataDriven ? _itemCount : Element.ListChildCount;
            }
        }

        /// <summary>滚动到指定项并绑定新出现的行。索引越界时抛出异常。</summary>
        public void ScrollToItem(int i, ScrollBehavior b = ScrollBehavior.Smooth)
        {
            ThrowIfDisposed();
            if (i < 0 || i >= _itemCount)
                throw new UIContractException($"ScrollToItem index {i} out of range [0, {_itemCount})");
            if (!Element.ListScrollToItem(i, b))
                throw new UIContractException($"ScrollToItem failed (node {_id}, index {i}): not a data-driven ListView");
            Element.ListDrainPendingBinds();
        }

        /// <summary>重新绑定指定项，仅对当前可见的行生效。</summary>
        public void RefreshItem(int i)
        {
            ThrowIfDisposed();
            if (i < 0 || i >= _itemCount)
                throw new UIContractException($"RefreshItem index {i} out of range [0, {_itemCount})");
            if (!Element.ListRefreshItems(i, 1))
                throw new UIContractException($"RefreshItem failed (node {_id}, index {i}): not a data-driven ListView");
            Element.ListDrainPendingBinds();
        }

        /// <summary>重新绑定所有可见行。</summary>
        public void RefreshItems()
        {
            ThrowIfDisposed();
            if (!Element.ListRefreshItems(0, _itemCount))
                throw new UIContractException($"RefreshItems failed (node {_id}): not a data-driven ListView");
            Element.ListDrainPendingBinds();
        }

        /// <summary>在索引 i 处插入 c 项后通知列表，后续项的逻辑索引相应移动。</summary>
        public void NotifyInserted(int i, int c = 1)
        {
            ThrowIfDisposed();
            if (i < 0 || i > _itemCount)
                throw new UIContractException($"NotifyInserted at {i} out of range [0, {_itemCount}]");
            if (c < 0)
                throw new ArgumentOutOfRangeException(nameof(c), c, "count must be non-negative");
            if (!Element.ListNotifyInserted(i, c))
                throw new UIContractException($"NotifyInserted failed (node {_id}): not a data-driven ListView");
            _itemCount += c;
            TryApplyTemplates(i, _itemCount - i);
        }

        /// <summary>移除从索引 i 起的 c 项。下一帧按剩余数据重新绑定受影响的行。</summary>
        public void NotifyRemoved(int i, int c = 1)
        {
            ThrowIfDisposed();
            if (i < 0 || c < 0 || i + c > _itemCount)
                throw new UIContractException($"NotifyRemoved range [{i}, {i + c}) out of bounds [0, {_itemCount})");
            if (!Element.ListNotifyRemoved(i, c))
                throw new UIContractException($"NotifyRemoved failed (node {_id}): not a data-driven ListView");
            _itemCount -= c;
            TryApplyTemplates(i, _itemCount - i);
        }

        /// <summary>通知列表将一项从索引 f 移到索引 t。</summary>
        public void NotifyMoved(int f, int t)
        {
            ThrowIfDisposed();
            if (f < 0 || f >= _itemCount || t < 0 || t >= _itemCount)
                throw new UIContractException($"NotifyMoved from {f} / to {t} out of range [0, {_itemCount})");
            if (!Element.ListNotifyMoved(f, t))
                throw new UIContractException($"NotifyMoved failed (node {_id}): not a data-driven ListView");
            int lo = f < t ? f : t;
            TryApplyTemplates(lo, _itemCount - lo);
        }

        /// <summary>CSS class applied to each visible removed row until its exit effect finishes.</summary>
        public string ItemExitClass
        {
            get { ThrowIfDisposed(); return _exitClass; }
            set
            {
                ThrowIfDisposed();
                Element.ListExitClass = value ?? "";
                _exitClass = value;
            }
        }

        internal override void Retire()
        {
            _bindSubscription = null;
            _bindItem = null;
            _templateSelector = null;
            _itemTemplate = null;
            base.Retire();
        }
    }

    /// <summary>句柄对应一次播放。播放结束或显式停止后，句柄失效。</summary>
    public sealed class AnimationHandle
    {
        readonly Node _node;
        readonly IAnimationHandle _handle;
        bool _disposed;

        internal AnimationHandle(Node node, IAnimationHandle handle)
        {
            _node = node;
            _handle = handle;
        }

        public string Name => _handle.Name;

        public bool IsPlaying => !_disposed && !_node._disposed && _handle.IsPlaying;

        /// <summary>时间轴位置以秒计，包含延迟。设置后于下一帧采样。</summary>
        public float Time
        {
            get => (_disposed || _node._disposed) ? 0f : _handle.Time;
            set { if (!_disposed && !_node._disposed) _handle.Time = value; }
        }

        public void Pause()
        {
            if (!_disposed && !_node._disposed) _handle.Pause();
        }

        public void Resume()
        {
            if (!_disposed && !_node._disposed) _handle.Resume();
        }

        /// <summary>停止本次播放并使句柄失效。</summary>
        public void Stop()
        {
            if (_disposed || _node._disposed) return;
            _disposed = true;
            _handle.Stop();
        }

        public AnimationHandle OnStart(Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (!_disposed && !_node._disposed) _handle.OnStart(cb);
            return this;
        }

        /// <summary>正常播放结束时回调，然后释放句柄。</summary>
        public AnimationHandle OnEnd(Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (!_disposed && !_node._disposed)
                _handle.OnEnd(() => { try { cb(); } finally { _disposed = true; } });
            return this;
        }

        /// <summary>播放进度跨过指定阈值时回调，pct 取 0 至 1。</summary>
        public AnimationHandle OnKey(float pct, Action cb)
        {
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (!_disposed && !_node._disposed) _handle.OnKey(pct, cb);
            return this;
        }

        /// <summary>播放跨过指定名称的关键帧标记时回调。</summary>
        public AnimationHandle OnHook(string name, Action cb)
        {
            if (name == null) throw new ArgumentNullException(nameof(name));
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            if (!_disposed && !_node._disposed) _handle.OnHook(name, cb);
            return this;
        }
    }

    public sealed class ClassList
    {
        internal readonly Node _owner;
        internal ClassList(Node owner) { _owner = owner; }

        public void Add(string name)
        {
            _owner.ThrowIfDisposed();
            _owner.Element.SetClass(name, true);
        }
        public void Remove(string name)
        {
            _owner.ThrowIfDisposed();
            _owner.Element.SetClass(name, false);
        }
        public bool Contains(string name)
        {
            _owner.ThrowIfDisposed();
            return _owner.Element.HasClass(name);
        }
        public void Toggle(string name)
        {
            _owner.ThrowIfDisposed();
            if (Contains(name)) Remove(name); else Add(name);
        }
        public void Set(string name, bool on)
        {
            if (Contains(name) == on) return;
            if (on) Add(name); else Remove(name);
        }
        public void Replace(string oldName, string newName)
        {
            _owner.ThrowIfDisposed();
            ArgumentNullException.ThrowIfNull(oldName);
            ArgumentNullException.ThrowIfNull(newName);
            _owner.Element.ReplaceClass(oldName, newName);
        }
    }

    public class StyleSheet
    {
        internal readonly UIContext _ctx;
        internal StyleSheet(UIContext ctx) { _ctx = ctx; }

        void ThrowIfCtxDisposed()
        {
            if (_ctx.IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
        }

        /// <summary>注入 CSS 规则，释放返回的句柄即可撤销本批。解析失败时抛出带行列的 UIStyleException。</summary>
        public IDisposable Add(string css)
        {
            ThrowIfCtxDisposed();
            return _ctx.Host.AddStyleSheet(css ?? string.Empty);
        }

        /// <summary>清除运行时添加的规则，保留页面包自带的样式。</summary>
        public void Clear()
        {
            ThrowIfCtxDisposed();
            _ctx.Host.ClearStyleSheet();
        }
    }

    public sealed class UITemplate
    {
        internal readonly UIContext _ctx;
        readonly ITemplateHandle _sceneHandle;
        readonly string _pkg;
        readonly string _path;

        internal bool IsSceneSubtree => _sceneHandle != null && _sceneHandle.IsSceneSubtree;
        internal ulong SourceHandle => _sceneHandle?.SourceHandle ?? Node.RootSentinel;

        internal UITemplate(UIContext ctx, string pkg, string path)
        {
            _ctx = ctx;
            _pkg = pkg;
            _path = path;
        }

        internal UITemplate(UIContext ctx, ITemplateHandle handle)
        {
            _ctx = ctx;
            _sceneHandle = handle;
            _pkg = string.Empty;
            _path = handle?.Name ?? string.Empty;
        }

        public string Name => _path;

        public Container Instantiate()
        {
            if (_ctx != null && _ctx.IsDisposed)
                throw new ObjectDisposedException(nameof(UIContext));
            if (_sceneHandle != null)
            {
                return _sceneHandle.Instantiate()
                    ?? throw new UIPackageException("clone_subtree failed: invalid source node / no scene created");
            }
            return _ctx.Host.InstantiatePackage(_pkg, _path)
                ?? throw new UIPackageException(
                    $"instantiate failed: pkg='{_pkg}' comp='{_path}' " +
                    "(package not loaded / component not found / no scene created)");
        }
    }

    /// <summary>配置在 Start 时提交，同一节点同一属性仅保留最近一次提交的补间。</summary>
    public sealed class TweenBuilder
    {
        readonly Node _node;
        readonly TweenChannel _channel;
        readonly float[] _start = new float[8];
        readonly float[] _end = new float[8];
        EaseKind _ease = EaseKind.CubicBezier;
        float _bx1 = 0.25f, _by1 = 0.1f, _bx2 = 0.25f, _by2 = 1.0f;
        float _duration = 0.3f;
        float _delay;
        uint _repeat;
        bool _yoyo;
        uint _tag;
        Action<Node> _onComplete;
        TweenShadow[] _shadowStart;
        TweenShadow[] _shadowEnd;

        internal TweenBuilder(Node node, TweenChannel channel)
        {
            _node = node;
            _channel = channel;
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

        public TweenBuilder Duration(float seconds) { _duration = seconds; return this; }
        public TweenBuilder Delay(float seconds) { _delay = seconds; return this; }
        public TweenBuilder Ease(EaseKind kind) { _ease = kind; return this; }

        /// <summary>两个控制点的 x 坐标须在 0 到 1 之间。</summary>
        public TweenBuilder EaseBezier(float x1, float y1, float x2, float y2)
        {
            _ease = EaseKind.CubicBezier;
            _bx1 = x1; _by1 = y1; _bx2 = x2; _by2 = y2;
            return this;
        }

        /// <summary>extraRepeats 为首次播放后的额外次数，yoyo 在奇数次重复时反向播放。</summary>
        public TweenBuilder Repeat(uint extraRepeats, bool yoyo)
        {
            _repeat = extraRepeats;
            _yoyo = yoyo;
            return this;
        }

        public TweenBuilder Tag(uint tag) { _tag = tag; return this; }

        /// <summary>完成时触发一次。未显式设置 tag 时由运行时分配。</summary>
        public TweenBuilder OnComplete(Action<Node> onComplete) { _onComplete = onComplete; return this; }

        public void Start()
        {
            _node.ThrowIfDisposed();
            if (_ease == EaseKind.CubicBezier && (_bx1 < 0f || _bx1 > 1f || _bx2 < 0f || _bx2 > 1f))
                throw new UIContractException($"EaseBezier x1/x2 must be in [0,1] (got x1={_bx1}, x2={_bx2})");
            if (_channel == TweenChannel.BoxShadow)
            {
                if (_shadowStart == null || _shadowEnd == null)
                    throw new UIContractException("BoxShadow tween requires FromShadow(...) and ToShadow(...) list endpoints");
                if (_shadowStart.Length > 12 || _shadowEnd.Length > 12)
                    throw new UIContractException($"BoxShadow tween supports at most 12 layers per endpoint (got {_shadowStart.Length}/{_shadowEnd.Length})");
            }
            else if ((_channel == TweenChannel.Width || _channel == TweenChannel.Height) && _start[1] != _end[1])
            {
                throw new UIContractException(
                    $"Width/Height tween endpoints must share one length domain (start domain code {_start[1]}, end {_end[1]}) — px↔px / %↔% / vw↔vw");
            }
            var request = new TweenRequest(
                _channel, _start, _end, _shadowStart, _shadowEnd,
                _ease, _bx1, _by1, _bx2, _by2, _duration, _delay, _repeat, _yoyo, _tag);
            _node.Element.StartTween(request, _onComplete);
        }

        static void CopyValues(float[] dst, float[] src)
        {
            if (src == null) throw new ArgumentNullException(nameof(src));
            int n = Math.Min(src.Length, 8);
            for (int i = 0; i < n; i++) dst[i] = src[i];
            for (int i = n; i < 8; i++) dst[i] = 0f;
        }
    }

    public sealed class UIContext
    {
        internal readonly IStageHost Host;
        internal readonly Dictionary<string, Func<UIContext, ulong, CustomElement>> _componentFactories = new();
        readonly HashSet<string> _loadedPackages = new();
        StyleSheet _styleSheet;

        internal UIContext(IStageHost host)
        {
            Host = host ?? throw new ArgumentNullException(nameof(host));
        }

        internal bool IsDisposed => Host.IsDisposed;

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
            if (!IsDisposed) Host.PumpRemovedNodes();
        }

        internal void ResetLoadedPackages() => _loadedPackages.Clear();

        public Container Root
        {
            get
            {
                if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
                return Host.Root ?? throw new InvalidOperationException(
                    "Root accessed before create_root (harness/integration layer must create_root first)");
            }
        }

        public Node FocusedNode => IsDisposed ? null : Host.FocusedNode;

        public StyleSheet StyleSheet => _styleSheet ??= new StyleSheet(this);

        /// <summary>使用已注册字体测量文本。maxWidth 非正时不换行，未知字体会抛出 UIContractException。</summary>
        public TextMetrics MeasureText(string text, string fontFamily, float sizePx, float maxWidth = 0f)
        {
            if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
            if (string.IsNullOrEmpty(fontFamily))
                throw new ArgumentNullException(nameof(fontFamily));
            text ??= "";
            if (float.IsNaN(sizePx) || sizePx <= 0f)
                throw new UIContractException($"MeasureText: invalid font size {sizePx}");
            if (float.IsNaN(maxWidth))
                throw new UIContractException($"MeasureText: invalid maxWidth {maxWidth}");
            return Host.MeasureText(text, fontFamily, sizePx, maxWidth);
        }

        /// <summary>在当前舞台注册包内模板。同名重复加载抛出 UIContractException。</summary>
        public UIPackage LoadPackage(string name, byte[] bytes)
        {
            if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
            if (string.IsNullOrEmpty(name))
                throw new ArgumentNullException(nameof(name));
            if (bytes == null || bytes.Length == 0)
                throw new ArgumentNullException(nameof(bytes));
            if (_loadedPackages.Contains(name))
                throw new UIContractException(
                    $"package '{name}' is already loaded. Unload it first or use a different name.");
            Host.LoadPackage(name, bytes);
            _loadedPackages.Add(name);
            return new UIPackage(this, name);
        }

        /// <summary>移除包的模板。已创建的节点持有自己的实例数据。</summary>
        public void UnloadPackage(string name)
        {
            if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
            if (string.IsNullOrEmpty(name))
                throw new ArgumentNullException(nameof(name));
            if (!_loadedPackages.Contains(name))
                throw new UIContractException($"package '{name}' is not loaded. Load it first.");
            Host.UnloadPackage(name);
            _loadedPackages.Remove(name);
        }

        /// <summary>创建尚未挂载的 Container、AbsolutePanel、TextNode 或 Image。控件通过模板实例化。</summary>
        public T Create<T>() where T : Node
        {
            if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
            Type t = typeof(T);
            string tag;
            bool absolutePanel = false;
            if (t == typeof(Container)) tag = "div";
            else if (t == typeof(AbsolutePanel)) { tag = "div"; absolutePanel = true; }
            else if (t == typeof(TextNode)) tag = "span";
            else if (t == typeof(Image)) tag = "img";
            else
                throw new UIContractException(
                    $"Create<{t.Name}> is not allowed. Create<T> whitelist: " +
                    "Container, AbsolutePanel, TextNode, Image. " +
                    "Controls (Button, Slider, Toggle, ...) must be Instantiate'd, not Create'd.");
            var created = Host.CreateNode(tag, absolutePanel);
            if (created is not T typed)
                throw new InvalidOperationException($"create_node(\"{tag}\") failed (stage null / unknown kind)");
            return typed;
        }

        /// <summary>返回世界坐标处最上层的可交互节点，未命中时为 null。</summary>
        public Node Pick(YioVector2 globalPoint)
        {
            if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
            return Host.Pick(globalPoint);
        }

        /// <summary>按帧计时的延迟（秒）。非正延迟在下一次逻辑更新时执行。</summary>
        public void CallLater(float d, Action cb)
        {
            if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            Host.CallLater(d, cb);
        }

        /// <summary>下一次逻辑更新时执行一次。</summary>
        public void CallNextFrame(Action cb)
        {
            if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            Host.CallNextFrame(cb);
        }

        /// <summary>下一次布局完成后执行一次，可读取新挂载节点的几何。</summary>
        public void CallAfterLayout(Action cb)
        {
            if (IsDisposed) throw new ObjectDisposedException(nameof(UIContext));
            if (cb == null) throw new ArgumentNullException(nameof(cb));
            Host.CallAfterLayout(cb);
        }

        public bool IsPointerOnUI => !IsDisposed && Host.IsPointerOnUI;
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
            return new UITemplate(_ctx, _name, path).Instantiate();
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
