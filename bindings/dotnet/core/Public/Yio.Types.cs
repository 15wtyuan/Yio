using System;

#pragma warning disable CS0169, CS0067, CS0649

namespace Yio
{
    public readonly struct Length
    {
        public float Value { get; }
        public LengthUnit Unit { get; }
        private Length(float value, LengthUnit unit) { Value = value; Unit = unit; }
        public static Length Px(float v) => new Length(v, LengthUnit.Px);
        public static Length Pct(float v) => new Length(v, LengthUnit.Percent);
        public static Length Auto() => new Length(0f, LengthUnit.Auto);
        public static Length Unset() => new Length(0f, LengthUnit.Unset); // 写入 Unset 可撤销该行内覆盖。
    }

    public enum LengthUnit { Px, Percent, Auto, Unset }

    public readonly struct Thickness
    {
        public float Left { get; }
        public float Top { get; }
        public float Right { get; }
        public float Bottom { get; }
        public Thickness(float left, float top, float right, float bottom)
        {
            Left = left; Top = top; Right = right; Bottom = bottom;
        }
    }

    public readonly struct YioColor
    {
        public float R { get; }
        public float G { get; }
        public float B { get; }
        public float A { get; }
        public bool IsUnset { get; }

        /// <summary>RGBA 各分量范围为 0 到 1。</summary>
        public YioColor(float r, float g, float b, float a = 1f) : this(r, g, b, a, isUnset: false) { }
        private YioColor(float r, float g, float b, float a, bool isUnset)
        {
            R = r; G = g; B = b; A = a; IsUnset = isUnset;
        }
        public static YioColor Unset => new YioColor(0f, 0f, 0f, 0f, isUnset: true);
    }

    public readonly struct YioVector2
    {
        public float X { get; }
        public float Y { get; }
        public YioVector2(float x, float y) { X = x; Y = y; }
        public static YioVector2 Zero => default;
        public static YioVector2 One => new YioVector2(1f, 1f);
    }

    /// <summary>坐标原点在左上角，宽和高以设计像素计。</summary>
    public readonly struct YioRect
    {
        public float X { get; }
        public float Y { get; }
        public float Width { get; }
        public float Height { get; }
        internal YioRect(float x, float y, float w, float h)
        {
            X = x; Y = y; Width = w; Height = h;
        }
    }

    public enum DisplayMode { Unset, Block, Flex, None }
    public enum FlexDirection { Unset, Row, RowReverse, Column, ColumnReverse }
    public enum FlexWrap { Unset, NoWrap, Wrap, WrapReverse }
    public enum JustifyContent { Unset, FlexStart, FlexEnd, Center, SpaceBetween, SpaceAround, SpaceEvenly }
    public enum AlignItems { Unset, Stretch, FlexStart, FlexEnd, Center, Baseline }
    public enum Overflow { Unset, Visible, Clip, Auto, Scroll }
    public enum PositionMode { Unset, Static, Relative, Absolute }
    public enum ScrollBehavior { Instant, Smooth }
    public enum TextAlign { Left, Center, Right }

    /// <summary>自动模式随焦点切换选中项，手动模式等到用户用 Enter 或空格确认。</summary>
    public enum TabActivation { Automatic, Manual }

    /// <summary>Transform 依次提供平移 x/y、缩放 x/y 和旋转弧度。通道编号与原生 ABI 共用。</summary>
    public enum TweenChannel
    {
        Opacity = 0, Translate = 1, Scale = 2, Rotation = 3,
        BgColor = 4, TextColor = 5, Transform = 6,
        Width = 7, Height = 8, FlexGrow = 9, BoxShadow = 10, Filter = 11,
    }

    /// <summary>宽高补间两端须使用相同的长度单位。</summary>
    public enum LenDomain
    {
        Px = 0, Pct = 1, Vw = 2, Vh = 3, Vmin = 4, Vmax = 5,
    }

    /// <summary>两端层数不同时，较短的一端用透明阴影补齐。任意对应层的 inset 不同，整组阴影在中点切换。</summary>
    public struct TweenShadow
    {
        public float OffsetX, OffsetY, Spread, Blur;
        public float R, G, B, A;
        public bool Inset;

