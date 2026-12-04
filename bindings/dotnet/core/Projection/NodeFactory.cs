using System;

namespace Yio
{
    internal static class NodeFactory
    {
        internal static Node CreateTyped(UIContext ctx, ulong id, NodeKind kind, string customTag = null, bool absolutePanel = false)
        {
            if (kind == NodeKind.Container && absolutePanel)
                return new AbsolutePanel(ctx, id);

            return kind switch
            {
                NodeKind.Container     => new Container(ctx, id),
                NodeKind.TextElement   => new TextElement(ctx, id),
                NodeKind.ListItem      => new ListItem(ctx, id),
                NodeKind.Button        => new Button(ctx, id),
                NodeKind.ListView      => new ListView(ctx, id),

                NodeKind.TextNode      => new TextNode(ctx, id),
                NodeKind.Image         => new Image(ctx, id),

                NodeKind.TextField     => new TextField(ctx, id),
                NodeKind.NumberField   => new NumberField(ctx, id),
                NodeKind.Slider        => new Slider(ctx, id),
                NodeKind.Toggle        => new Toggle(ctx, id),
                NodeKind.RadioButton   => new RadioButton(ctx, id),
                NodeKind.TextArea      => new TextArea(ctx, id),
                NodeKind.Dropdown      => new Dropdown(ctx, id),
                NodeKind.ProgressBar   => new ProgressBar(ctx, id),

                NodeKind.OptionItem    => new OptionItem(ctx, id),
                NodeKind.Slot          => new Slot(ctx, id),
                NodeKind.CustomElement => CreateCustomRouted(ctx, id, customTag),

                NodeKind.TabList       => new TabList(ctx, id),
                NodeKind.Tab           => new Tab(ctx, id),

                NodeKind.Tree          => new Tree(ctx, id),
                NodeKind.TreeItem      => new TreeItem(ctx, id),

                NodeKind.Link          => new Link(ctx, id),
                NodeKind.LineBreak     => new LineBreak(ctx, id),

                _ => new Container(ctx, id),
            };
        }

        sealed class LineBreak : Node
        {
            internal LineBreak(UIContext ctx, ulong id) : base(ctx, id) { }
        }

        static Node CreateCustomRouted(UIContext ctx, ulong id, string tag)
        {
            if (ctx != null && !string.IsNullOrEmpty(tag) && ctx._componentFactories.TryGetValue(tag, out var factory))
            {
                var created = factory(ctx, id);
                if (created == null || created._ctx != ctx || created._id != id)
                    throw new UIContractException("The component factory must return the instance for the supplied context and node.");
                return created;
            }
            return new CustomElement(ctx, id);
        }
    }
}
