using System;
using System.Globalization;

namespace Yio
{
    // A null CSS value removes the inline override. Numbers use the CSS decimal separator.
    internal static class CssValueConvert
    {

        internal static string ToCss(Length l)
        {
            switch (l.Unit)
            {
                case LengthUnit.Px:      return $"{l.Value.ToString(CultureInfo.InvariantCulture)}px";
                case LengthUnit.Percent: return $"{l.Value.ToString(CultureInfo.InvariantCulture)}%";
                case LengthUnit.Auto:    return "auto";
                case LengthUnit.Unset:   return null;
                default:                 throw new ArgumentOutOfRangeException(nameof(l), l.Unit, "unknown LengthUnit");
            }
        }

        internal static string ToCss(YioColor c)
        {
            if (c.IsUnset) return null;
            byte r = ClampToByte(c.R);
            byte g = ClampToByte(c.G);
            byte b = ClampToByte(c.B);
            byte a = ClampToByte(c.A);
            return $"#{r:x2}{g:x2}{b:x2}{a:x2}";
        }

        internal static string ToCss(Thickness t)
        {
            return FormattableString.Invariant($"{t.Top}px {t.Right}px {t.Bottom}px {t.Left}px");
        }

        internal static string ToCss(float f) => f.ToString(CultureInfo.InvariantCulture);

        internal static string ToCss(int i) => i.ToString(CultureInfo.InvariantCulture);

        internal static string ToCss(DisplayMode v) => v switch
        {
            DisplayMode.Unset => null,
            DisplayMode.Block => "block",
            DisplayMode.Flex  => "flex",
            DisplayMode.None  => "none",
            _ => throw BadEnum(v),
        };

        internal static string ToCss(FlexDirection v) => v switch
        {
            FlexDirection.Unset         => null,
            FlexDirection.Row           => "row",
            FlexDirection.RowReverse    => "row-reverse",
            FlexDirection.Column        => "column",
            FlexDirection.ColumnReverse => "column-reverse",
            _ => throw BadEnum(v),
        };

        internal static string ToCss(FlexWrap v) => v switch
        {
            FlexWrap.Unset       => null,
            FlexWrap.NoWrap      => "nowrap",
            FlexWrap.Wrap        => "wrap",
            FlexWrap.WrapReverse => "wrap-reverse",
            _ => throw BadEnum(v),
        };

        internal static string ToCss(JustifyContent v) => v switch
        {
            JustifyContent.Unset        => null,
            JustifyContent.FlexStart    => "flex-start",
            JustifyContent.FlexEnd      => "flex-end",
            JustifyContent.Center       => "center",
            JustifyContent.SpaceBetween => "space-between",
            JustifyContent.SpaceAround  => "space-around",
            JustifyContent.SpaceEvenly  => "space-evenly",
            _ => throw BadEnum(v),
        };

        internal static string ToCss(AlignItems v) => v switch
        {
            AlignItems.Unset     => null,
            AlignItems.Stretch   => "stretch",
            AlignItems.FlexStart => "flex-start",
            AlignItems.FlexEnd   => "flex-end",
            AlignItems.Center    => "center",
            AlignItems.Baseline  => "baseline",
            _ => throw BadEnum(v),
        };

        internal static string ToCss(Overflow v) => v switch
        {
            // The runtime uses hidden for clipped overflow.
            Overflow.Unset   => null,
            Overflow.Visible => "visible",
            Overflow.Clip    => "hidden",
            Overflow.Auto    => "auto",
            Overflow.Scroll  => "scroll",
            _ => throw BadEnum(v),
        };

        internal static string ToCss(PositionMode v) => v switch
        {
            PositionMode.Unset    => null,
            PositionMode.Static   => "static",
            PositionMode.Relative => "relative",
            PositionMode.Absolute => "absolute",
            _ => throw BadEnum(v),
        };

        internal static string ToCss(object value) => value switch
        {
            Length l         => ToCss(l),
            YioColor c       => ToCss(c),
            Thickness t      => ToCss(t),
            float f          => ToCss(f),
            int i            => ToCss(i),
            DisplayMode v    => ToCss(v),
            FlexDirection v  => ToCss(v),
            FlexWrap v       => ToCss(v),
            JustifyContent v => ToCss(v),
            AlignItems v     => ToCss(v),
            Overflow v       => ToCss(v),
            PositionMode v   => ToCss(v),
            null             => throw new ArgumentNullException(nameof(value)),
            _                => throw new ArgumentException($"unsupported css value type: {value.GetType()}", nameof(value)),
        };

        private static byte ClampToByte(float f)
        {
            if (!float.IsFinite(f)) throw new ArgumentOutOfRangeException(nameof(f), "Color channels must be finite.");
            return (byte)MathF.Round(Math.Clamp(f, 0f, 1f) * 255f, MidpointRounding.AwayFromZero);
        }

        private static ArgumentException BadEnum<T>(T v) =>
            new ArgumentException($"unsupported {typeof(T).Name} value: {v}", nameof(v));
    }
}
