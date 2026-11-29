using System;
using Yio;

public partial class Museum
{
    void BindMaskSpecimen()
    {
        var sheet = page.Context.StyleSheet;
        var variable = page.Get<Button>("log-variable").Style;
        IDisposable rule = null;
        page.Get<Button>("change-masks").Clicked += () => {
            if (rule == null) {
                rule = sheet.Add(".runtime-mask { clip-path:circle(22px at 32px 40px) }");
                variable.SetVar("--cut", "polygon(68px 8px,114px 40px,68px 72px)");
            } else {
                rule.Dispose();
                rule = null;
                variable.RemoveVar("--cut");
            }
        };
        releaseSpecimen = () => rule?.Dispose();
    }
}
