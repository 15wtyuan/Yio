using Godot;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;
using System.Threading.Tasks;

public partial class Museum
{
    async Task InputKey(Key code, uint unicode = 0)
    {
        foreach (bool pressed in new[] { true, false })
        {
            Input.ParseInputEvent(new InputEventKey { Keycode = code, Unicode = pressed ? unicode : 0, Pressed = pressed });
            await Frames(2);
        }
    }

    async Task AuditInputs(string directory)
    {
        Open("I02");
        await Frames();
        var result = new Dictionary<string, object>();
        async Task Record(string state)
        {
            await ClickNode("inspect-input");
            result[state] = new {
                text = page.Get<Yio.TextField>("limited").Value,
                memo = page.Get<Yio.TextArea>("sample").Value,
                reading = page.Get<Yio.TextElement>("input-reading").TextContent,
            };
        }
        await Record("initial");
        await ClickNode("limited");
        await InputKey(Key.None, 0x1F600);
        await InputKey(Key.A, 'A');
        await Record("full");
        await ClickNode("limited");
        page.Get<Yio.TextField>("limited").Selection = new Yio.TextSelection(0, 4);
        await InputKey(Key.None, '中');
        await Record("replaced");
        await ClickNode("locked");
        await InputKey(Key.X, 'X');
        await ClickNode("variant");
        await Record("narrow");
        await ClickNode("sample");
        var memo = page.Get<Yio.TextArea>("sample");
        int end = System.Text.Encoding.UTF8.GetByteCount(memo.Value);
        memo.Selection = new Yio.TextSelection(end, end);
        stage.SetImePreedit("ni");
        await InputKey(Key.Enter);
        await InputKey(Key.None, '你');
        await Record("candidate");
        await ClickNode("sample");
        end = System.Text.Encoding.UTF8.GetByteCount(memo.Value);
        memo.Selection = new Yio.TextSelection(end, end);
        await InputKey(Key.Enter);
        await Record("newline");
        using var image = GetViewport().GetTexture().GetImage();
        if (image.SavePng(Path.Combine(directory, "I02.png")) != Error.Ok)
            throw new IOException("Cannot save the text input specimen");
        await ClickNode("reset");
        await Record("reset");
        File.WriteAllText(Path.Combine(directory, "I02.json"), JsonSerializer.Serialize(result));
    }
}
