using System;
using System.Linq;
using System.Threading.Tasks;
using Godot;
using Yio;

public partial class Museum
{
    sealed class ProjectedMeters : IDisposable
    {
        readonly GodotStageDriver stage;
        readonly Node3D world = new();
        readonly Camera3D camera = new() { Projection = Camera3D.ProjectionType.Orthogonal, Size = 4, Position = new Vector3(0,0,5), Current = true };
        readonly Node3D[] anchors = new Node3D[500];
        readonly Yio.Container[] meters = new Yio.Container[500];
        readonly IDisposable[] follows = new IDisposable[500];
        public int FollowCount => follows.Count(follow => follow != null);
        public int VisibleCount => meters.Count(meter => meter.Style.Display != DisplayMode.None);

        public ProjectedMeters(Museum owner, Yio.Container bench)
        {
            stage = owner.stage;
            owner.AddChild(world);
            world.AddChild(camera);
            var box = bench.Geometry.WorldRect;
            var template = bench.GetTemplate("meter");
            for (int i=0; i<meters.Length; i++) {
                var anchor = new Node3D();
                world.AddChild(anchor);
                anchors[i] = anchor;
                var origin = new Vector2(box.X+8+(i%25)*(box.Width-40)/25,box.Y+4+(i/25)*(box.Height-8)/20);
                anchor.GlobalPosition = camera.ProjectPosition(stage.ToViewport(origin),5);
                var meter = bench.AddChild(template.Instantiate());
                meters[i] = meter;
                meter.Get<Yio.Container>("fill").Style.Width = Length.Px(4+(i*7)%21);
                follows[i] = stage.FollowWorld(meter,anchor,camera);
            }
        }

        public void Orbit(int n) => camera.Position = new Vector3(.05f*Mathf.Sin(n*Mathf.Tau/120),0,5);

        public void SetHalfHidden(bool hide)
        {
            for (int i=1; i<meters.Length; i+=2)
                meters[i].Style.Display = hide ? DisplayMode.None : DisplayMode.Flex;
        }

        public void SetFollowCount(int count)
        {
            for (int i=0; i<meters.Length; i++) {
                bool wanted = count==500 || (count==250 && i%2==0);
                if (wanted == (follows[i] != null)) continue;
                if (wanted) follows[i] = stage.FollowWorld(meters[i],anchors[i],camera);
                else {
                    var world = meters[i].Geometry.WorldRect;
                    var layout = meters[i].Geometry.LayoutRect;
                    var parentBox = meters[i].Parent.Geometry.WorldRect;
                    follows[i].Dispose();
                    follows[i] = null;
                    meters[i].Transform.Position = new YioVector2(
                        world.X - parentBox.X - layout.X,
                        world.Y - parentBox.Y - layout.Y);
                }
            }
        }

        public void Dispose()
        {
            foreach (var follow in follows) follow?.Dispose();
            if (GodotObject.IsInstanceValid(world)) world.QueueFree();
        }
    }

    void BindMeterComparison()
    {
        var root = page;
        var count = root.Get<TextElement>("meter-count");
        var timing = root.Get<TextElement>("meter-time");
        var previous = root.Get<TextElement>("meter-prev");
        ProjectedMeters meters = null;
        int revision = 0;
        string last = null;
        bool half = false;
        async Task Sample(int version, string label) {
            try {
                var row = await MeasureFrames(label,n => {
                    if (version != revision) throw new OperationCanceledException();
                    meters.Orbit(n);
                });
                if (version != revision) return;
                count.TextContent = $"{label} · 节点 {row.Active.Nodes} · 批次 {row.Active.VisibleBatches}";
                last = $"{label} · 120 帧 · {row.P50:F2} / {row.P95:F2} / {row.P99:F2} ms";
                timing.TextContent = last;
            } catch (OperationCanceledException) { }
            catch (Exception error) {
                if (version == revision) timing.TextContent = "采集失败 · "+error.Message;
                GD.PushError(error.ToString());
            }
        }
        void Restart() {
            var resources = ReadResources();
            string label = $"显示 {meters.VisibleCount} / 跟随 {resources.WorldBindings}";
            count.TextContent = $"{label} · 节点 {resources.Nodes} · 批次 {resources.VisibleBatches}";
            previous.TextContent = "上次 · "+(last ?? "无");
            timing.TextContent = "预热与采样中";
            _ = Sample(++revision,label);
        }
        root.Get<Yio.Button>("toggle-half").Clicked += () => {
            if (meters == null) return;
            half = !half;
            meters.SetHalfHidden(half);
            Restart();
        };
        root.Get<Yio.Button>("cycle-follow").Clicked += () => {
            if (meters == null) return;
            meters.SetFollowCount(meters.FollowCount switch {500=>250,250=>0,_=>500});
            Restart();
        };
        root.Context.CallAfterLayout(() => {
            if (root != page) return;
            meters = new ProjectedMeters(this,root.Get<Yio.Container>("stress-bench"));
            Restart();
        });
        releaseSpecimen = () => { revision++; meters?.Dispose(); };
    }
}
