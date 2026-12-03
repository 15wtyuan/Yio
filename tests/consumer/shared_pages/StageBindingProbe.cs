using System;
using Godot.Collections;

namespace Yio
{
    public partial class GodotPageStage
    {
        public Dictionary CheckBindingContracts()
        {
            var root = stage.Call("page_root").AsGodotObject();
            var source = root.Call("find", "rich").AsGodotObject();
            var label = Wrap(root).Get<TextElement>("rich");
            bool identifiesScope = false;
            try { label.Get<Node>("missing"); }
            catch (UIContractException error)
            {
                identifiesScope = error.Message.Contains($"id={source.GetInstanceId()})");
            }
            bool rejectsNull = false;
            try { label.Classes.Replace("before", null); }
            catch (ArgumentNullException) { rejectsNull = true; }

            // Native removal and the released signal are separate phases of the frame.
            stage.Get("_document").AsGodotObject().Call("remove_subtree", source.Get("_handle"));
            bool ignoresRemoved = Wrap(source) == null;
            string failure = "";
            try { label.Classes.Replace("before", "after"); }
            catch (Exception error) { failure = error.GetType().Name; }
            stage.Get("_api").AsGodotObject().Call("retire_removed");
            return new Dictionary
            {
                ["scope_id"] = identifiesScope, ["rejects_null_class"] = rejectsNull, ["replace_failure"] = failure,
                ["removed_ignored"] = ignoresRemoved,
                ["released_ignored"] = label.IsDisposed && Wrap(source) == null
            };
        }
    }
}
