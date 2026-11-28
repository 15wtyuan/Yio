using System;
using System.Collections.Generic;
using Yio.Bindings;

namespace Yio
{
    // Handlers receive event structs by value. Copies must see the same propagation flags.
    internal sealed class RouteEventCore
    {
        internal Node Target, CurrentTarget;
        internal bool _defaultPrevented, _propagationStopped, _immediateStopped;
        internal void StopPropagation() => _propagationStopped = true;
        internal void StopImmediatePropagation() => _immediateStopped = _propagationStopped = true;
        internal void PreventDefault() => _defaultPrevented = true;
    }

    internal interface IRouteEventCore
    {
        RouteEventCore Core { get; }
    }

    internal sealed unsafe class EventBus
    {
        readonly UIContext context;
        readonly Dictionary<ulong, Dictionary<(Type, bool), List<Listener>>> nodes = new();

        abstract class Listener
        {
            internal EventRegistration Registration;
            internal abstract void Release();
        }

        sealed class Listener<T> : Listener
        {
            internal Action<T> Callback;
            internal bool Once;
            internal override void Release()
            {
                Callback = null;
                Registration.Forget();
            }
        }

        internal EventBus(UIContext context) => this.context = context;

        internal EventRegistration Subscribe<T>(ulong node, Action<T> handler, bool capture, bool once)
            where T : IRouteEvent
        {
            if (!typeof(IRouteEventCore).IsAssignableFrom(typeof(T)))
                throw new ArgumentException($"Unsupported Yio event type {typeof(T).Name}");
            if (!nodes.TryGetValue(node, out var groups))
                nodes.Add(node, groups = new());
            var key = (typeof(T), capture);
            if (!groups.TryGetValue(key, out var listeners))
                groups.Add(key, listeners = new());

            var listener = new Listener<T> { Callback = handler, Once = once };
            listener.Registration = new EventRegistration(() =>
            {
                listener.Release();
                listeners.Remove(listener);
                if (listeners.Count == 0) groups.Remove(key);
                if (groups.Count == 0) nodes.Remove(node);
            });
            listeners.Add(listener);
            return listener.Registration;
        }

        internal void RemoveNode(ulong node)
        {
            if (!nodes.Remove(node, out var groups)) return;
            foreach (var listeners in groups.Values)
                foreach (var listener in listeners) listener.Release();
        }

        internal void Dispatch<T>(ulong target, T evt) where T : IRouteEvent, IRouteEventCore
        {
            if (nodes.Count == 0) return;
            var stage = (StageHandle*)context._stage;
            var ancestors = new List<ulong>();
            ulong scope = evt is KeyDownEvent or KeyUpEvent or ClickEvent or PointerDownEvent or PointerUpEvent
                or PointerMoveEvent or DragStartEvent or DragMoveEvent or DragEndEvent or LongPressEvent
                ? Native.yio_stage_modal_scope(stage,target) : Node.RootSentinel;
            for (var child = target; child != scope;)
            {
                var parent = Native.yio_node_parent(stage,child);
                if (parent == Node.RootSentinel) break;
                ancestors.Add(parent);
                child = parent;
            }

            for (int i = ancestors.Count - 1; i >= 0; i--)
            {
                Invoke(ancestors[i], true, evt);
                if (evt.Core._propagationStopped) return;
            }
            DispatchTargetOnly(target, evt);
            foreach (var ancestor in ancestors)
            {
                if (evt.Core._propagationStopped) return;
                Invoke(ancestor, false, evt);
            }
        }

        internal void DispatchTargetOnly<T>(ulong target, T evt) where T : IRouteEvent, IRouteEventCore
        {
            Invoke(target, true, evt);
            if (!evt.Core._immediateStopped) Invoke(target, false, evt);
        }

        void Invoke<T>(ulong id, bool capture, T evt) where T : IRouteEvent, IRouteEventCore
        {
            if (!nodes.TryGetValue(id, out var groups) ||
                !groups.TryGetValue((typeof(T), capture), out var listeners) ||
                !context._registry.TryGet(id, out var current) || current._disposed) return;
            evt.Core.CurrentTarget = current;
            // Callbacks may unsubscribe, retire a node, or synchronously dispatch the same event.
            foreach (Listener<T> listener in listeners.ToArray())
            {
                var callback = listener.Callback;
                if (callback == null) continue;
                if (listener.Once) listener.Registration.Dispose();
                callback(evt);
                if (evt.Core._immediateStopped) break;
            }
        }
    }
}
