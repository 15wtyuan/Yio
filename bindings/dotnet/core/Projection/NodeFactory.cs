
using Yio.Bindings;
using System;

namespace Yio
{
    internal static unsafe class NodeFactory
    {
        internal static Node CreateTyped(UIContext ctx, ulong id)
        {
            StageHandle* h = (StageHandle*)ctx._stage.ToPointer();

            byte kind = 0xFF;
            int rc = Native.yio_stage_get_node_kind(h, id, &kind);
            if (rc != 0)
                throw new InvalidOperationException(
                    $"get_node_kind(node_id={id}) failed (rc={rc}); node not live or stage handle invalid");

            return CreateTyped(ctx, id, (NodeKind)kind);
        }

        internal static Node CreateTyped(UIContext ctx, ulong id, NodeKind kind)
        {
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

                NodeKind.OptionItem     => new OptionItem(ctx, id),
                NodeKind.Slot           => new Slot(ctx, id),
                NodeKind.CustomElement  => ctx == null ? new CustomElement(ctx, id) : CreateCustomRouted(ctx, id),

                NodeKind.TabList        => new TabList(ctx, id),
                NodeKind.Tab            => new Tab(ctx, id),

                NodeKind.Tree           => new Tree(ctx, id),
                NodeKind.TreeItem       => new TreeItem(ctx, id),

                NodeKind.Link           => new Link(ctx, id),
                NodeKind.LineBreak      => new LineBreak(ctx, id),

                _ => new Container(ctx, id),
            };
        }

        sealed class LineBreak : Node
        {
            internal LineBreak(UIContext ctx, ulong id) : base(ctx, id) { }
        }

        static Node CreateCustomRouted(UIContext ctx, ulong id)
        {
            var stage = (StageHandle*)ctx._stage;
            string tag = TextControlFFI.ReadText(stage, id,
                (h, buf, cap, len) => Native.yio_stage_get_custom_tag(h, id, buf, cap, len));
            return ctx._componentFactories.TryGetValue(tag, out var factory)
                ? factory(ctx, id) : new CustomElement(ctx, id);
        }
    }
}
