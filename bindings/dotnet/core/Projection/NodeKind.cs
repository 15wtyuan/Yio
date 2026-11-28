namespace Yio
{
    // Native get_node_kind ABI. Value 18 identifies a template blueprint.
    internal enum NodeKind : byte
    {
        Container     = 0,
        TextNode      = 1,
        TextElement   = 2,
        Button        = 3,
        Image         = 4,
        TextField     = 5,
        NumberField   = 6,
        Slider        = 7,
        Toggle        = 8,
        RadioButton   = 9,
        TextArea      = 10,
        Dropdown      = 11,
        OptionItem    = 12,
        ProgressBar   = 13,
        ListView      = 14,
        ListItem      = 15,
        Slot          = 16,
        CustomElement = 17,
        TabList = 19,
        Tab     = 20,
        Link    = 21,
        Tree     = 22,
        TreeItem = 23,
        LineBreak = 24,
    }
}
