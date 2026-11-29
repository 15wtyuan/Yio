using Yio;
using System.Linq;
using System.Text;

public partial class Museum
{
    void BindTextEditing()
    {
        var line = page.Get<TextField>("mask");
        var memo = page.Get<TextArea>("memo");
        string[] modes = { "none", "disc", "circle", "square" };
        int mode = 0, changes = 0, submits = 0;
        void ShowLine() => page.Get<TextElement>("line-reading").TextContent =
            $"{modes[mode]}　原文 {line.Value}　变化 {changes}　提交 {submits}";
        line.ValueChanged += _ => { changes++; ShowLine(); };
        line.Submitted += value => {
            submits++;
            page.Get<TextElement>("last-submit").TextContent = $"已提交 {value}";
            ShowLine();
        };
        memo.ValueChanged += _ => page.Get<TextElement>("memo-reading").TextContent =
            $"多行长度 {memo.Value.Length}　换行 {memo.Value.Split('\n').Length - 1}";
        page.Get<Button>("change-mask").Clicked += () => {
            line.Classes.Remove(modes[mode]);
            mode = (mode + 1) % modes.Length;
            line.Classes.Add(modes[mode]);
            ShowLine();
        };
        page.Get<Button>("select-middle").Clicked += () => {
            line.Focus();
            var characters = line.Value.EnumerateRunes().Take(3).ToArray();
            line.Selection = new TextSelection(characters.Take(1).Sum(r => r.Utf8SequenceLength),
                characters.Sum(r => r.Utf8SequenceLength));
        };
        page.Get<Button>("restore-line").Clicked += () => {
            line.Value = "12345678";
            line.Focus();
            ShowLine();
        };
        page.Get<Button>("inspect-editors").Clicked += () => {
            string locked = page.Get<TextArea>("readonly-note").Value;
            string blocked = page.Get<TextArea>("disabled-note").Value;
            string disabled = page.Get<TextField>("disabled-line").Value;
            page.Get<TextElement>("locks-reading").TextContent = $"{locked} / {blocked} / {disabled}";
        };
    }
}
