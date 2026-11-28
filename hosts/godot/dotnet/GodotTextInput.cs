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
        int preeditCaret;
        Vector2I? imePosition;
        int cursor = -1;
        bool hidMouse;
        bool keyboardOpen;
        bool touchPressed;
        public GodotTextInput(GodotStageDriver driver) { this.driver = driver; }

        public bool HandleInput(InputEvent e)
        {
            if (e is InputEventScreenTouch { Pressed: true }) touchPressed = true;
            if (e is not InputEventKey key || !key.Pressed) return false;
            if (preedit.Length != 0 && key.Keycode is Key.Enter or Key.KpEnter)
                return true;
            if (key.Unicode >= 32) SetPreedit("");
            return false;
        }

        public void Frame()
        {
            var focused = driver.Host.Context.FocusedNode;
            bool writable = focused is TextField { ReadOnly: false } or TextArea { ReadOnly: false }
                or NumberField { ReadOnly: false };
            ulong next = writable ? focused._id : 0;
            var h = (StageHandle*)driver.Host.StagePtr;
            var window = driver.GetWindow();
            bool focusChanged = next != editing;
            if (focusChanged)
            {
                SetPreedit("");
                editing = next;
                imePosition = null;
                if (DisplayServer.HasFeature(DisplayServer.Feature.Ime))
                    DisplayServer.WindowSetImeActive(editing != 0, window.GetWindowId());
            }
            int keyboardHeight = 0;
            if (DisplayServer.HasFeature(DisplayServer.Feature.VirtualKeyboard))
            {
                keyboardHeight = DisplayServer.VirtualKeyboardGetHeight();
                if (editing == 0)
                    HideKeyboard();
                else if (focusChanged || (touchPressed && keyboardHeight == 0))
                    ShowKeyboard(focused, h);
            }
            touchPressed = false;
            if (editing != 0 && (keyboardHeight > 0 || DisplayServer.HasFeature(DisplayServer.Feature.Ime)))
            {
                CursorRectRepr rect;
                var box = focused.Geometry.WorldRect;
                var anchor = Native.yio_stage_get_cursor_rect(h, editing, &rect) == 0
                    ? new Vector2(rect.x, rect.y + rect.h) : new Vector2(box.X, box.Y + box.Height);
                driver.KeepCaretAboveKeyboard(anchor, keyboardHeight);
                if (DisplayServer.HasFeature(DisplayServer.Feature.Ime))
                {
                    var point = (Vector2I)(driver.GetViewport().GetScreenTransform() * driver.ToViewport(anchor)).Round();
                    if (point != imePosition)
                    {
                        DisplayServer.WindowSetImePosition(point, window.GetWindowId());
                        imePosition = point;
                    }
                }
            }
            else
                driver.KeepCaretAboveKeyboard(Vector2.Zero, 0);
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

        void ShowKeyboard(Yio.Node focused, StageHandle* stage)
        {
            string text = TextControlFFI.GetControlText(stage, editing);
            TextSelection selection = TextControlFFI.GetSelection(stage, editing);
            byte[] utf8 = Encoding.UTF8.GetBytes(text);
            int start = Encoding.UTF8.GetCharCount(utf8, 0, Math.Clamp(selection.Start, 0, utf8.Length));
            int end = Encoding.UTF8.GetCharCount(utf8, 0, Math.Clamp(selection.End, 0, utf8.Length));
            var type = focused switch
            {
                TextArea => DisplayServer.VirtualKeyboardType.Multiline,
                NumberField => DisplayServer.VirtualKeyboardType.NumberDecimal,
                _ => DisplayServer.VirtualKeyboardType.Default
            };
            int limit = TextControlFFI.GetControlMaxLength(stage, editing);
            var box = focused.Geometry.WorldRect;
            var transform = driver.GetViewport().GetScreenTransform() * driver.LayoutTransform;
            var rect = transform * new Rect2(box.X, box.Y, box.Width, box.Height);
            DisplayServer.VirtualKeyboardShow(text, rect, type, limit > 0 ? limit : -1,
                Math.Min(start, end), Math.Max(start, end));
            keyboardOpen = true;
        }

        void HideKeyboard()
        {
            if (!keyboardOpen) return;
            DisplayServer.VirtualKeyboardHide();
            keyboardOpen = false;
        }

        public void SetPreedit(string value, int caret = 0)
        {
            if (editing == 0 || (preedit == value && preeditCaret == caret)) return;
            preedit = value;
            preeditCaret = caret;
            int byteOffset = 0, characters = 0;
            foreach (var rune in value.EnumerateRunes())
            {
                if (characters++ >= caret) break;
                byteOffset += rune.Utf8SequenceLength;
            }
            var bytes = Encoding.UTF8.GetBytes(value);
            fixed (byte* data = bytes)
                Native.yio_stage_set_composition((StageHandle*)driver.Host.StagePtr, editing, data, (nuint)bytes.Length, (nuint)byteOffset);
        }

        public void Release()
        {
            HideKeyboard();
            touchPressed = false;
            driver.KeepCaretAboveKeyboard(Vector2.Zero, 0);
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
