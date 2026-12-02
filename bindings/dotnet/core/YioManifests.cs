using System;
using System.Collections.Generic;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Text.Json.Serialization.Metadata;

namespace Yio
{
    public class RuntimeManifest
    {
        public int version;
        public List<string> packages = new();
        public List<string> atlases = new();
        public List<RuntimeFont> fonts = new();
        public DesignDim design;
        public string match_mode;
        public string page_layout;

        public static RuntimeManifest ParseRuntime(string json)
        {
            var manifest = ManifestJson.Read(json, ManifestJson.Default.RuntimeManifest);
            if (manifest.packages == null || manifest.packages.Contains(null) ||
                manifest.atlases == null || manifest.atlases.Contains(null) ||
                manifest.fonts == null || manifest.fonts.Contains(null))
                throw new FormatException("Package, atlas and font lists must contain valid entries.");
            return manifest;
        }
    }

    public class DesignDim
    {
        public float w;
        public float h;
    }

    public class RuntimeFont
    {
        public string family;
        public string file;
        public bool @default;
        public bool fallback;
    }

    public class AtlasManifest
    {
        public List<string> pages = new();
        public Dictionary<string, SpriteEntry> sprites = new();

        public static AtlasManifest ParseAtlas(string json)
        {
            var manifest = ManifestJson.Read(json, ManifestJson.Default.AtlasManifest);
            if (manifest.pages == null || manifest.pages.Contains(null) || manifest.sprites == null)
                throw new FormatException("Invalid atlas page or sprite table.");
            foreach (var (name, sprite) in manifest.sprites)
            {
                if (sprite.uv is { Length: not 4 } || sprite.orig is { Length: not 2 })
                    throw new FormatException($"Invalid UV rectangle or pixel size for sprite '{name}'.");
            }
            return manifest;
        }
    }

    public struct SpriteEntry
    {
        public int page;
        public float[] uv;
        public int[] orig;
    }

    [JsonSourceGenerationOptions(IncludeFields = true, AllowTrailingCommas = true)]
    [JsonSerializable(typeof(RuntimeManifest))]
    [JsonSerializable(typeof(AtlasManifest))]
    internal partial class ManifestJson : JsonSerializerContext
    {
        internal static T Read<T>(string json, JsonTypeInfo<T> type) where T : class
        {
            try
            {
                return JsonSerializer.Deserialize(json, type) ?? throw new FormatException("Expected a manifest object.");
            }
            catch (JsonException error)
            {
                throw new FormatException(error.Message, error);
            }
        }
    }
}
