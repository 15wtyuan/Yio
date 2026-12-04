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

    /// <summary>长按后松开仍可触发点击。需要抑制该点击时，用事件的 TouchId 调用 CancelClick。</summary>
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

    /// <summary>滚动容器停靠到新的吸附页时发出。</summary>
    public sealed class PageChangedEvent
    {
        internal Node _container;
        internal int _pageIndex;
        public Node Container { get { return _container; } }
        /// <summary>零基吸附页索引。</summary>
        public int PageIndex { get { return _pageIndex; } }
    }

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

    // 关键帧和命名标记由对应的 AnimationHandle 接收。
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
        public string PropertyName { get { return _propertyName; } }
    }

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

    /// <summary>单行文本框通过回车提交时发出。</summary>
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
        public bool Expanded { get { return _expanded; } }
    }

    /// <summary>滚动吸附位置稳定后派发，页码从 0 起算。</summary>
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
        public int PageIndex { get { return _pageIndex; } }
    }

    // Handlers receive event structs by value. Copies must see the same propagation flags
    // and forward stop requests back into the shared stage router.
    internal sealed class RouteEventCore
    {
        internal Node Target, CurrentTarget;
        internal bool _defaultPrevented, _propagationStopped, _immediateStopped;
        internal Action _onStopPropagation, _onStopImmediatePropagation;

        internal void StopPropagation()
        {
            _propagationStopped = true;
            _onStopPropagation?.Invoke();
        }

        internal void StopImmediatePropagation()
        {
            _immediateStopped = _propagationStopped = true;
            _onStopImmediatePropagation?.Invoke();
        }

        internal void PreventDefault() => _defaultPrevented = true;
    }

    internal interface IRouteEventCore
    {
        RouteEventCore Core { get; }
    }
}
