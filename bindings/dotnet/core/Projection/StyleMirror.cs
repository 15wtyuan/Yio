using System;
using System.Collections.Generic;

namespace Yio
{
    // Getters expose the last inline write. Computed values come from the stage.
    internal sealed class StyleMirror
    {
        readonly Node owner;
        readonly Dictionary<string, object> properties = new();

        internal StyleMirror(Node owner) => this.owner = owner;

        internal T? Get<T>(string property) where T : struct =>
            properties.TryGetValue(property, out var value) ? (T)value : null;

        internal void Set(string property, object value)
        {
            owner.ThrowIfDisposed();
            string css = CssValueConvert.ToCss(value);
            if (!owner.Element.SetInlineProperty(property, css))
            {
                if (css == null)
                    throw new UIContractException($"Could not clear {property} on node {owner._id}.");
                throw new ArgumentException($"Unsupported inline declaration {property}: {css}", property);
            }
            if (css == null) properties.Remove(property);
            else properties[property] = value;
        }
    }
}
