using System;
using System.Text;
using Godot;
using Yio.Bindings;

namespace Yio
{
    internal sealed unsafe class GodotTextInput
    {
        readonly GodotStageDriver driver;
        ulong editing;
        string preedit = "";
        int cursor = -1;
        bool hidMouse;
        public GodotTextInput(GodotStageDriver driver) { this.driver = driver; }

        public void Frame()
        {
            var focused = driver.Host.Context.FocusedNode;
            ulong next = focused is TextField or TextArea or NumberField ? focused._id : 0;
            var h = (StageHandle*)driver.Host.StagePtr;
            var window = driver.GetWindow();
            if (next != editing)
            {
                SetPreedit("");
                editing = next;
                if (DisplayServer.HasFeature(DisplayServer.Feature.Ime))
                    DisplayServer.WindowSetImeActive(editing != 0, window.GetWindowId());
            }
            if (editing != 0 && DisplayServer.HasFeature(DisplayServer.Feature.Ime))
            {
                CursorRectRepr rect;
                var box = focused.Geometry.WorldRect;
                var anchor = Native.yio_stage_get_cursor_rect(h, editing, &rect) == 0
                    ? new Vector2(rect.x, rect.y + rect.h) : new Vector2(box.X, box.Y + box.Height);
                DisplayServer.WindowSetImePosition((Vector2I)driver.ToViewport(anchor), window.GetWindowId());
            }
            int shape = (int)Native.yio_stage_cursor_query(h);
            if (shape == cursor) return;
            cursor = shape;
            if (shape == 2 && Input.MouseMode == Input.MouseModeEnum.Visible)
            {
                hidMouse = true;
                Input.MouseMode = Input.MouseModeEnum.Hidden;
            }
            else if (shape != 2)
            {
                if (hidMouse && Input.MouseMode == Input.MouseModeEnum.Hidden) Input.MouseMode = Input.MouseModeEnum.Visible;
                hidMouse = false;
                Input.SetDefaultCursorShape(shape == 1 ? Input.CursorShape.PointingHand : Input.CursorShape.Arrow);
            }
        }

        public void SetPreedit(string value)
        {
            if (editing == 0 || preedit == value) return;
            preedit = value;
            var bytes = Encoding.UTF8.GetBytes(value);
            fixed (byte* data = bytes)
                Native.yio_stage_set_composition((StageHandle*)driver.Host.StagePtr, editing, data, (nuint)bytes.Length, 0);
        }

        public void Release()
        {
            SetPreedit("");
            if (editing != 0 && DisplayServer.HasFeature(DisplayServer.Feature.Ime))
                DisplayServer.WindowSetImeActive(false, driver.GetWindow().GetWindowId());
            if (hidMouse && Input.MouseMode == Input.MouseModeEnum.Hidden) Input.MouseMode = Input.MouseModeEnum.Visible;
            if (cursor == 1) Input.SetDefaultCursorShape(Input.CursorShape.Arrow);
            editing = 0;
            hidMouse = false;
            cursor = -1;
        }
    }
}
