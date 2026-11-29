using System;
using System.Collections.Generic;
using System.Linq;
using Yio;

public partial class Museum
{
    sealed class MuseumGauge : CustomElement
    {
        public int Connections, Disconnections, Ticks;
        public MuseumGauge(UIContext context, ulong id) : base(context, id) { }
        protected override void OnConnected()
        {
            Connections++;
            OnUpdate(_ => Ticks++);
        }
        protected override void OnDisconnected() => Disconnections++;
    }

    void RegisterGauge() =>
        stage.Host.Context.RegisterComponent("museum-gauge", (context, id) => new MuseumGauge(context, id));

    void BindListComponents()
    {
        var list = page.Get<ListView>("component-list");
        var seen = new HashSet<MuseumGauge>();
        var life = page.Get<TextElement>("list-life");
        var sampling = page.Get<TextElement>("list-sampling");
        int previous = 0;
        void Read() => life.TextContent = $"已绑定 {seen.Count} / 断开 {seen.Sum(gauge => gauge.Disconnections)}";
        list.ItemTemplate = list.GetTemplate("row-source");
        list.BindItem = (row, index) => {
            var gauge = row.Get<MuseumGauge>("row-gauge");
            seen.Add(gauge);
            gauge.Get<TextElement>("row-name").TextContent = $"行 {index + 1}";
            Read();
        };
        list.ItemCount = 3;
        page.Get<Button>("dispose-list").Clicked += () => {
            if (!list.IsDisposed) list.Dispose();
            Read();
        };
        page.Get<Button>("sample-list").Clicked += () => {
            int actual = seen.Sum(gauge => gauge.Ticks);
            sampling.TextContent = actual > previous ? "行组件仍在更新" : "行组件更新已停止";
            previous = actual;
        };
    }

    void BindGaugeLifecycle()
    {
        var family = page.Get<CustomElement>("family");
        var one = family.Get<MuseumGauge>("primary");
        var two = family.Get<MuseumGauge>("reserve");
        var progress = one.Get<ProgressBar>("progress");
        var extras = family.Get<Container>("extra-gauges");
        var blueprint = page.GetTemplate("extra-template");
        var extraReading = page.Get<TextElement>("extra-reading");
        var reading = page.Get<TextElement>("lifecycle-reading");
        var ticking = page.Get<TextElement>("tick-reading");
        var diagnostic = page.Get<TextElement>("registration");
        int previousTicks = 0;
        int extraConnected = 0, extraDisconnected = 0;
        Container extraRow = null;
        MuseumGauge guest = null;
        IDisposable rule = null;
        void Read() => reading.TextContent = $"连接 {one.Connections + two.Connections} / 断开 {one.Disconnections + two.Disconnections}";
        void ReadExtra() => extraReading.TextContent = $"单件在架 {(guest == null ? 0 : 1)} / 连接 {extraConnected} / 断开 {extraDisconnected}";
        void RemoveExtra()
        {
            if (guest == null) return;
            if (!extraRow.IsDisposed) extraRow.Dispose();
            extraDisconnected += guest.Disconnections;
            extraRow = null;
            guest = null;
            ReadExtra();
        }
        page.Get<Button>("attach-extra").Clicked += () => {
            if (guest != null || family.IsDisposed) return;
            extraRow = extras.AddChild(blueprint.Instantiate());
            guest = extraRow.Get<MuseumGauge>("guest");
            extraConnected += guest.Connections;
            ReadExtra();
        };
        page.Get<Button>("detach-extra").Clicked += RemoveExtra;
        page.Get<Button>("duplicate").Clicked += () => {
            try { RegisterGauge(); diagnostic.TextContent = "重复注册被接受"; }
            catch (UIContractException) { diagnostic.TextContent = "重复注册已拒绝"; }
        };
        page.Get<Button>("read-ticks").Clicked += () => {
            int ticks = one.Ticks + two.Ticks;
            ticking.TextContent = ticks > previousTicks ? "组件仍在更新" : "组件更新已停止";
            previousTicks = ticks;
            Read();
        };
        page.Get<Button>("part-rule").Clicked += () => {
            if (rule == null) rule = page.Context.StyleSheet.Add(".primary::part(strip) { background-color:#f4bd54 }");
            else { rule.Dispose(); rule = null; }
        };
        page.Get<Button>("set-meter").Clicked += () => {
            if (!progress.IsDisposed) progress.Value = progress.Value == 60 ? 100 : 60;
        };
        page.Get<Button>("remove-family").Clicked += () => {
            if (!family.IsDisposed) family.Dispose();
            RemoveExtra();
            Read();
        };
        releaseSpecimen = () => rule?.Dispose();
        Read();
        ReadExtra();
    }
}
