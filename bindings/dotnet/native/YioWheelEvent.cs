using System.Runtime.InteropServices;

namespace Yio.Bindings
{
    /// <summary>对应 Rust WheelEvent 的 C 布局。位置以设计像素计，滚动量以滚轮刻度计。</summary>
    [StructLayout(LayoutKind.Sequential)]
    internal unsafe struct WheelEvent
    {
        public float x;
        public float y;
        public float delta_x;
        public float delta_y;
    }
}
