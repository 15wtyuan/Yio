using System;
using System.Collections.Generic;

namespace Yio
{
    internal sealed class ClickSubscriptions
    {
        readonly Dictionary<Action, IDisposable> handlers = new();

        internal void Add(Action handler, Func<Action, IDisposable> subscribe)
        {
            if (handler != null && !handlers.ContainsKey(handler))
                handlers.Add(handler, subscribe(handler));
        }

        internal void Remove(Action handler)
        {
            if (handler != null && handlers.Remove(handler, out var subscription))
                subscription.Dispose();
        }

        // The owning registry disconnects the whole node during retirement.
        internal void Forget() => handlers.Clear();
    }
}
