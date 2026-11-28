using System.Collections.Generic;

namespace Yio
{
    public interface IMirrorHost
    {
        /// <summary>在指定的屏幕根或挂载容器下创建绘制对象。</summary>
        IMirrorObject CreateObject(object parent);

        bool IsContainerAlive(object container);

        /// <summary>每帧替换该上下文的完整裁剪链，即使本帧沿用所有绘制行。</summary>
        void PushClipEntries(uint clipContext, List<ClipEntryView> entries);

        void SweepPages();
        object UpdateCompositeGroup(FrameBlob blob, int row, object parent, ulong frame);
        void SweepCompositeGroups(ulong frame);
    }

    public interface IMirrorObject
    {
        /// <summary>同时反映池中的启用状态和绘制行的可见性。</summary>
        bool VisuallyActive { get; }

        /// <summary>记录对象仍在使用当前的图集页，以便判断何时回收纹理。</summary>
        void StampPage();

        void SetActive(bool active);

        /// <summary>Header 和 Full 行都需更新变换、排序和材质。</summary>
        void UpdateHeader(FrameBlob blob, int i, object parent);

        /// <summary>仅 Full 行有新几何。保留原始包围盒供后续仅更新变换时使用。</summary>
        void UploadMesh(FrameBlob blob, int i);

        /// <summary>着色器应用的旋转或缩放可能对引擎的剔除器不可见，应从原始包围盒计算边界。</summary>
        void CompensateBounds(FrameBlob blob, int i);

        /// <summary>解除挂载时，将仍在指定容器内的绘制对象移回屏幕根。</summary>
        void ReparentIfUnder(object container, object root);

        void Destroy();
    }
}
