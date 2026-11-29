using System;
using System.Collections.Generic;
using Godot;

namespace Yio
{
    public sealed class GodotCanvasShader : IDisposable
    {
        public ShaderMaterial Material { get; internal set; }
        internal IDisposable Lifetime;
        public void Dispose() => Lifetime?.Dispose();
    }

    public partial class GodotStageDriver
    {
        readonly Dictionary<ulong, GodotCanvasShader> shaders = new();
        public int ShaderBindingCount => shaders.Count;

        public GodotCanvasShader BindCanvasShader(Yio.Image slot, Shader shader, Texture2D texture = null)
        {
            CheckSlot(slot);
            if (!GodotObject.IsInstanceValid(shader) || shader.GetMode() != Shader.Mode.CanvasItem)
                throw new ArgumentException("Expected a canvas_item shader.", nameof(shader));
            if (texture != null && !GodotObject.IsInstanceValid(texture))
                throw new ArgumentException("Expected a live texture.", nameof(texture));
            if (shaders.TryGetValue(slot._id, out var old)) old.Dispose();

            var view = new SubViewport {
                Size = texture == null ? SlotSize(slot) : (Vector2I)texture.GetSize(),
                Disable3D = true, TransparentBg = true, World2D = new World2D(),
                RenderTargetUpdateMode = SubViewport.UpdateMode.WhenVisible,
            };
            AddChild(view);
            var binding = new GodotCanvasShader { Material = new ShaderMaterial { Shader = shader } };
            Control surface = texture == null ? new ColorRect() : new TextureRect {
                Texture = texture, ExpandMode = TextureRect.ExpandModeEnum.IgnoreSize
            };
            view.AddChild(surface);
            surface.SetAnchorsAndOffsetsPreset(Control.LayoutPreset.FullRect);
            surface.Material = binding.Material;

            ulong id = view.GetInstanceId();
            string key = "yio-texture://" + id.ToString(System.Globalization.CultureInfo.InvariantCulture);
            _backend.Sprites.SceneTextures.Add(key, view.GetTexture());
            binding.Lifetime = Track(() => {
                if (slot.IsDisposed) return false;
                if (texture == null)
                {
                    var size = SlotSize(slot);
                    if (view.Size != size) view.Size = size;
                }
                return true;
            }, () => {
                binding.Lifetime = null;
                shaders.Remove(slot._id);
                if (!slot.IsDisposed) _host.SetImageTexture(slot._id, 0);
                _backend.Sprites.SceneTextures.Remove(key);
                if (Alive(view)) view.QueueFree();
                binding.Material.Dispose();
                binding.Material = null;
            });
            shaders.Add(slot._id, binding);
            if (_host.SetImageTexture(slot._id, id) != 0)
            {
                binding.Dispose();
                throw new InvalidOperationException("Cannot bind the shader to this image.");
            }
            return binding;
        }
    }
}
