using Godot;
using System;
using System.Text;
using Yio.Bindings;

namespace Yio
{
    internal static unsafe class GodotClipboard
    {
        static readonly Native.yio_register_clipboard_set_fn_delegate write = Write;
        static readonly Native.yio_register_clipboard_get_fn_delegate read = Read;
        // The native reader borrows this pinned UTF-8 buffer until its next call.
        static byte[] lastRead = Array.Empty<byte>();

        internal static void Register()
        {
            if (DisplayServer.HasFeature(DisplayServer.Feature.Clipboard))
                Native.yio_register_clipboard(write, read);
        }

        internal static void Unregister()
        {
            Native.yio_register_clipboard(null, null);
            lastRead = Array.Empty<byte>();
        }

        static int Write(byte* data, nuint length)
        {
            try
            {
                var text = Encoding.UTF8.GetString(new ReadOnlySpan<byte>(data, checked((int)length)));
                DisplayServer.ClipboardSet(text);
                return DisplayServer.ClipboardGet() == text ? 0 : -1;
            }
            catch (Exception error)
            {
                GD.PushWarning($"Yio clipboard write failed: {error.Message}");
                return -1;
            }
        }

        static int Read(byte** data, nuint* length)
        {
            *data = null;
            *length = 0;
            try
            {
                var text = DisplayServer.ClipboardGet();
                var bytes = GC.AllocateUninitializedArray<byte>(Encoding.UTF8.GetByteCount(text), pinned: true);
                Encoding.UTF8.GetBytes(text, bytes);
                lastRead = bytes;
                fixed (byte* ptr = lastRead) *data = ptr;
                *length = (nuint)bytes.Length;
                return 0;
            }
            catch (Exception error)
            {
                GD.PushWarning($"Yio clipboard read failed: {error.Message}");
                return -1;
            }
        }
    }
}