        public static TweenShadow Outer(float ox, float oy, float blur, float spread, float r, float g, float b, float a)
            => new TweenShadow { OffsetX = ox, OffsetY = oy, Blur = blur, Spread = spread, R = r, G = g, B = b, A = a, Inset = false };
        public static TweenShadow InsetShadow(float ox, float oy, float blur, float spread, float r, float g, float b, float a)
            => new TweenShadow { OffsetX = ox, OffsetY = oy, Blur = blur, Spread = spread, R = r, G = g, B = b, A = a, Inset = true };
    }

    /// <summary>缓动类型编号属于原生 ABI，与 CSS 的 easing 关键字相对应。</summary>
    public enum EaseKind
    {
        Linear = 0, QuadIn = 1, QuadOut = 2, QuadInOut = 3,
        CubicIn = 4, CubicOut = 5, CubicInOut = 6,
        BackIn = 7, BackOut = 8, BackInOut = 9,
        StepEnd = 10, StepStart = 11,
        CubicBezier = 12,
        ElasticIn = 13, ElasticOut = 14, ElasticInOut = 15,
        BounceIn = 16, BounceOut = 17, BounceInOut = 18,
    }

    public enum PointerButton { Left, Middle, Right }

    public enum YioKeyCode
    {
        None = 0,
        Enter = 13,
        Escape = 27,
        Tab = 9,
        Space = 32,
        Backspace = 8,
        Delete = 127,
        Left = 276,
        Right = 275,
        Up = 273,
        Down = 274,
        Home = 278, End = 279,
        A = 97, B = 98, C = 99, D = 100, E = 101, F = 102, G = 103,
        H = 104, I = 105, J = 106, K = 107, L = 108, M = 109,
        N = 110, O = 111, P = 112, Q = 113, R = 114, S = 115,
        T = 116, U = 117, V = 118, W = 119, X = 120, Y = 121, Z = 122,
        D0 = 48, D1 = 49, D2 = 50, D3 = 51, D4 = 52,
        D5 = 53, D6 = 54, D7 = 55, D8 = 56, D9 = 57,
        F1 = 282, F2 = 283, F3 = 284, F4 = 285, F5 = 286, F6 = 287,
        F7 = 288, F8 = 289, F9 = 290, F10 = 291, F11 = 292, F12 = 293,
    }

    [Flags]
    public enum KeyModifiers { None = 0, Shift = 1, Control = 2, Alt = 4 }

    public struct ValueChangedEvent<T>
    {
        // 原生值变更事件只携带新值，OldValue 为类型的默认值。
        internal T _oldValue;
        internal T _newValue;
        public T OldValue { get { return _oldValue; } }
        public T NewValue { get { return _newValue; } }
    }

    public struct SelectionChangedEvent
    {
        // 原生选择事件不含旧索引，OldIndex 为 -1。
        internal int _oldIndex;
        internal int _newIndex;
        public int OldIndex { get { return _oldIndex; } }
        public int NewIndex { get { return _newIndex; } }
        // 原生选项事件只携带新值，OldValue 为 null。
        internal string _oldValue;
        internal string _newValue;
        public string OldValue { get { return _oldValue; } }
        public string NewValue { get { return _newValue; } }
    }

    /// <summary>UTF-8 字节选区 [Start, End)，两端相等表示插入光标。</summary>
    public struct TextSelection
    {
        public int Start { get; set; }
        public int End { get; set; }

        public TextSelection(int start, int end)
        {
            Start = start;
            End = end;
        }
    }

    /// <summary>调用不满足当前节点或上下文的 API 约定。</summary>
    public class UIContractException : Exception
    {
        public UIContractException(string message) : base(message) { }
        public UIContractException(string message, Exception inner) : base(message, inner) { }
    }

    /// <summary>页面包加载、卸载或实例化失败。</summary>
    public class UIPackageException : Exception
    {
        public UIPackageException(string message) : base(message) { }
        public UIPackageException(string message, Exception inner) : base(message, inner) { }
    }

    /// <summary>运行时样式解析失败。Line 和 Column 可用于定位错误。</summary>
    public class UIStyleException : Exception
    {
        /// <summary>CSS 源码行号，从 1 开始，0 表示没有定位信息。</summary>
        public uint Line { get; }
        /// <summary>CSS 源码列号，从 1 开始，0 表示没有定位信息。</summary>
        public uint Column { get; }

        public UIStyleException() { }
        public UIStyleException(string message) : base(message) { }
        public UIStyleException(string message, Exception inner) : base(message, inner) { }
        public UIStyleException(string message, uint line, uint column) : base(message)
        {
            Line = line;
            Column = column;
        }
    }
}
