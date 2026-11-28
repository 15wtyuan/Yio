using System.Collections.Generic;

namespace Yio
{
    public sealed class MirrorPool
    {
        readonly Dictionary<(bool Reused, ulong Id), Mirror> objects = new();
        readonly Dictionary<ulong, object> mounts = new();
        readonly Dictionary<ulong, object> groups = new();
        readonly List<(bool Reused, ulong Id)> expired = new();
        ulong frame;

        sealed class Mirror
        {
            internal IMirrorObject Object;
            internal ulong Seen;
        }

        public int Count => objects.Count;

        internal IEnumerable<object> Objs
        {
            get { foreach (var mirror in objects.Values) yield return mirror.Object; }
        }

        public void SetMountContainer(ulong slot, object container) => mounts[slot] = container;

        public void ClearMountContainer(ulong slot, object root, IMirrorHost host)
        {
            if (!mounts.Remove(slot, out var old) || !host.IsContainerAlive(old)) return;
            foreach (var mirror in objects.Values) mirror.Object.ReparentIfUnder(old, root);
        }

        static (bool, ulong) Key(ulong node, uint reuse) =>
            reuse == 0 ? (false, node) : (true, reuse);

        public void Sync(FrameBlob blob, object root, IMirrorHost host)
        {
            if (!blob.IsValid) return;
            frame++;
            foreach (var mirror in objects.Values)
                if (mirror.Object.VisuallyActive) mirror.Object.StampPage();
            host.SweepPages();
            blob.PushClipEntries(host);
            groups.Clear();
            for (int i = 0; i < blob.GroupCount; i++)
            {
                var parent = groups.TryGetValue(blob.GroupParent(i), out var containing) ? containing :
                    mounts.TryGetValue(blob.GroupMount(i), out var mounted) && host.IsContainerAlive(mounted) ? mounted : root;
                groups.Add(blob.GroupId(i), host.UpdateCompositeGroup(blob, i, parent, frame));
            }

            for (int i = 0; i < blob.SkipCount; i++)
            {
                if (!objects.TryGetValue(Key(blob.SkipNodeId(i), blob.SkipReuseKey(i)), out var mirror)) continue;
                mirror.Seen = frame;
                if (blob.SkipParked(i)) mirror.Object.SetActive(false);
            }

            for (int i = 0; i < blob.LeanCount; i++)
            {
                var key = Key(blob.NodeId(i), blob.ReuseKey(i));
                objects.TryGetValue(key, out var mirror);
                if (!blob.Visible(i))
                {
                    if (mirror != null) { mirror.Seen = frame; mirror.Object.SetActive(false); }
                    continue;
                }
                if (blob.PayloadKind(i) != 1) continue;
                var slot = blob.MountId(i);
                var parent = slot != 0 && mounts.TryGetValue(slot, out var mount) && host.IsContainerAlive(mount)
                    ? mount : root;
                if (groups.TryGetValue(blob.GroupFor(blob.NodeId(i)),out var group)) parent = group;
                if (mirror == null)
                {
                    mirror = new Mirror { Object = host.CreateObject(parent) };
                    objects.Add(key, mirror);
                }
                mirror.Seen = frame;
                mirror.Object.SetActive(true);
                mirror.Object.UpdateHeader(blob, i, parent);
                if (blob.ChangeLevel(i) == 2) mirror.Object.UploadMesh(blob, i);
                if (!blob.IsPureTranslation(i)) mirror.Object.CompensateBounds(blob, i);
            }

            foreach (var item in objects)
                if (item.Value.Seen != frame) expired.Add(item.Key);
            foreach (var key in expired)
            {
                objects.Remove(key, out var mirror);
                mirror.Object.Destroy();
            }
            expired.Clear();
            host.SweepCompositeGroups(frame);
        }

        public void Clear()
        {
            foreach (var mirror in objects.Values) mirror.Object.Destroy();
            objects.Clear();
            expired.Clear();
        }
    }
}
