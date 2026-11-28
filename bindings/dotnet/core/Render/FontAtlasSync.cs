using System;
using System.Buffers;

namespace Yio
{
    public static class FontAtlasPath
    {
        public static string Format(uint page) => $"yio://font-atlas/p{page}";
    }

    public static unsafe class FontAtlasSync
    {
        // Public name from the original API. Only the initial stack buffer has this limit.
        public const int MaxDirty = 16;
        public delegate int DirtyPagesFn(uint* buf, nuint cap);
        public delegate int GetPageFn(uint page, uint* w, uint* h, byte* buf, nuint cap);
        public delegate void UploadFn(uint page, uint w, uint h, byte[] buf, int len);
        public delegate void WarnFn(string message);

        public static void Pull(DirtyPagesFn dirtyPages, GetPageFn getPage, Action clearDirty,
                                UploadFn upload, WarnFn warn)
        {
            Span<uint> pages = stackalloc uint[MaxDirty];
            int count;
            while (true)
            {
                fixed (uint* ids = pages) count = dirtyPages(ids, (nuint)pages.Length);
                if (count <= 0) return;
                // The native API returns the number copied. A full buffer may be truncated.
                if (count < pages.Length) break;
                pages = new uint[checked(Math.Max(count + 1, pages.Length * 2))];
            }

            foreach (uint page in pages[..count])
            {
                uint width = 0, height = 0;
                int size = getPage(page, &width, &height, null, 0);
                if (size <= 0)
                {
                    warn($"Font atlas page {page} is unavailable.");
                    return;
                }
                var buffer = ArrayPool<byte>.Shared.Rent(size);
                try
                {
                    int copied;
                    fixed (byte* pixels = buffer)
                        copied = getPage(page, &width, &height, pixels, (nuint)size);
                    if (copied != size)
                    {
                        warn($"Font atlas page {page} changed size during upload.");
                        return;
                    }
                    upload(page, width, height, buffer, copied);
                }
                finally { ArrayPool<byte>.Shared.Return(buffer); }
            }
            // Clearing acknowledges every page, including those beyond the first buffer.
            clearDirty();
        }
    }
}
