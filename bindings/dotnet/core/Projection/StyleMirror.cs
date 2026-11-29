using System;
using System.Collections.Generic;
using System.Text;
using Yio.Bindings;

namespace Yio
{
    // Getters expose the last inline write. Computed values come from the stage.
    internal sealed unsafe class StyleMirror
    {
        readonly Node owner;
        readonly Dictionary<string, (object Value, string Css)> properties = new();

        internal StyleMirror(Node owner) => this.owner = owner;

        internal T? Get<T>(string property) where T : struct =>
            properties.TryGetValue(property, out var entry) ? (T)entry.Value : null;

        internal void Set(string property, object value)
        {
            owner.ThrowIfDisposed();
            string css = CssValueConvert.ToCss(value);
            if (css == null)
            {
                // An override already applied to the stage survives omission from the next batch.
                byte[] name = Encoding.UTF8.GetBytes(property);
                fixed (byte* ptr = name)
                    if (Native.yio_stage_unset_inline_override((StageHandle*)owner._ctx._stage, owner._id, ptr, (nuint)name.Length) != 0)
                        throw new UIContractException($"Could not clear {property} on node {owner._id}.");
                properties.Remove(property);
            }
            else
            {
                byte[] declaration = Encoding.UTF8.GetBytes(property + ":" + css);
                fixed (byte* ptr = declaration)
                    if (Native.yio_validate_inline_override(ptr, (nuint)declaration.Length) != 0)
                        throw new ArgumentException($"Unsupported inline declaration {property}: {css}", property);
                properties[property] = (value, css);
            }
            owner._ctx._registry.MarkStyleDirty(owner);
        }

        internal void FlushInline()
        {
            if (properties.Count == 0) return;
            var declarations = new StringBuilder();
            foreach (var (name, entry) in properties)
                declarations.Append(name).Append(':').Append(entry.Css).Append(';');
            byte[] bytes = Encoding.UTF8.GetBytes(declarations.ToString());
            fixed (byte* ptr = bytes)
                if (Native.yio_stage_set_inline_override((StageHandle*)owner._ctx._stage, owner._id, ptr, (nuint)bytes.Length) != 0)
                    throw new UIContractException($"Could not apply inline declarations to node {owner._id}.");
        }
    }
}
