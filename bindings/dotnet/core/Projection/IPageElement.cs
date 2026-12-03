using System;
using System.Collections.Generic;

namespace Yio
{
    /// <summary>Engine-agnostic stage contract backing UIContext.</summary>
    internal interface IStageHost
    {
        bool IsDisposed { get; }
        Container Root { get; }
        Node FocusedNode { get; }
        bool IsPointerOnUI { get; }

        IDisposable AddStyleSheet(string css);
        void ClearStyleSheet();
        TextMetrics MeasureText(string text, string fontFamily, float sizePx, float maxWidth);
        void LoadPackage(string name, byte[] bytes);
        void UnloadPackage(string name);
        bool HasPackageTemplate(string package, string path);
        Container InstantiatePackage(string package, string path);
        Node CreateNode(string tag, bool absolutePanel);
        Node Pick(YioVector2 globalPoint);
        void CallLater(float seconds, Action cb);
        void CallNextFrame(Action cb);
        void CallAfterLayout(Action cb);
        void PumpRemovedNodes();
        void Dispose();
    }

    internal interface IAnimationHandle
    {
        string Name { get; }
        bool IsPlaying { get; }
        float Time { get; set; }
        void Pause();
        void Resume();
        void Stop();
        void OnStart(Action cb);
        void OnEnd(Action cb);
        void OnKey(float pct, Action cb);
        void OnHook(string name, Action cb);
    }

    internal interface ITemplateHandle
    {
        string Name { get; }
        bool IsSceneSubtree { get; }
        ulong SourceHandle { get; }
        Container Instantiate();
    }

    internal readonly struct RouteEventPayload
    {
        public readonly Node Target;
        public readonly Node CurrentTarget;
        public readonly YioVector2 Position;
        public readonly YioVector2 Delta;
        public readonly PointerButton Button;
        public readonly int TouchId;
        public readonly int ClickCount;
        public readonly YioKeyCode Key;
        public readonly KeyModifiers Modifiers;
        public readonly bool Repeat;
        public readonly float FloatValue;
        public readonly string TextValue;
        public readonly bool BoolValue;
        public readonly int IntValue;
        public readonly string StringValue;
        public readonly string HookName;
        public readonly Action StopPropagation;
        public readonly Action StopImmediatePropagation;

        public RouteEventPayload(
            Node target,
            Node currentTarget,
            YioVector2 position = default,
            YioVector2 delta = default,
            PointerButton button = PointerButton.Left,
            int touchId = -1,
            int clickCount = 1,
            YioKeyCode key = YioKeyCode.None,
            KeyModifiers modifiers = KeyModifiers.None,
            bool repeat = false,
            float floatValue = 0f,
            string textValue = null,
            bool boolValue = false,
            int intValue = 0,
            string stringValue = "",
            string hookName = "",
            Action stopPropagation = null,
            Action stopImmediatePropagation = null)
        {
            Target = target;
            CurrentTarget = currentTarget;
            Position = position;
            Delta = delta;
            Button = button;
            TouchId = touchId;
            ClickCount = clickCount;
            Key = key;
            Modifiers = modifiers;
            Repeat = repeat;
            FloatValue = floatValue;
            TextValue = textValue;
            BoolValue = boolValue;
            IntValue = intValue;
            StringValue = stringValue ?? "";
            HookName = hookName ?? "";
            StopPropagation = stopPropagation;
            StopImmediatePropagation = stopImmediatePropagation;
        }
    }

    internal readonly struct TweenRequest
    {
        public readonly TweenChannel Channel;
        public readonly float[] Start;
        public readonly float[] End;
        public readonly TweenShadow[] ShadowStart;
        public readonly TweenShadow[] ShadowEnd;
        public readonly EaseKind Ease;
        public readonly float BezierX1, BezierY1, BezierX2, BezierY2;
        public readonly float Duration;
        public readonly float Delay;
        public readonly uint Repeat;
        public readonly bool Yoyo;
        public readonly uint Tag;

        public TweenRequest(
            TweenChannel channel,
            float[] start,
            float[] end,
            TweenShadow[] shadowStart,
            TweenShadow[] shadowEnd,
            EaseKind ease,
            float bx1, float by1, float bx2, float by2,
            float duration,
            float delay,
            uint repeat,
            bool yoyo,
            uint tag)
        {
            Channel = channel;
            Start = start;
            End = end;
            ShadowStart = shadowStart;
            ShadowEnd = shadowEnd;
            Ease = ease;
            BezierX1 = bx1;
            BezierY1 = by1;
            BezierX2 = bx2;
            BezierY2 = by2;
            Duration = duration;
            Delay = delay;
            Repeat = repeat;
            Yoyo = yoyo;
            Tag = tag;
        }
    }

