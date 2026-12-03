using System;
using System.Collections.Generic;

namespace Yio
{
    // A page owner supplies live objects. No borrowed native addresses cross this boundary.
    internal interface IPageElement
    {
        string Id { get; }
        Node Find(string id);
        IReadOnlyList<Node> Query(string selector);
        YioRect WorldRect { get; }
        string Text { get; set; }
        bool HasClass(string name);
        void SetClass(string name, bool enabled);
        void ReplaceClass(string oldName, string newName);
        EventRegistration SubscribeClick(Action callback);
        void Dispose();
    }
}
