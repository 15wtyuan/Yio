using System;
using System.Collections.Generic;
using Godot;

namespace Yio
{
    public struct GodotSpriteLookup
    {
        public Rid Tex;
        /// <summary>图集区域的归一化坐标，依次为 u0、v0、u1、v1。</summary>
        public Vector4 UvRect;
        public int OrigW;
        public int OrigH;
        public bool Found;
        /// <summary>仅受闲置回收管理的图片图集页带此键。</summary>
        public (int AtlasIdx, int Page)? PageKey;
    }

    public sealed class GodotSpriteResolver
    {
        struct PageEntry
        {
            public ImageTexture Tex;
            public float LastUsed;
        }

        Dictionary<string, (int atlasIdx, int page, Vector4 uv, int ow, int oh)> _sprites;
        readonly Dictionary<(int, int), PageEntry> _pageCache = new();
        internal readonly Dictionary<string, Texture2D> SceneTextures = new();
        readonly Dictionary<string, GodotSpriteLookup> _fontPages = new();
        List<List<string>> _atlasPages;
        Func<string, ImageTexture> _loadPage;
        readonly HashSet<string> _warned = new();
        readonly List<(int, int)> _evictScratch = new();

        /// <summary>按真实时间计算图片图集页的闲置秒数。设为零或负值可关闭回收。</summary>
        public float PageEvictionGraceSeconds { get; set; } = 10f;
        /// <summary>页缓存条目数，包含已记录的加载失败。</summary>
        public int PagesAlive => _pageCache.Count;
        /// <summary>已回收的图集页总次数。</summary>
        public int PagesEvictedTotal { get; private set; }

        public void Init(List<AtlasManifest> atlases, Func<string, ImageTexture> loadPage)
        {
            _sprites = new Dictionary<string, (int, int, Vector4, int, int)>();
            _pageCache.Clear();
            _fontPages.Clear();
            _warned.Clear();
            _loadPage = loadPage;
            _atlasPages = new List<List<string>>();
            if (atlases == null) return;

            for (int ai = 0; ai < atlases.Count; ai++)
            {
                var atlas = atlases[ai];
                _atlasPages.Add(atlas.pages ?? new List<string>());
                if (atlas.sprites == null) continue;
                foreach (var kv in atlas.sprites)
                {
                    var e = kv.Value;
                    if (e.uv == null || e.uv.Length < 4 || e.orig == null || e.orig.Length < 2)
                        continue;
                    _sprites[kv.Key] = (ai, e.page,
                        SpriteUvRange(e.uv[0], e.uv[1], e.uv[2], e.uv[3]),
                        e.orig[0], e.orig[1]);
                }
            }
        }

        // 绘制协议的图片顶边是 v=1。Godot 纹理与 PNG 清单从顶边 v=0 起算。
        static Vector4 SpriteUvRange(float left, float top, float right, float bottom)
            => new(left, bottom, right, top);

        /// <summary>依次查找场景纹理、字体页和图片图集，未命中时 Found 为 false。</summary>
        public GodotSpriteLookup GetSprite(string path)
        {
            if (string.IsNullOrEmpty(path)) return default;
            if (SceneTextures.TryGetValue(path, out var texture))
                return new GodotSpriteLookup { Found = true, Tex = texture.GetRid(), UvRect = SpriteUvRange(0,0,1,1),
                    OrigW = texture.GetWidth(), OrigH = texture.GetHeight() };
            if (_fontPages.TryGetValue(path, out var fp)) return fp;
            if (_sprites != null && _sprites.TryGetValue(path, out var s))
            {
                var look = new GodotSpriteLookup
                {
                    Found = true,
                    PageKey = (s.atlasIdx, s.page),
                    OrigW = s.ow,
                    OrigH = s.oh,
                    UvRect = s.uv,
                };
                if (TryGetPageTex(s.atlasIdx, s.page, out var tex))
                {
                    look.Tex = tex.GetRid();
                    return look;
                }
                if (_warned.Add(path))
                    GD.PrintErr($"[GodotSpriteResolver] page texture unavailable for '{path}'");
                look.Found = false;
                return look;
            }
            if (_warned.Add(path))
                GD.Print($"[GodotSpriteResolver] sprite miss: '{path}'");
            return default;
        }

        public void RegisterFontAtlasPage(string path, ImageTexture tex)
        {
            _fontPages[path] = new GodotSpriteLookup
            {
                Found = true,
                Tex = tex.GetRid(),
                // 字形网格已使用字体页内的归一化 UV。
                UvRect = new Vector4(0f, 0f, 1f, 1f),
            };
        }

        bool TryGetPageTex(int atlasIdx, int page, out ImageTexture tex)
        {
            if (_pageCache.TryGetValue((atlasIdx, page), out var entry))
            {
                tex = entry.Tex;
                if (tex != null && PageEvictionGraceSeconds > 0f)
                    StampPage((atlasIdx, page));
                return tex != null;
            }
            tex = null;
            if (_loadPage == null || _atlasPages == null
                || atlasIdx >= _atlasPages.Count || page >= _atlasPages[atlasIdx].Count)
                return false;
            string fileName = _atlasPages[atlasIdx][page];
            tex = _loadPage(fileName);
            _pageCache[(atlasIdx, page)] = new PageEntry { Tex = tex, LastUsed = NowSeconds };  // 缓存失败结果，避免每帧重试。
            return tex != null;
        }

        public void StampPage((int AtlasIdx, int Page) key)
        {
            if (_pageCache.TryGetValue(key, out var e) && e.Tex != null)
            {
                e.LastUsed = NowSeconds;
                _pageCache[key] = e;
            }
        }

        public void Sweep()
        {
            float grace = PageEvictionGraceSeconds;
            if (grace <= 0f || _pageCache.Count == 0) return;
            float now = NowSeconds;
            _evictScratch.Clear();
            foreach (var kv in _pageCache)
                if (kv.Value.Tex != null && now - kv.Value.LastUsed > grace)
                    _evictScratch.Add(kv.Key);
            foreach (var key in _evictScratch)
            {
                _pageCache[key].Tex?.Dispose();
                _pageCache.Remove(key);
                PagesEvictedTotal++;
            }
        }

        static float NowSeconds => Time.GetTicksMsec() / 1000f;

        public void Clear()
        {
            foreach (var kv in _pageCache)
                kv.Value.Tex?.Dispose();
            _pageCache.Clear();
            // 字体页的 ImageTexture 由后端持有和释放。
            _fontPages.Clear();
            _sprites?.Clear();
            SceneTextures.Clear();
        }
    }
}
