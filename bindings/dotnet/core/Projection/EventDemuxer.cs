using System;
using System.Buffers;
using System.Text;
using Yio.Bindings;

namespace Yio
{
    internal sealed unsafe class EventDemuxer
    {
        readonly UIContext _ctx;

        internal EventDemuxer(UIContext ctx) => _ctx = ctx;

        internal void Pump(EventPacket* events, int count)
        {
            if (events == null || count == 0) return;
            // A game callback can advance or close its stage, invalidating the borrowed native buffer.
            var batch = ArrayPool<EventPacket>.Shared.Rent(count);
            try
            {
                new ReadOnlySpan<EventPacket>(events, count).CopyTo(batch);
                for (int i = 0; i < count; i++) Dispatch(batch[i]);
            }
            finally
            {
                ArrayPool<EventPacket>.Shared.Return(batch);
            }
        }

        void Dispatch(EventPacket evt)
        {
            ulong nodeId = evt.target;
            switch (evt.kind)
            {
                case (byte)EventType.Down:
                    DispatchTyped(nodeId,
                        new PointerDownEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y), _touchId = evt.payload.pointer.contact,
                            _button = ButtonOf(evt.payload.pointer.button) });
                    break;
                case (byte)EventType.Up:
                    DispatchTyped(nodeId,
                        new PointerUpEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y), _touchId = evt.payload.pointer.contact,
                            _button = ButtonOf(evt.payload.pointer.button) });
                    break;
                case (byte)EventType.Move:
                    DispatchTyped(nodeId,
                        new PointerMoveEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y), _touchId = evt.payload.pointer.contact });
                    break;
                // The core emits enter and leave for every boundary crossed. Bubbling would deliver them twice.
                case (byte)EventType.RollOver:
                    DispatchTyped(nodeId,
                        new PointerEnterEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y) },
                        routeChain: false);
                    break;
                case (byte)EventType.RollOut:
                    DispatchTyped(nodeId,
                        new PointerLeaveEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y) },
                        routeChain: false);
                    break;
                case (byte)EventType.Click:
                    DispatchTyped(nodeId,
                        new ClickEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y), _clickCount = evt.payload.pointer.clicks });
                    break;

                case (byte)EventType.DragStart:
                    DispatchTyped(nodeId,
                        new DragStartEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y),
                            _startPosition = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y) });
                    break;
                case (byte)EventType.DragMove:
                    DispatchTyped(nodeId,
                        new DragMoveEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y),
                            _deltaX = evt.payload.pointer.dx, _deltaY = evt.payload.pointer.dy });
                    break;
                case (byte)EventType.DragEnd:
                    DispatchTyped(nodeId,
                        new DragEndEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y) });
                    break;

                case (byte)EventType.KeyDown:
                    DispatchTyped(nodeId,
                        new KeyDownEvent { _core = NewCore(nodeId),
                            _key = (YioKeyCode)evt.payload.key.code, _modifiers = (KeyModifiers)evt.payload.key.modifiers });
                    break;
                case (byte)EventType.KeyUp:
                    DispatchTyped(nodeId,
                        new KeyUpEvent { _core = NewCore(nodeId),
                            _key = (YioKeyCode)evt.payload.key.code, _modifiers = (KeyModifiers)evt.payload.key.modifiers });
                    break;

                case (byte)EventType.FocusIn:
                    DispatchTyped(nodeId,
                        new FocusEvent { _core = NewCore(nodeId) });
                    break;
                case (byte)EventType.FocusOut:
                    DispatchTyped(nodeId,
                        new BlurEvent { _core = NewCore(nodeId) });
                    break;

                case (byte)EventType.TweenComplete:
                    {
                        _ctx.FireTweenComplete(nodeId, evt.payload.tween.property, evt.payload.tween.tag);
                        DispatchTyped(nodeId,
                            new AnimationEndEvent { _core = NewCore(nodeId) });
                        DispatchTyped(nodeId,
                            new TransitionEndEvent { _core = NewCore(nodeId) });
                    }
                    break;

                case (byte)EventType.TransitionSnap:
                    System.Diagnostics.Debug.WriteLine(
                        $"[Yio] layout transition snapped (no tween): node {nodeId} prop {evt.payload.tween.property} — endpoints are cross-domain or auto; use one domain (px↔px / %↔% / vw↔vw) with explicit values");
                    break;

                case (byte)EventType.AnimationStart:
                    {
                        string name = ReadEventString(evt.payload.animation.name);
                        DispatchTyped(nodeId,
                            new AnimationStartEvent { _core = NewCore(nodeId), _animationName = name });
                        _ctx.ResolveAnimation(evt.payload.animation.player)?.FireStart();
                    }
                    break;
                case (byte)EventType.AnimationIteration:
                    {
                        string name = ReadEventString(evt.payload.animation.name);
                        DispatchTyped(nodeId,
                            new AnimationIterationEvent
                            {
                                _core = NewCore(nodeId),
                                _animationName = name,
                                _iterationCount = unchecked((int)evt.payload.animation.iteration),
                            });
                    }
                    break;
                case (byte)EventType.AnimationEnd:
                    {
                        string name = ReadEventString(evt.payload.animation.name);
                        DispatchTyped(nodeId,
                            new AnimationEndEvent { _core = NewCore(nodeId), _animationName = name });
                        _ctx.ResolveAnimation(evt.payload.animation.player)?.FireEnd();
                    }
                    break;
                case (byte)EventType.AnimationKey:
                    _ctx.ResolveAnimation(evt.payload.animation.player)?.FireKey(evt.payload.animation.percent);
                    break;
                case (byte)EventType.AnimationHook:
                    _ctx.ResolveAnimation(evt.payload.animation.player)?.FireHook(ReadEventString(evt.payload.animation.hook));
                    break;

                case (byte)EventType.ValueChanged:
                    DispatchTyped(nodeId,
                        new ControlValueChangedEvent { _core = NewCore(nodeId), _value = evt.payload.value });
                    break;
                case (byte)EventType.CheckedChanged:
                    DispatchTyped(nodeId,
                        new ControlCheckedChangedEvent { _core = NewCore(nodeId), _checked = evt.payload.flag != 0 });
                    break;
                case (byte)EventType.ChangeCommitted:
                    DispatchTyped(nodeId,
                        new ControlChangeCommittedEvent { _core = NewCore(nodeId), _value = evt.payload.value });
                    break;
                case (byte)EventType.Submitted:
                    DispatchTyped(nodeId,
                        new ControlSubmittedEvent { _core = NewCore(nodeId) });
                    break;
                case (byte)EventType.SelectionChanged:
                    DispatchTyped(nodeId,
                        new ControlSelectionChangedEvent { _core = NewCore(nodeId), _newIndex = evt.payload.index });
                    break;
                case (byte)EventType.ExpandChanged:
                    DispatchTyped(nodeId,
                        new ControlExpandChangedEvent { _core = NewCore(nodeId), _expanded = evt.payload.flag != 0 });
                    break;

                case (byte)EventType.PageChanged:
                    DispatchTyped(nodeId,
                        new ControlPageChangedEvent { _core = NewCore(nodeId), _pageIndex = evt.payload.index });
                    break;

                case (byte)EventType.LongPress:
                    DispatchTyped(nodeId,
                        new LongPressEvent { _core = NewCore(nodeId),
                            _position = new YioVector2(evt.payload.pointer.x, evt.payload.pointer.y), _touchId = evt.payload.pointer.contact });
                    break;

                case (byte)EventType.ScrollChanged:
                    DispatchTyped(nodeId, new ScrollChangedEvent { _core=NewCore(nodeId),
                        _scrollX = evt.payload.scroll.x, _scrollY = evt.payload.scroll.y, _deltaScrollX = evt.payload.scroll.dx, _deltaScrollY = evt.payload.scroll.dy });
                    break;

            }
        }

        void DispatchTyped<T>(ulong targetNodeId, T evt, bool routeChain = true) where T : IRouteEvent, IRouteEventCore
        {
            if (evt.Target == null) return;
            if (routeChain) _ctx._eventBus.Dispatch(targetNodeId, evt);
            else _ctx._eventBus.DispatchTargetOnly(targetNodeId, evt);
        }

        RouteEventCore NewCore(ulong nodeId)
        {
            Node target = null;
            try
            {
                target = _ctx._registry.GetOrCreate(nodeId);
            }
            catch (InvalidOperationException)
            {
            }
            return new RouteEventCore { Target = target };
        }

        static PointerButton ButtonOf(byte button) =>
            button <= 2 ? (PointerButton)button : PointerButton.Left;

        string ReadEventString(uint idx)
        {
            if (_ctx._stage == IntPtr.Zero) return "";
            StageHandle* h = (StageHandle*)_ctx._stage.ToPointer();
            nuint len = 0;
            int rc = Native.yio_stage_get_event_string(h, idx, null, 0, &len);
            if (rc == -1 || len == 0) return "";
            byte[] buf = new byte[(int)len];
            fixed (byte* bp = buf)
            {
                nuint written = 0;
                rc = Native.yio_stage_get_event_string(h, idx, bp, len, &written);
                if (rc != 0) return "";
                return Encoding.UTF8.GetString(buf, 0, (int)written);
            }
        }
    }
}
