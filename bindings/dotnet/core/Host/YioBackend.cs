using System;

namespace Yio
{
    public abstract class YioBackend
    {
        /// <summary>将本帧输入写入指定舞台。</summary>
        public abstract void CollectInput(IntPtr stage);

        /// <summary>同步消费借出的帧。数据指针仅在下一次 tick 前有效。</summary>
        public abstract void SyncFrame(IntPtr stage, IntPtr framePtr, int frameLen);
    }
}
