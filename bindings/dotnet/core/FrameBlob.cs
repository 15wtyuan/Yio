using System;
using System.Text;
using System.Collections.Generic;
using System.IO;

namespace Yio
{
    public readonly struct FrameBlob
    {
        public const uint Magic = 0x314F4959;
        public const uint ExpectedVersion = 16;

        const int ColCount = 21;
        const int SkipEntrySize = 16;

        readonly byte[] _buf;

        const int HeaderLength = 16 + ColCount * 4 + 32;
        static readonly int[] ColumnWidths = {8,8,1,4,4,4,4,4,4,4,4,4,1,4,4,4,1,1,4,8,4};
        readonly string[] paths;
        const int GroupStride = 52;
        readonly int groupTable, groupCount, matrixTable;
        readonly Dictionary<ulong,ulong> groupOwners;
        public bool IsValid { get; }

        public FrameBlob(byte[] buf) : this(buf, buf?.Length ?? 0) { }

        // Godot rents its byte array. Only the prefix copied for this frame belongs to the packet.
        public FrameBlob(byte[] buf, int length)
        {
            _buf = buf;
            paths = Array.Empty<string>();
            groupTable = groupCount = matrixTable = 0;
            groupOwners = null;
            IsValid = false;
            if (buf == null || length < HeaderLength || length > buf.Length ||
                ReadU32(0) != Magic || Version != ExpectedVersion ||
                NodeCount < 0 || SkipCount < 0 || SkipCount > NodeCount) return;
            for (int i = 0; i < ColCount; i++)
                if (!Fits(ColOff(i), (long)LeanCount * ColumnWidths[i], length)) return;
            if (!Fits(MeshArenaOff, MeshArenaLen, length) || !Fits(FatArenaOff, FatArenaLen, length) ||
                !Fits(FatArenaOff + (long)FatArenaLen, (long)SkipCount * SkipEntrySize, length) ||
                !Fits(ClipTableOff, ClipTableLen, length) || ClipTableLen < 4 ||
                !Fits(PathTableOff, PathTableLen, length) || PathTableLen < 4) return;
            if (ClipCount < 0 || 4 + (long)ClipCount * ClipStride > ClipTableLen ||
                PathCount < 0 || 4 + (long)PathCount * 4 > PathTableLen) return;
            if (PathCount != 0)
            {
                paths = new string[PathCount];
                int offset = PathTableOff + 4;
                int end = PathTableOff + PathTableLen;
                for (int i = 0; i < paths.Length; i++)
                {
                    if (end - offset < 4) return;
                    int size = (int)ReadU32(offset);
                    offset += 4;
                    if (size < 0 || size > end - offset) return;
                    paths[i] = Encoding.UTF8.GetString(buf, offset, size);
                    offset += size;
                }
            }
            long trailer = (long)FatArenaOff + FatArenaLen + (long)SkipCount * SkipEntrySize;
            if (trailer < length)
            {
                if (!Fits(trailer, 8, length)) return;
                groupCount = (int)ReadU32((int)trailer);
                int owners = (int)ReadU32((int)trailer + 4);
                groupTable = (int)trailer + 8;
                if (groupCount <= 0 || owners < 0 || owners > LeanCount ||
                    groupTable + (long)GroupStride * groupCount + 16L * owners > length) return;
                matrixTable = groupTable + GroupStride * groupCount + 16 * owners;
                var groups = new HashSet<ulong>();
                for (int i = 0; i < groupCount; i++)
                {
                    ulong parent = GroupParent(i);
                    if ((parent != ulong.MaxValue && !groups.Contains(parent)) || !groups.Add(GroupId(i))) return;
                    if (GroupMatrixCount(i)<0 || (ReadU32(groupTable+i*GroupStride+48)+(long)GroupMatrixCount(i))*80 > length-matrixTable) return;
                }
                groupOwners = new Dictionary<ulong,ulong>(owners);
                int offset = groupTable + GroupStride * groupCount;
                for (int i = 0; i < owners; i++, offset += 16)
                {
                    ulong owner = ReadU64(offset + 8);
                    if (!groups.Contains(owner) || !groupOwners.TryAdd(ReadU64(offset), owner)) return;
                }
            }
            IsValid = true;
        }

        static bool Fits(long start, long size, int length) =>
            start >= HeaderLength && size >= 0 && start + size <= length;

        public uint Version => ReadU32(4);
        public int NodeCount => (int)ReadU32(8);
        public int SkipCount => (int)ReadU32(12);
        public int LeanCount => NodeCount - SkipCount;
        public int GroupCount => groupCount;
        public ulong GroupId(int i) => ReadU64(groupTable + i * GroupStride);
        public ulong GroupParent(int i) => ReadU64(groupTable + i * GroupStride + 8);
        public uint GroupMount(int i) => ReadU32(groupTable + i * GroupStride + 16);
        public uint GroupSort(int i) => ReadU32(groupTable + i * GroupStride + 20);
        public float GroupOpacity(int i) => ReadF32(groupTable + i * GroupStride + 24);
        public float GroupBound(int i,int index) => ReadF32(groupTable + i * GroupStride + 28 + 4 * index);
        public int GroupMatrixCount(int i) => (int)ReadU32(groupTable+i*GroupStride+44);
        public float GroupMatrix(int i,int operation,int index) => ReadF32(matrixTable +
            80*((int)ReadU32(groupTable+i*GroupStride+48)+operation)+4*index);
        public ulong GroupFor(ulong node) => groupOwners != null && groupOwners.TryGetValue(node, out ulong group) ? group : ulong.MaxValue;

        int ColOff(int idx) => (int)ReadU32(16 + idx * 4);

        int MeshArenaOff => (int)ReadU32(16 + ColCount * 4);
        int MeshArenaLen => (int)ReadU32(16 + ColCount * 4 + 4);
        int ClipTableOff => (int)ReadU32(16 + ColCount * 4 + 2 * 4);
        int ClipTableLen => (int)ReadU32(16 + ColCount * 4 + 2 * 4 + 4);
        int PathTableOff => (int)ReadU32(16 + ColCount * 4 + 4 * 4);
        int PathTableLen => (int)ReadU32(16 + ColCount * 4 + 4 * 4 + 4);
        int FatArenaOff => (int)ReadU32(16 + ColCount * 4 + 6 * 4);
        int FatArenaLen => (int)ReadU32(16 + ColCount * 4 + 6 * 4 + 4);

        public ulong SkipNodeId(int s) => ReadU64(SkipOff(s));
        public uint SkipReuseKey(int s) => ReadU32(SkipOff(s) + 8);
        public bool SkipParked(int s) => (_buf[SkipOff(s) + 12] & 0x02) != 0;
        int SkipOff(int s) => FatArenaOff + FatArenaLen + s * SkipEntrySize;

        public ulong NodeId(int i) => ReadU64(ColOff(0) + i * 8);
        public long ParentId(int i) => (long)ReadU64(ColOff(1) + i * 8);
        public bool Visible(int i) => (_buf[ColOff(2) + i] & 0x01) != 0;
        public bool Parked(int i) => false;
        public float Alpha(int i) => ReadF32(ColOff(3) + i * 4);
        public uint SortKey(int i) => ReadU32(ColOff(4) + i * 4);
        public uint MaskContext(int i) => ReadU32(ColOff(5) + i * 4);
        public float Ma(int i) => ReadF32(ColOff(6) + i * 4);
        public float Mb(int i) => ReadF32(ColOff(7) + i * 4);
        public float Mc(int i) => ReadF32(ColOff(8) + i * 4);
        public float Md(int i) => ReadF32(ColOff(9) + i * 4);
        public float Mtx(int i) => ReadF32(ColOff(10) + i * 4);
        public float Mty(int i) => ReadF32(ColOff(11) + i * 4);
        public byte PayloadKind(int i) => _buf[ColOff(12) + i];
        uint MeshOff(int i) => ReadU32(ColOff(13) + i * 4);
        uint MeshLen(int i) => ReadU32(ColOff(14) + i * 4);
        public uint ReadMeshLenRaw(int i) => MeshLen(i);
        public uint PathIdx(int i) => ReadU32(ColOff(15) + i * 4);
        public byte Program(int i) => _buf[ColOff(16) + i];
        public byte ChangeLevel(int i) => _buf[ColOff(17) + i];
        public uint ReuseKey(int i) => ReadU32(ColOff(18) + i * 4);
        public ulong MountId(int i) => ReadU64(ColOff(19) + i * 8);

        public bool IsPureTranslation(int i) =>
            Math.Abs(Ma(i) - 1f) < 1e-6f && Math.Abs(Mb(i)) < 1e-6f
            && Math.Abs(Mc(i)) < 1e-6f && Math.Abs(Md(i) - 1f) < 1e-6f;

        const byte FatCm = 0b0001, FatEffect = 0b0010, FatShadow = 0b0100, FatGrad = 0b1000;

        uint FatOff(int i) => ReadU32(ColOff(20) + i * 4);
        int FatBlockOff(int row, byte bit)
        {
            uint offset = FatOff(row);
            if (offset == 0 || offset > FatArenaLen) return -1;
            int pos = FatArenaOff + (int)offset;
            byte mask = _buf[pos - 1];
            if ((mask & bit) == 0) return -1;
            if (bit > FatCm && (mask & FatCm) != 0) pos += 80;
            if (bit > FatEffect && (mask & FatEffect) != 0) pos += 128;
            if (bit > FatShadow && (mask & FatShadow) != 0) pos += 24;
            return pos;
        }

        float[] ReadParameters(int row, byte bit, int count)
        {
            var result = new float[count];
            int pos = FatBlockOff(row, bit);
            if (pos >= 0 && (long)pos + count * 4 <= FatArenaOff + FatArenaLen)
                for (int i = 0; i < count; i++) result[i] = ReadF32(pos + i * 4);
            return result;
        }
        public float[] ColorMatrix(int row) => ReadParameters(row, FatCm, 20);
        public float[] EffectBlock(int row) => ReadParameters(row, FatEffect, 32);
        public float[] ShadowParams(int row) => ReadParameters(row, FatShadow, 6);
        public bool HasGlyphPaintParameters(int row) => FatBlockOff(row, FatEffect) >= 0 || FatBlockOff(row, FatGrad) >= 0;
        public float[] GradParams(int row) => ReadParameters(row, FatGrad, 52);

        public int PathCount => PathTableLen >= 4 ? (int)ReadU32(PathTableOff) : 0;

        public string ReadPath(uint index) =>
            paths != null && index > 0 && index <= paths.Length ? paths[index - 1] : null;

        const int ClipStride = 92;
        public int ClipCount => ClipTableLen >= 4 ? (int)ReadU32(ClipTableOff) : 0;
        int ClipRecord(int i) => ClipTableOff + 4 + i * ClipStride;

        ClipEntryView ReadClip(int offset)
        {
            uint flags = ReadU32(offset + 4);
            var clip = new ClipEntryView
            {
                HasRect = (flags & 1) != 0, HasRadii = (flags & 2) != 0, HasShape = (flags & 4) != 0,
                ShapeKind = (int)((flags >> 8) & 255),
                A = ReadF32(offset + 8), B = ReadF32(offset + 12), C = ReadF32(offset + 16), D = ReadF32(offset + 20),
                Tx = ReadF32(offset + 24), Ty = ReadF32(offset + 28),
                W = ReadF32(offset + 32), H = ReadF32(offset + 36),
                Radii = new YioVector2[4],
                CircleCx = ReadF32(offset + 72), CircleCy = ReadF32(offset + 76), CircleR = ReadF32(offset + 80)
            };
            for (int corner = 0; corner < 4; corner++)
                clip.Radii[corner] = ReadPoint(offset + 40 + corner * 8);
            uint count = ReadU32(offset + 84);
            if (count == 0) return clip;
            long points = (long)ClipRecord(ClipCount) + ReadU32(offset + 88);
            if (points + (long)count * 8 > ClipTableOff + ClipTableLen)
                throw new InvalidDataException("Polygon exceeds the frame clip table.");
            clip.Poly = new YioVector2[count];
            for (int i = 0; i < count; i++) clip.Poly[i] = ReadPoint((int)points + i * 8);
            return clip;
        }

        YioVector2 ReadPoint(int off) => new YioVector2(ReadF32(off), ReadF32(off + 4));

        internal void PushClipEntries(IMirrorHost host)
        {
            if (ClipCount == 0) return;
            var groups = new Dictionary<uint, List<ClipEntryView>>();
            for (int i = 0; i < ClipCount; i++)
            {
                int offset = ClipRecord(i);
                uint id = ReadU32(offset);
                if (!groups.TryGetValue(id, out var entries)) groups.Add(id, entries = new());
                entries.Add(ReadClip(offset));
            }
            foreach (var group in groups) host.PushClipEntries(group.Key, group.Value);
        }

        public List<ClipEntryView> ReadClipEntries(uint ctx)
        {
            var entries = new List<ClipEntryView>();
            for (int i = 0; i < ClipCount; i++)
            {
                int offset = ClipRecord(i);
                if (ReadU32(offset) == ctx) entries.Add(ReadClip(offset));
            }
            return entries;
        }

        public MeshSegment ReadMesh(int i)
        {
            uint length = MeshLen(i);
            if (length == 0) return new MeshSegment(0, 0);
            if (length < 8 || (long)MeshOff(i) + length > MeshArenaLen)
                throw new InvalidDataException("Mesh exceeds the frame geometry arena.");
            int p = MeshArenaOff + (int)MeshOff(i);
            int vertCount = (int)ReadU32(p); p += 4;
            int idxCount = (int)ReadU32(p); p += 4;
            if (vertCount < 0 || idxCount < 0 || 8L + 32L * vertCount + 4L * idxCount > length)
                throw new InvalidDataException("Mesh counts exceed the row geometry.");
            var seg = new MeshSegment(vertCount, idxCount);
            for (int v = 0; v < vertCount; v++)
            {
                seg.Verts[v] = new YioVector2(ReadF32(p), ReadF32(p + 4)); p += 8;
            }
            for (int v = 0; v < vertCount; v++)
            {
                seg.Uvs[v] = new YioVector2(ReadF32(p), ReadF32(p + 4)); p += 8;
            }
            for (int v = 0; v < vertCount; v++)
            {
                seg.Colors[v] = new YioColor(ReadF32(p), ReadF32(p + 4), ReadF32(p + 8), ReadF32(p + 12)); p += 16;
            }
            for (int k = 0; k < idxCount; k++) { seg.Idx[k] = ReadU32(p); p += 4; }
            return seg;
        }

        uint ReadU32(int o) => BitConverter.ToUInt32(_buf, o);
        ulong ReadU64(int o) => BitConverter.ToUInt64(_buf, o);
        float ReadF32(int o) => BitConverter.ToSingle(_buf, o);

        public System.Collections.Generic.HashSet<uint> ClipContextIds()
        {
            var set = new System.Collections.Generic.HashSet<uint>();
            int count = ClipCount;
            int p = ClipTableOff + 4;
            for (int i = 0; i < count; i++)
            {
                set.Add(ReadU32(p));
                p += 92;
            }
            return set;
        }

        public uint ReadU32Public(int o) => ReadU32(o);
        public float ReadF32Public(int o) => ReadF32(o);
        public int ClipTableOffPub => ClipTableOff;
    }

    public sealed class ClipEntryView
    {
        public bool HasRect;
        public bool HasRadii;
        public bool HasShape;
        public int ShapeKind;
        public float A, B, C, D, Tx, Ty;
        public float W, H;
        public YioVector2[] Radii = System.Array.Empty<YioVector2>();
        public float CircleCx, CircleCy, CircleR;
        public YioVector2[] Poly = System.Array.Empty<YioVector2>();
    }

    public sealed class MeshSegment
    {
        public readonly YioVector2[] Verts;
        public readonly YioVector2[] Uvs;
        public readonly YioColor[] Colors;
        public readonly uint[] Idx;

        public MeshSegment(int vertCount, int idxCount)
        {
            Verts = new YioVector2[vertCount];
            Uvs = new YioVector2[vertCount];
            Colors = new YioColor[vertCount];
            Idx = new uint[idxCount];
        }
    }
}
