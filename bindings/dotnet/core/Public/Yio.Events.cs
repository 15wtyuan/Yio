using System;

#pragma warning disable CS0169, CS0067, CS0649

namespace Yio
{
    public interface IRouteEvent
    {
        Node Target { get; }
        Node CurrentTarget { get; }
        bool DefaultPrevented { get; }
        bool PropagationStopped { get; }
        bool ImmediatePropagationStopped { get; }
        void StopPropagation();
        void StopImmediatePropagation();
        void PreventDefault();
    }

    public sealed class EventRegistration : IDisposable
    {
        Action unsubscribe;
        internal EventRegistration(Action unsubscribe) => this.unsubscribe = unsubscribe;
        internal void Forget() => unsubscribe = null;
        public void Dispose()
        {
            var remove = unsubscribe;
            unsubscribe = null;
            remove?.Invoke();
        }
    }

    public struct PointerDownEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        internal PointerButton _button;
        internal int _touchId;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
        public PointerButton Button { get { return _button; } }
        public int TouchId { get { return _touchId; } }
    }

    public struct PointerUpEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        internal PointerButton _button;
        internal int _touchId;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
        public PointerButton Button { get { return _button; } }
        public int TouchId { get { return _touchId; } }
    }

    public struct PointerMoveEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        internal float _deltaX;
        internal float _deltaY;
        internal int _touchId;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
        public float DeltaX { get { return _deltaX; } }
        public float DeltaY { get { return _deltaY; } }
        public int TouchId { get { return _touchId; } }
    }

    public struct PointerEnterEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
    }

    public struct PointerLeaveEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
    }

    /// <summary>
    /// 长按（按住 ≥1.5s，与 Click 独立触发——不互斥）。长按后松手仍会照常发 Click
    /// （core 语义），不要 Click 的业务在 LongPress handler 里调
    /// <see cref="Node.CancelClick"/>（touchId 从本事件取）。
    /// </summary>
    public struct LongPressEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        internal int _touchId;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
        public int TouchId { get { return _touchId; } }
    }

    public struct ClickEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        internal int _clickCount;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
        public int ClickCount { get { return _clickCount; } }
    }

    public struct DragStartEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        internal YioVector2 _startPosition;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
        public YioVector2 StartPosition { get { return _startPosition; } }
    }

    public struct DragMoveEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        internal float _deltaX;
        internal float _deltaY;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
        public float DeltaX { get { return _deltaX; } }
        public float DeltaY { get { return _deltaY; } }
    }

    public struct DragEndEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioVector2 _position;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioVector2 Position { get { return _position; } }
    }

    public struct KeyDownEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioKeyCode _key;
        internal KeyModifiers _modifiers;
        internal bool _repeat;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioKeyCode Key { get { return _key; } }
        public KeyModifiers Modifiers { get { return _modifiers; } }
        public bool Repeat { get { return _repeat; } }
    }

    public struct KeyUpEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal YioKeyCode _key;
        internal KeyModifiers _modifiers;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public YioKeyCode Key { get { return _key; } }
        public KeyModifiers Modifiers { get { return _modifiers; } }
    }

    public struct FocusEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal Node _previousFocused;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public Node PreviousFocused { get { return _previousFocused; } }
    }

    public struct BlurEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal Node _newFocused;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public Node NewFocused { get { return _newFocused; } }
    }

    public struct ScrollChangedEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal float _scrollX;
        internal float _scrollY;
        internal float _deltaScrollX;
        internal float _deltaScrollY;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public float ScrollX { get { return _scrollX; } }
        public float ScrollY { get { return _scrollY; } }
        public float DeltaX { get { return _deltaScrollX; } }
        public float DeltaY { get { return _deltaScrollY; } }
    }

    // 滚动吸附页落定（core EVT_PAGE_CHANGED = 31，#59）。demux 解 stream 后派
    // ControlPageChangedEvent（internal route struct，见文件尾），Node.PageChanged
    // 订阅翻译为本公共事件。
    public sealed class PageChangedEvent
    {
        internal Node _container;
        internal int _pageIndex;
        /// <summary>落定的 snap 容器节点。</summary>
        public Node Container { get { return _container; } }
        /// <summary>落定页码（吸附点序，0 起）。</summary>
        public int PageIndex { get { return _pageIndex; } }
    }

    // 18/19/20 = 真 core 事件源（crates/core/src/event.rs）：class 触发 + node.Play
    // 都发，demux 直读 stream 填 AnimationName（字符串表索引读回）。END 另兼容 v1 的
    // TweenComplete（type=16）→ AnimationEnd 分流（transition 旧路径，既有测试锁定）。
    public struct AnimationStartEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal string _animationName;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public string AnimationName { get { return _animationName; } }
    }

    public struct AnimationEndEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal string _animationName;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        // 经 TweenComplete（core 产，prop 名装 click_count）。
        public string AnimationName { get { return _animationName; } }
    }

    public struct AnimationIterationEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal string _animationName;
        internal int _iterationCount;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public string AnimationName { get { return _animationName; } }
        public int IterationCount { get { return _iterationCount; } }
    }

    // OnKey 跨越 / @yio-hook 跨越。不广播 EventBus——demux 按 playerKey 查 AnimationHandle 实例
    // 直接触发 OnKey(pct)/OnHook(name) 回调（回调是 Action，无事件参数）；struct 仅作载荷
    // 载体（字段供句柄路由读取 / 调试）。
    public struct AnimationKeyEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal string _animationName;
        internal float _percent;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public string AnimationName { get { return _animationName; } }
        public float Percent { get { return _percent; } }
    }

    public struct AnimationHookEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal string _animationName;
        internal string _hookName;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        public string AnimationName { get { return _animationName; } }
        public string HookName { get { return _hookName; } }
    }

    public struct TransitionEndEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal string _propertyName;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        // 经 TweenComplete（core 产，prop 名装 click_count）。
        public string PropertyName { get { return _propertyName; } }
    }

    // ValueChangedEvent<T> 是冻结公共 struct 但不实现 IRouteEvent（泛型 + 无 _core），不能直接走
    // EventBus。这三个 internal route struct 携 raw payload 经 EventBus 路由；控件类（Slider/Toggle/
    // RadioButton）的 ValueChanged/CheckedChanged 事件访问器订阅它们，翻译为公共 ValueChangedEvent<*>。
    // 这套 internal→public 翻译是 Button.Clicked backing-dict 模式的控件对应（On<ClickEvent> e=>value()）。
    //
    // payload 来自 core EVT_* EventRecord：VALUE_CHANGED/CHANGE_COMMITTED 用 x（float），
    // CHECKED_CHANGED 用 pad[0]（0/1）。core stream 不携旧值，故这些 struct 只装新值；
    // 翻译出的 ValueChangedEvent<*>.OldValue 留 default（core 契约同 web change 事件只给新值）。
    internal struct ControlValueChangedEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal float _value;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        internal float Value { get { return _value; } }
    }

    internal struct ControlCheckedChangedEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal bool _checked;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        internal bool Checked { get { return _checked; } }
    }

    internal struct ControlChangeCommittedEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal float _value;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        internal float Value { get { return _value; } }
    }

    // 单行文本框 Enter 提交（core EVT_SUBMITTED，type=25）。无 raw payload（node_id 指向提交控件）——
    // 提交时的当前 value 由控件类的 Submitted 访问器在触发时回读 get_control_text（文本值不进
    // EventRecord，同 ControlValueChangedEvent 的文本框语义）。TextArea 不订阅此事件（多行框
    // Enter 插换行，不提交）。
    internal struct ControlSubmittedEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
    }

    // Dropdown 选中项变更（core EVT_SELECTION_CHANGED，touch_id=新 selected_index）。route struct 携 raw
    // payload 经 EventBus 路由；Dropdown.SelectionChanged 订阅它并翻译为公共 SelectionChangedEvent。
    // core stream 不携 OldIndex（同 ControlValueChangedEvent 的「只报新值」语义）——翻译出的
    // SelectionChangedEvent.OldIndex 留 sentinel -1（NewIndex 由 demux 解出的 index 填）。
    internal struct ControlSelectionChangedEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal int _newIndex;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        internal int NewIndex { get { return _newIndex; } }
    }

    // Tree branch 条目展开/折叠（core EVT_EXPAND_CHANGED，touch_id=新态 1/0，#8）。
    // TreeItem.ExpandedChanged 订阅本 route struct（demux 解 EVT_EXPAND_CHANGED 后派）。
    internal struct ControlExpandChangedEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal bool _expanded;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        /// <summary>展开新态（true=展开 / false=折叠）。</summary>
        public bool Expanded { get { return _expanded; } }
    }

    // 滚动吸附页落定（core EVT_PAGE_CHANGED，touch_id=页码，#59）。
    // Node.PageChanged 订阅本 route struct（demux 解 EVT_PAGE_CHANGED 后派）。
    internal struct ControlPageChangedEvent : IRouteEvent, IRouteEventCore
    {
        internal RouteEventCore _core;
        RouteEventCore IRouteEventCore.Core => _core;
        internal int _pageIndex;
        public Node Target => _core.Target;
        public Node CurrentTarget => _core.CurrentTarget;
        public bool DefaultPrevented => _core._defaultPrevented;
        public bool PropagationStopped => _core._propagationStopped;
        public void StopPropagation() => _core.StopPropagation();
        public void PreventDefault() => _core.PreventDefault();
        public bool ImmediatePropagationStopped => _core._immediateStopped;
        public void StopImmediatePropagation() => _core.StopImmediatePropagation();
        /// <summary>落定页码（吸附点序，0 起）。</summary>
        public int PageIndex { get { return _pageIndex; } }
    }
}
