using System.Collections.Generic;
using Godot;
using Yio.Bindings;

namespace Yio
{
    public sealed unsafe class GodotInputCollector
    {
        readonly List<PointerEvent> _pointerEdge = new();
        readonly List<KeyEvent> _keys = new();
        readonly List<uint> _text = new();
        Vector2 _mousePos;  // 入队时已转换为设计坐标。
        float _wheelX, _wheelY;
        readonly Dictionary<int, Vector2> touches = new();

        internal float MapScale = 1f;
        internal float MapOffX;
        internal float MapOffY;

        Vector2 ScreenToDesign(Vector2 screen)
        {
            float s = MapScale > 0 ? MapScale : 1f;
            return new Vector2((screen.X - MapOffX) / s, (screen.Y - MapOffY) / s);
        }

        /// <summary>缓存 Godot 窗口事件，供下一次舞台更新读取。</summary>
        public void OnInputEvent(InputEvent e)
        {
            if (e.Device == InputEvent.DeviceIdEmulation) return;
            if (e is InputEventScreenTouch touch)
            {
                if (!touch.Pressed && !touches.ContainsKey(touch.Index)) return;
                Touch(touch.Index, touch.Position, touch.Canceled ? (byte)3 : touch.Pressed ? (byte)0 : (byte)1);
                if (!touch.Pressed || touch.Canceled) touches.Remove(touch.Index);
                return;
            }
            if (e is InputEventScreenDrag drag)
            {
                if (touches.ContainsKey(drag.Index)) Touch(drag.Index, drag.Position, 2);
                return;
            }
            if (touches.Count != 0 && e is InputEventMouse) return;
            if (e is InputEventMouseButton mb)
            {
                var d = ScreenToDesign(mb.Position);
                _mousePos = d;
                switch (mb.ButtonIndex)
                {
                    case MouseButton.Left:
                    case MouseButton.Middle:
                    case MouseButton.Right:
                        _pointerEdge.Add(new PointerEvent
                        {
                            kind = mb.Pressed ? (byte)0 : (byte)1,
                            button = (byte)(mb.ButtonIndex == MouseButton.Left ? 0
                                : mb.ButtonIndex == MouseButton.Middle ? 1 : 2),
                            pad0 = 0, pad1 = 0, touch_id = -1,
                            x = _mousePos.X, y = _mousePos.Y,
                        });
                        break;
                    case MouseButton.WheelUp when mb.Pressed: _wheelY += mb.Factor; break;
                    case MouseButton.WheelDown when mb.Pressed: _wheelY -= mb.Factor; break;
                    case MouseButton.WheelLeft when mb.Pressed: _wheelX += mb.Factor; break;
                    case MouseButton.WheelRight when mb.Pressed: _wheelX -= mb.Factor; break;
                }
            }
            else if (e is InputEventMouseMotion mm)
            {
                _mousePos = ScreenToDesign(mm.Position);
            }
            else if (e is InputEventKey k)
            {
                var code = MapKey(k.Keycode);
                if (code != YioKeyCode.None)
                {
                    _keys.Add(new KeyEvent
                    {
                        key_code = (uint)code,
                        modifiers = (byte)((k.ShiftPressed ? 1 : 0) | (k.CtrlPressed ? 2 : 0) | (k.AltPressed ? 4 : 0)),
                        is_down = k.Pressed,
                        pad0 = 0, pad1 = 0,
                    });
                }
                // 系统重复会产生按键事件，文本通道只提交首次按下的字符。
                bool printable = k.Unicode is >= 0x20 and < 0x7f or >= 0xa0;
                // Android's multiline keyboard sends a text newline with no physical Enter key.
                printable |= k.Unicode == '\n' && code == YioKeyCode.None;
                if (k.Pressed && printable && !k.Echo && !k.CtrlPressed && !k.MetaPressed)
                    _text.Add((uint)k.Unicode);
            }
        }

        void Touch(int index, Vector2 position, byte kind)
        {
            var point = ScreenToDesign(position);
            touches[index] = point;
            _pointerEdge.Add(new PointerEvent {kind=kind, touch_id=index, x=point.X, y=point.Y});
        }

