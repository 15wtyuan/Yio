using Yio;

public partial class Museum
{
    int dialogHostKeys;

    void BindDialogs()
    {
        dialogHostKeys = 0;
        int clicks = 0, keys = 0, decisions = 0;
        page.Get<Yio.Button>("background").Clicked += () =>
            page.Get<TextElement>("clicks").TextContent = (++clicks).ToString();
        page.On<KeyDownEvent>(e => {
            if (e.Key == YioKeyCode.M) page.Get<TextElement>("ui-keys").TextContent = (++keys).ToString();
        });
        page.Get<Yio.Button>("confirm").Clicked += () =>
            page.Get<TextElement>("decisions").TextContent = (++decisions).ToString();
    }
}
