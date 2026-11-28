using System;
using System.Collections.Generic;

namespace Yio
{
    internal sealed class NodeRegistry
    {
        readonly UIContext context;
        readonly Dictionary<ulong, Node> nodes = new();
        readonly HashSet<ulong> constructing = new();
        readonly HashSet<Node> dirtyStyles = new();
        readonly HashSet<Node> dirtyTransforms = new();

        internal NodeRegistry(UIContext context) => this.context = context;
        internal int DirtyStyleCount => dirtyStyles.Count;
        internal int DirtyTransformCount => dirtyTransforms.Count;
        internal bool TryGet(ulong id, out Node node) => nodes.TryGetValue(id, out node);
        internal void Register(ulong id, Node node) => nodes.Add(id, node);
        internal void MarkStyleDirty(Node node) => dirtyStyles.Add(node);
        internal void MarkTransformDirty(Node node) => dirtyTransforms.Add(node);

        internal Node GetOrCreate(ulong id)
        {
            if (nodes.TryGetValue(id, out var node)) return node;
            if (!constructing.Add(id))
                throw new InvalidOperationException("A component can look itself up from OnConnected after its constructor returns.");
            try
            {
                node = NodeFactory.CreateTyped(context, id);
                if (node == null || node._ctx != context || node._id != id)
                    throw new UIContractException("The component factory must return the instance for the supplied context and node.");
                nodes.Add(id, node);
            }
            finally { constructing.Remove(id); }
            // A connection callback may find this node through its parent or synchronously retire it.
            if (node is CustomElement component) component.FireConnected();
            return node;
        }

        internal void FlushDirtyStyles()
        {
            foreach (var node in dirtyStyles) node._style?._mirror.FlushInline();
            dirtyStyles.Clear();
        }

        internal void FlushDirtyTransforms()
        {
            foreach (var node in dirtyTransforms) node._transform?.FlushTransform();
            dirtyTransforms.Clear();
        }

        internal void RetireAll()
        {
            var ids = new ulong[nodes.Count];
            nodes.Keys.CopyTo(ids, 0);
            Retire(ids);
        }

        internal void Retire(ReadOnlySpan<ulong> ids)
        {
            List<CustomElement> callbacks = null;
            // Consume the entire native handle batch before a callback can drain a newer one.
            foreach (ulong id in ids)
            {
                if (!nodes.Remove(id, out var node)) continue;
                node._disposed = true;
                dirtyStyles.Remove(node);
                dirtyTransforms.Remove(node);
                context.ReleaseNode(id);
                if (node is CustomElement component) (callbacks ??= new()).Add(component);
            }
            if (callbacks == null) return;
            List<Exception> failures = null;
            foreach (var component in callbacks)
            {
                try { component.FireDisconnected(); }
                catch (Exception error) { (failures ??= new()).Add(error); }
            }
            if (failures != null) throw new AggregateException("Component disconnect failed.", failures);
        }
    }
}
