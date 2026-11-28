using Godot;
using System;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Loader;
using System.Text.Json;

namespace Yio
{
    internal static class GodotNativeRuntime
    {
        static bool registered;
        static IntPtr native;

        internal static unsafe void EnsureLoaded()
        {
            if (!registered)
            {
                var assembly = typeof(Bindings.Native).Assembly;
                AssemblyLoadContext.GetLoadContext(assembly).ResolvingUnmanagedDll += Resolve;
                registered = true;
            }
            var actual = Marshal.PtrToStringUTF8((IntPtr)Bindings.Native.yio_release_version());
            using var document = JsonDocument.Parse(Godot.FileAccess.GetFileAsString("res://addons/yio/package.json"));
            var expected = document.RootElement.GetProperty("version").GetString();
            if (actual != expected) throw new InvalidOperationException($"Yio native {actual}, installed addon {expected}. Close the game and run yio upgrade.");
        }

        static IntPtr Resolve(Assembly assembly, string name)
        {
            if (name != "yio_ffi_c" || assembly != typeof(Bindings.Native).Assembly) return IntPtr.Zero;
            if (native != IntPtr.Zero) return native;
            var filename = OperatingSystem.IsWindows() ? "yio_ffi_c.dll" : "libyio_ffi_c.so";
            if (OS.HasFeature("android"))
            {
                NativeLibrary.TryLoad(filename, out native);
                return native;
            }
            foreach (var path in new[] {ProjectSettings.GlobalizePath("res://addons/yio/bin/" + filename),
                                        Path.Combine(Path.GetDirectoryName(OS.GetExecutablePath()), filename),
                                        Path.Combine(AppContext.BaseDirectory, filename)})
                if (NativeLibrary.TryLoad(path, out native)) return native;
            return IntPtr.Zero;
        }
    }
}