        internal bool Active = true;
        internal void Deactivate()
        {
            _pointerEdge.Clear();
            _keys.Clear();
            _text.Clear();
            _wheelX = _wheelY = 0;
            CancelTouches();
            _pointerEdge.Add(new PointerEvent {kind=3, touch_id=-1, x=_mousePos.X, y=_mousePos.Y});
        }
        public void CancelTouches()
        {
            foreach (var pair in touches)
                _pointerEdge.Add(new PointerEvent {kind=3, touch_id=pair.Key, x=pair.Value.X, y=pair.Value.Y});
            touches.Clear();
        }

        public void Collect(System.IntPtr stage)
        {
            if (stage == System.IntPtr.Zero) return;
            StageHandle* h = (StageHandle*)stage.ToPointer();

            // 鼠标静止时，控件仍可能移入指针下方，需要逐帧刷新悬停状态。
            if (_pointerEdge.Count > 0)
            {
                var arr = _pointerEdge.ToArray();
                fixed (PointerEvent* p = arr)
                    Native.yio_stage_set_input(h, p, (nuint)arr.Length);
                _pointerEdge.Clear();
            }
            else if (Active && touches.Count == 0)
            {
                var ev = new PointerEvent
                {
                    kind = 2, button = 0, pad0 = 0, pad1 = 0, touch_id = -1,
                    x = _mousePos.X, y = _mousePos.Y,
                };
                Native.yio_stage_set_input(h, &ev, 1);
            }

            if (_keys.Count > 0)
            {
                var arr = _keys.ToArray();
                fixed (KeyEvent* p = arr)
                    Native.yio_stage_set_key_input(h, p, (nuint)arr.Length);
                _keys.Clear();
            }
            else
            {
                Native.yio_stage_set_key_input(h, null, 0);
            }

            if (_text.Count > 0)
            {
                var arr = _text.ToArray();
                fixed (uint* p = arr)
                    Native.yio_stage_set_text_input(h, p, (nuint)arr.Length);
                _text.Clear();
            }

            // 滚轮增量以格为单位，由核心换算为滚动距离。
            if (_wheelX != 0f || _wheelY != 0f)
            {
                var ev = new WheelEvent { x = _mousePos.X, y = _mousePos.Y, delta_x = _wheelX, delta_y = _wheelY };
                Native.yio_stage_set_wheel_input(h, &ev, 1);
                _wheelX = _wheelY = 0f;
            }
        }

        static byte CurrentModifiers()
        {
            byte m = 0;
            if (Input.IsKeyPressed(Godot.Key.Shift)) m |= 0x01;
            if (Input.IsKeyPressed(Godot.Key.Ctrl)) m |= 0x02;
            if (Input.IsKeyPressed(Godot.Key.Alt)) m |= 0x04;
            return m;
        }

        static YioKeyCode MapKey(Godot.Key key)
        {
            long value = (long)key;
            if (value is >= (long)Godot.Key.A and <= (long)Godot.Key.Z)
                return YioKeyCode.A + (int)(value - (long)Godot.Key.A);
            if (value is >= (long)Godot.Key.Key0 and <= (long)Godot.Key.Key9)
                return YioKeyCode.D0 + (int)(value - (long)Godot.Key.Key0);
            if (value is >= (long)Godot.Key.F1 and <= (long)Godot.Key.F12)
                return YioKeyCode.F1 + (int)(value - (long)Godot.Key.F1);

            return key switch
            {
                Godot.Key.Enter or Godot.Key.KpEnter => YioKeyCode.Enter,
                Godot.Key.Escape => YioKeyCode.Escape,
                Godot.Key.Tab => YioKeyCode.Tab,
                Godot.Key.Space => YioKeyCode.Space,
                Godot.Key.Backspace => YioKeyCode.Backspace,
                Godot.Key.Delete => YioKeyCode.Delete,
                Godot.Key.Left => YioKeyCode.Left,
                Godot.Key.Right => YioKeyCode.Right,
                Godot.Key.Up => YioKeyCode.Up,
                Godot.Key.Down => YioKeyCode.Down,
                Godot.Key.Home => YioKeyCode.Home,
                Godot.Key.End => YioKeyCode.End,
                _ => YioKeyCode.None,
            };
        }
    }
}