    // A page owner supplies live objects. No borrowed native addresses cross this boundary.
    internal interface IPageElement
    {
        string Id { get; }
        Container Parent { get; }
        Node Find(string id);
        IReadOnlyList<Node> Query(string selector);
        YioRect LayoutRect { get; }
        YioRect WorldRect { get; }
        void GetWorldMatrix(out float a, out float b, out float c, out float d, out float tx, out float ty);
        NodeComputedStyle Computed { get; }
        string Text { get; set; }
        bool HasClass(string name);
        void SetClass(string name, bool enabled);
        void ReplaceClass(string oldName, string newName);
        bool SetInlineProperty(string property, string cssValue);
        void SetVar(string name, string value);
        void RemoveVar(string name);

        YioVector2 TransformPosition { get; set; }
        YioVector2 TransformScale { get; set; }
        float TransformRotation { get; set; }
        YioVector2 TransformOrigin { get; set; }

        bool Touchable { get; set; }
        bool Focusable { get; set; }
        bool Draggable { get; set; }
        bool Disabled { get; set; }
        void Focus();
        void Blur();
        void SetPointerCapture(int touchId);
        void CancelClick(int touchId);

        IDisposable OnUpdate(Action<float> callback);
        EventRegistration SubscribeClick(Action callback);
        EventRegistration SubscribeRoute(string signalName, Action<RouteEventPayload> callback, bool useCapture, bool once);

        void RemoveFromParent();
        void Dispose();

        // Container operations
        int ChildCount { get; }
        IReadOnlyList<Node> Children { get; }
        Node GetChildAt(int index);
        int GetChildIndex(Node child);
        void AddChild(Node child);
        void InsertChild(Node child, int index);
        void RemoveChild(Node child);
        void SetChildIndex(Node child, int index);
        void SwapChildren(Node first, Node second);
        void RestartAnimations();
        YioVector2 ScrollPos { get; }
        void ScrollTo(YioVector2 pos, ScrollBehavior behavior);
        int PageIndex { get; }
        void ScrollToPage(int index, ScrollBehavior behavior);
        ITemplateHandle GetTemplate(string name);

        // Animations & tweens
        IAnimationHandle Play(string name, float durationSeconds);
        void StartTween(TweenRequest request, Action<Node> onComplete);

        // Image / Link / CustomElement
        string ImageSrc { get; set; }
        string LinkHref { get; }
        string CustomTag { get; }

        // Controls
        string ControlText { get; set; }
        string ControlPlaceholder { get; set; }
        TextSelection ControlSelection { get; set; }
        bool ControlReadOnly { get; set; }
        int ControlMaxLength { get; set; }
        float NumberValue { get; set; }
        float ControlValue { get; set; }
        float ControlMin { get; set; }
        float ControlMax { get; set; }
        float ControlStep { get; set; }
        bool ControlIndeterminate { get; set; }
        bool ControlChecked { get; set; }
        string RadioName { get; }
        bool DropdownOpen { get; }
        int DropdownSelectedIndex { get; set; }
        string DropdownSelectedValue { get; }
        string OptionValue { get; }
        bool OptionSelected { get; }
        int OptionIndex { get; }
        int TabListSelectedIndex { get; set; }
        bool TabListManualActivation { get; set; }
        bool TabSelected { get; }
        TreeItem TreeSelectedItem { get; set; }
        void TreeSetAllExpanded(bool expanded);
        bool TreeItemIsBranch { get; }
        bool TreeItemExpanded { get; set; }
        bool TreeItemSelected { get; }
        int TreeItemLevel { get; }
        void TreeItemSelect();

        // ListView & ListItem
        int ListRowIndex { get; }
        int ListChildCount { get; }
        bool ListNeedsTemplateChoice { get; }
        bool SetListItemCount(int count);
        bool SetListTemplate(ulong sourceHandle);
        bool SetListTemplates(int start, ulong[] sourceHandles);
        string ListExitClass { get; set; }
        bool ListScrollToItem(int index, ScrollBehavior behavior);
        bool ListRefreshItems(int start, int count);
        bool ListNotifyInserted(int index, int count);
        bool ListNotifyRemoved(int index, int count);
        bool ListNotifyMoved(int fromIndex, int toIndex);
        void ListDrainNow();
        void ListDrainPendingBinds();
        IDisposable SubscribeListBind(Action<ListItem, int> callback);
    }
}
