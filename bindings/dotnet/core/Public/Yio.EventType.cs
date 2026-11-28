namespace Yio
{
    /// <summary>Stable event identifiers shared by native input and managed subscriptions.</summary>
    public enum EventType : byte
    {
        Down = 0,
        Up = 1,
        Move = 2,
        Click = 3,
        RollOver = 4,
        RollOut = 5,
        DragStart = 6,
        DragMove = 7,
        DragEnd = 8,
        LongPress = 9,
        KeyDown = 12,
        KeyUp = 13,
        FocusIn = 14,
        FocusOut = 15,
        TweenComplete = 16,
        ScrollChanged = 17,
        AnimationStart = 18,
        AnimationIteration = 19,
        AnimationEnd = 20,
        /// <summary>Raised on the managed side when a transition finishes.</summary>
        TransitionEnd = 21,
        ValueChanged = 22,
        CheckedChanged = 23,
        ChangeCommitted = 24,
        Submitted = 25,
        SelectionChanged = 26,
        AnimationKey = 27,
        AnimationHook = 28,
        /// <summary>The layout transition jumped between incompatible endpoints.</summary>
        TransitionSnap = 29,
        ExpandChanged = 30,
        /// <summary>The scroll container settled on a page.</summary>
        PageChanged = 31,
    }
}
