using System;
using System.Collections.Generic;

namespace Yio
{
    /// <summary>从当前发布的游戏资源读取文件，缺少文件时返回 null。</summary>
    public interface IYioLoadSource
    {
        string ReadText(string relPath);
        byte[] ReadBytes(string relPath);
        /// <summary>按逻辑包名读取 ui 目录中的 .pkg.bin 文件。</summary>
        byte[] ReadPackageBytes(string pkgName);
        /// <summary>字体文件名包含扩展名，路径相对于字体目录。</summary>
        byte[] ReadFontBytes(string fontFile);
    }

    public sealed class YioBootstrapper
    {
        readonly YioHost _host;
        readonly IYioLoadSource _io;
        readonly Action<string> _warn;

        public YioBootstrapper(YioHost host, IYioLoadSource io, Action<string> warn)
        {
            _host = host ?? throw new ArgumentNullException(nameof(host));
            _io = io ?? throw new ArgumentNullException(nameof(io));
            _warn = warn ?? (_ => { });
        }

        public sealed class BootResult
        {
            public readonly List<AtlasManifest> Atlases;
            public int PackagesLoaded;
            internal BootResult(List<AtlasManifest> atlases, int packagesLoaded)
            {
                Atlases = atlases;
                PackagesLoaded = packagesLoaded;
            }
        }

        /// <summary>缺少包或图集时报告警告后继续。已找到的包无法解析时抛出异常。</summary>
        public BootResult Boot(RuntimeManifest runtime)
        {
            if (runtime == null) throw new ArgumentNullException(nameof(runtime));

            int loaded = 0;
            foreach (var pkgName in runtime.packages ?? new List<string>())
            {
                byte[] bytes = _io.ReadPackageBytes(pkgName);
                if (bytes != null && bytes.Length > 0)
                {
                    _host.Context.LoadPackage(pkgName, bytes);
                    loaded++;
                }
                else
                    _warn($"Package not found: ui/{pkgName}.pkg.bin");
            }

            var atlases = new List<AtlasManifest>();
            foreach (var atlasName in runtime.atlases ?? new List<string>())
            {
                string atlasJson = _io.ReadText($"atlas/{atlasName}.atlas.json");
                if (string.IsNullOrEmpty(atlasJson))
                {
                    _warn($"atlas.json not found: atlas/{atlasName}.atlas.json");
                    continue;
                }
                try { atlases.Add(AtlasManifest.ParseAtlas(atlasJson)); }
                catch (Exception e) { _warn($"Failed to parse atlas/{atlasName}.atlas.json: {e.Message}"); }
            }

            var sizes = MergeSpriteSizes(atlases);
            if (sizes.Count > 0)
            {
                int n = sizes.Count;
                var paths = new string[n];
                var ws = new uint[n];
                var hs = new uint[n];
                for (int i = 0; i < n; i++)
                {
                    paths[i] = sizes[i].key;
                    ws[i] = sizes[i].w;
                    hs[i] = sizes[i].h;
                }
                _host.SetImageSizes(paths, ws, hs);
            }

            return new BootResult(atlases, loaded);
        }

        /// <summary>使用共享资源宿主时，由调用方保证字体只注册一次。</summary>
        public void RegisterFonts(RuntimeManifest runtime)
        {
            if (runtime?.fonts == null) return;
            var fallbacks = new List<string>();
            foreach (var rf in runtime.fonts)
            {
                if (string.IsNullOrEmpty(rf.family) || string.IsNullOrEmpty(rf.file)) continue;
                byte[] bytes = _io.ReadFontBytes(rf.file);
                if (bytes != null)
                    _host.RegisterFont(rf.family, bytes, rf.@default);
                if (rf.fallback)
                    fallbacks.Add(rf.family);
            }
            if (fallbacks.Count > 0)
                _host.SetFallbackFamilies(fallbacks);
        }

        /// <summary>按清单顺序合并图片尺寸。同名资源以首次出现为准。</summary>
        public static List<(string key, uint w, uint h)> MergeSpriteSizes(List<AtlasManifest> atlases)
        {
            var result = new List<(string, uint, uint)>();
            if (atlases == null) return result;
            var seen = new HashSet<string>();
            foreach (var atlas in atlases)
            {
                if (atlas?.sprites == null) continue;
                foreach (var kv in atlas.sprites)
                {
                    if (!seen.Add(kv.Key)) continue;
                    var orig = kv.Value.orig;
                    if (orig == null || orig.Length < 2) continue;
                    result.Add((kv.Key, (uint)orig[0], (uint)orig[1]));
                }
            }
            return result;
        }
    }
}
