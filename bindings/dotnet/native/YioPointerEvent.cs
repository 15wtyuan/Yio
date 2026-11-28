using System.Runtime.InteropServices;

namespace Yio.Bindings
{
    /// <summary>对应 Rust PointerEvent 的 C 布局。种类和按键各占一个字节，触点 ID 从偏移 4 开始。</summary>
    [StructLayout(LayoutKind.Sequential)]
    internal unsafe struct PointerEvent
    {
        public byte kind; // 0 按下，1 抬起，2 移动，3 取消。
        public byte button;
        public byte pad0;
        public byte pad1;
        public int touch_id; // -1 为鼠标，非负数为触点 ID。
        public float x;
        public float y;
    }
}
