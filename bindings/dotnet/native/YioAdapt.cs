using System.Runtime.InteropServices;

namespace Yio.Bindings
{
    /// <summary>对应 Rust AdaptResult 的 C 布局。根尺寸以设计像素计，偏移以屏幕像素计。</summary>
    [StructLayout(LayoutKind.Sequential)]
    internal unsafe partial struct AdaptResult
    {
        public float scale;
        public float root_w;
        public float root_h;
        public float offset_x;
        public float offset_y;
    }

    /// <summary>模式编号与 Rust AdaptMode 共用。</summary>
    internal static class YioAdaptMode
    {
        public const uint Letterbox = 0;
        public const uint FitWidth = 1;
        public const uint FitHeight = 2;

        public static uint? FromString(string s) => s switch
        {
            "letterbox" => Letterbox,
            "fit-width" => FitWidth,
            "fit-height" => FitHeight,
            _ => null,
        };
    }
}
