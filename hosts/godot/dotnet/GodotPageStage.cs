using System;
using System.Collections.Generic;
using Godot;

namespace Yio
{
    /// <summary>One replaceable page on the standard Godot stage.</summary>
    public partial class GodotPageStage : Godot.Node
    {
        Control stage;
        readonly Dictionary<ulong, Node> nodes = new();

        public override void _Ready()
        {
            stage = GD.Load<PackedScene>("res://addons/yio/stage.tscn").Instantiate<Control>();
            stage.Name = "Stage";
            stage.Set("page_path", "");
            AddChild(stage);
        }

        public Container Instantiate(string package, string template)
        {
            if (stage == null || !IsInsideTree() || IsQueuedForDeletion()) return null;
            return Wrap(stage.Call("instantiate_page", package ?? "", template ?? "").AsGodotObject()) as Container;
        }

        public Vector2 ToViewport(Vector2 point) =>
            stage.Call("design_to_viewport", point).AsVector2();

        Node Wrap(GodotObject element)
        {
            if (!GodotObject.IsInstanceValid(element)) return null;
            int kindCode = element.Call("node_kind_code").AsInt32();
            if (kindCode < 0) return null;
            ulong id = element.GetInstanceId();
            if (nodes.TryGetValue(id, out var cached)) return cached;
            var kind = (NodeKind)kindCode;
            var node = NodeFactory.CreateTyped(null, id, kind);
            var binding = new Element(this, element, kind);
            node.AttachPageElement(binding);
            nodes.Add(id, node);
            element.Connect("released", Callable.From(() =>
            {
                nodes.Remove(id);
                node.RetirePageElement();
                binding.Release();
            }));
            return node;
        }

        sealed class Element(GodotPageStage stageOwner, GodotObject source, NodeKind kind) : IPageElement
        {
            GodotPageStage owner = stageOwner;
            GodotObject element = source;
            GodotObject Live => element ?? throw new ObjectDisposedException(nameof(Node));
            internal void Release()
            {
                element = null;
                owner = null;
            }

            public string Id => Live.Get("id").AsString();
            public Node Find(string id) => owner.Wrap(Live.Call("find", id).AsGodotObject());
            public IReadOnlyList<Node> Query(string selector)
            {
                var matches = (selector == null ? Live.Call("query") : Live.Call("query", selector)).AsGodotArray();
                var result = new List<Node>(matches.Count);
                foreach (var match in matches)
                {
                    if (owner?.Wrap(match.AsGodotObject()) is Node node)
                        result.Add(node);
                }
                return result;
            }

            public YioRect WorldRect
            {
                get
                {
                    var rect = Live.Get("rect").AsRect2();
                    return new YioRect(rect.Position.X, rect.Position.Y, rect.Size.X, rect.Size.Y);
                }
            }

            public string Text
            {
                get => Live.Get(TextProperty).AsString();
                set => Live.Set(TextProperty, value);
            }

            string TextProperty => kind == NodeKind.TextElement ? "text" :
                Live.HasMethod("child_at") ? "text_content" :
                throw new NotSupportedException($"TextContent on {kind} requires the managed stage.");

            public bool HasClass(string name) => Live.Call("has_class", name).AsBool();
            public void SetClass(string name, bool enabled)
            {
                if (!Live.Call("set_class", name, enabled).AsBool())
                    throw new ArgumentException("Invalid CSS class token.", nameof(name));
            }

            public void ReplaceClass(string oldName, string newName)
            {
                if (!Live.Call("replace_class", oldName, newName).AsBool())
                    throw new InvalidOperationException($"replace_class failed for node {Live.GetInstanceId()}");
            }

            public EventRegistration SubscribeClick(Action callback)
            {
                var callable = Callable.From(callback);
                if (Live.Connect("clicked", callable) != Error.Ok)
                    throw new InvalidOperationException("Could not subscribe to clicked.");
                return new EventRegistration(() => Live.Disconnect("clicked", callable));
            }

            public void Dispose()
            {
                if (owner.stage.Call("page_root").AsGodotObject() == Live)
                    owner.stage.Call("close_page");
                else
                    Live.Call("dispose");
            }
        }
    }
}
