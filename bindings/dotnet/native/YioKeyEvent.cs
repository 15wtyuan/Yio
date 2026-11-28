using System.Runtime.InteropServices;

namespace Yio.Bindings
{
    /// <summary>对应 Rust KeyEvent 的 C 布局，共 8 字节。</summary>
    [StructLayout(LayoutKind.Sequential)]
    internal unsafe struct KeyEvent
    {
        public uint key_code;
        public byte modifiers; // 位 0、1、2 分别代表 Shift、Ctrl、Alt。
        public bool is_down;
        public byte pad0;
        public byte pad1;
    }
}
