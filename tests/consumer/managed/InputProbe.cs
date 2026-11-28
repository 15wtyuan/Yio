using Godot;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Threading.Tasks;
using Yio;

public partial class InputProbe : Godot.Node
{
    GodotStageDriver stage;
    async Task Frames(int n) { for(int i=0;i<n;i++) await ToSignal(GetTree(),SceneTree.SignalName.ProcessFrame); }
    static void Require(bool ok,string label){if(!ok)throw new InvalidOperationException(label);}
    static void Push(InputEvent e) => Input.ParseInputEvent(e);
    async Task Touch(Vector2 pos,bool down,int index=5)
    {
        Push(new InputEventScreenTouch {Index=index,Position=pos,Pressed=down}); await Frames(3);
    }
    async Task Move(Vector2 pos,int index=5)
    {
        Push(new InputEventScreenDrag {Index=index,Position=pos}); await Frames(2);
    }
    async Task Key(Godot.Key key,uint unicode=0)
    {
        Push(new InputEventKey {Keycode=key,Pressed=true,Unicode=unicode}); await Frames(2);
        Push(new InputEventKey {Keycode=key,Pressed=false}); await Frames(2);
    }
    [DllImport("user32.dll")] static extern nint SendMessageW(nint hwnd,uint msg,nuint wParam,nint lParam);
    [DllImport("imm32.dll")] static extern nint ImmGetContext(nint hwnd);
    [DllImport("imm32.dll")] static extern bool ImmReleaseContext(nint hwnd,nint context);
    [DllImport("imm32.dll",CharSet=CharSet.Unicode)]
    static extern bool ImmSetCompositionStringW(nint context,uint index,string text,int length,nint reading,int readingLength);
    nint WindowHandle() => (nint)DisplayServer.WindowGetNativeHandle(DisplayServer.HandleType.WindowHandle,GetWindow().GetWindowId());
    [StructLayout(LayoutKind.Sequential)]
    struct CandidateForm
    {
        public uint Index, Style;
        public int X, Y, Left, Top, Right, Bottom;
    }
    [DllImport("imm32.dll")] static extern bool ImmGetCandidateWindow(nint context, uint index, out CandidateForm form);

    unsafe bool CheckImeAnchor(Yio.TextField field)
    {
        if (!OperatingSystem.IsWindows()) return false;
        nint window = WindowHandle(), context = ImmGetContext(window);
        if (context == 0) return false;
        try
        {
            if (!ImmGetCandidateWindow(context, 0, out var form)) return false;
            Yio.Bindings.CursorRectRepr rect;
            Require(Yio.Bindings.Native.yio_stage_get_cursor_rect((Yio.Bindings.StageHandle*)stage.Host.StagePtr, field._id, &rect) == 0, "caret");
            var expected = GetViewport().GetScreenTransform() * stage.ToViewport(new Vector2(rect.x, rect.y + rect.h));
            Require(expected.DistanceTo(new Vector2(form.X, form.Y)) < 1.0f, $"IME anchor {form.X},{form.Y} expected {expected}");
            return true;
        }
        finally { ImmReleaseContext(window, context); }
    }
    bool NativePreedit(string value)
    {
        if (!OperatingSystem.IsWindows()) return false;
        nint window=WindowHandle(), context=ImmGetContext(window);
        if (context==0) return false;
        try
        {
            if(!ImmSetCompositionStringW(context,9,value,value.Length*2,0,0))return false;
            SendMessageW(window,0x10F,0,8);
            return DisplayServer.ImeGetText()==value;
        }
        finally{ImmReleaseContext(window,context);}
    }
    async Task Commit(char value)
    {
        if (!OperatingSystem.IsWindows()) { await Key(0,value); return; }
        SendMessageW(WindowHandle(),0x102,value,1);
        await Frames(4);
    }
    string DisplayText(string id)
    {
        using var doc=JsonDocument.Parse(stage.Host.DumpSceneJson());
        var node=doc.RootElement.EnumerateArray().First(n=>n.GetProperty("id").GetString()==id);
        return string.Concat(node.GetProperty("text").GetProperty("rows").EnumerateArray()
            .Select(row=>row.GetProperty("content").GetString()));
    }
    public override async void _Ready()
    {
        try
        {
            stage=new GodotStageDriver(); AddChild(stage);
            var page=stage.Instantiate("main","input");
            var button=page.Get<Yio.Button>("act");
            var field=page.Get<Yio.TextField>("name");
            var memo=page.Get<Yio.TextArea>("memo");
            var banner=page.Get<Yio.Container>("banner");
            var dot=page.Get<TextElement>("dot");
            var pages=new List<int>();
            var offsets=new List<float>();
            banner.PageChanged+=e=>{pages.Add(e.PageIndex);dot.TextContent=e.PageIndex.ToString();};
            Action<ScrollChangedEvent> scroll=e=>{
                if(offsets.Count>0)Require(Math.Abs(e.ScrollX-offsets[^1]-e.DeltaX)<0.1f,"scroll delta");
                offsets.Add(e.ScrollX);
            };
            banner.Scrolled+=scroll;
            await Frames(8);
            var r=button.Geometry.WorldRect;
            var start=new Vector2(r.X+r.Width/2,r.Y+r.Height/2);
            Push(new InputEventMouseMotion{Position=start}); await Frames(4);
            Require(Input.GetCurrentCursorShape()==Input.CursorShape.PointingHand,"system pointer");
            int pressed=0,released=0,clicks=0,held=0,drags=0;
            button.On<PointerDownEvent>(e=>{pressed++;button.SetPointerCapture(e.TouchId);});
            button.On<PointerUpEvent>(e=>released++);
            button.On<LongPressEvent>(e=>{held++;button.CancelClick(e.TouchId);});
            button.Clicked+=()=>clicks++;
            await Touch(start,true); await Frames(100);await Touch(start,false);
            Require(held==1 && clicks==0,"long press cancellation "+held+"/"+clicks);
            button.Draggable=true;
            button.On<DragMoveEvent>(e=>drags++);
            await Touch(start,true);await Move(start+new Vector2(25,0));await Move(start+new Vector2(88,0));await Touch(start+new Vector2(88,0),false);
            Require(pressed==2 && released==2 && drags>0 && clicks==0,$"captured drag {pressed}/{released}/{drags}/{clicks}");
            button.Draggable=false;button.Focus();await Frames(2);await Key(Godot.Key.Tab);
            Require(stage.Host.Context.FocusedNode?.Id=="name","keyboard focus");
            int singleChanges=0,multiChanges=0;
            field.ValueChanged+=e=>singleChanges++;memo.ValueChanged+=e=>multiChanges++;
            field.Value="A中B";
            field.Selection=new TextSelection(1,1);
            await Key(Godot.Key.Delete,0x7f);
            Require(field.Value=="AB" && field.Selection.Start==1,"forward delete removes one character");
            field.Value="AB";field.Selection=new TextSelection(1,2);await Frames(3);
            bool nativePreedit=NativePreedit("中");
            if(!nativePreedit)stage.SetImePreedit("中");
            await Frames(4);
            Require(field.Value=="AB" && DisplayText("name").Contains("中"),"single preedit displayed");
            var verifiedImeAnchor = CheckImeAnchor(field);
            var window = GetWindow();
            float scale = window.ContentScaleFactor;
            window.ContentScaleFactor = scale * 1.5f;
            await Frames(4);
            if (verifiedImeAnchor) Require(CheckImeAnchor(field), "IME anchor after stretch");
            window.ContentScaleFactor = scale;
            await Frames(4);
            await Commit('中');
            Require(field.Value=="A中" && field.Selection.Start==4 && field.Selection.End==4 && singleChanges>0,"single commit "+field.Value);
            memo.Focus();await Frames(3);memo.Value="甲";memo.Selection=new TextSelection(3,3);await Key(Godot.Key.Enter);
            stage.SetImePreedit("乙");await Frames(3);
            Require(!memo.Value.Contains("乙") && DisplayText("memo").Contains("乙"),"multiline preedit");
            await Commit('乙');Require(memo.Value=="甲\n乙" && memo.Selection.End==7 && multiChanges>0,"multiline value "+memo.Value);
            var box=banner.Geometry.WorldRect;var point=new Vector2(box.X+115,box.Y+box.Height/2);
            await Touch(point,true);
            for(int n=1;n<=10;n++)await Move(point-new Vector2(n*9,0));
            await Touch(point-new Vector2(90,0),false);await Frames(100);
            Require(banner.PageIndex==1 && Math.Abs(banner.ScrollPos.X-140)<1 && dot.TextContent=="1","touch snap "+banner.PageIndex+"/"+banner.ScrollPos.X+"/"+dot.TextContent);
            banner.ScrollToPage(2,ScrollBehavior.Smooth);await Frames(100);
            Require(banner.PageIndex==2 && Math.Abs(banner.ScrollPos.X-280)<1 && dot.TextContent=="2" && pages.Contains(1)&&pages.Contains(2),"program snap");
            banner.ScrollToPage(0,ScrollBehavior.Instant); await Frames(4);
            await Touch(point,true);await Move(point+new Vector2(65,0));await Frames(3);
            float overshoot=banner.ScrollPos.X;
            await Touch(point+new Vector2(65,0),false);await Frames(110);
            Require(overshoot<0 && Math.Abs(banner.ScrollPos.X)<1,"bounce "+overshoot);
            Push(new InputEventMouseButton{Position=point,ButtonIndex=MouseButton.WheelRight,Pressed=true,Factor=1});await Frames(8);
            Require(banner.ScrollPos.X>0,"wheel");
            banner.Scrolled-=scroll;int before=offsets.Count;banner.ScrollToPage(0,ScrollBehavior.Instant);await Frames(8);
            Require(before==offsets.Count,"scroll unsubscribe");
            var report=new{verifiedImeAnchor,preeditSource=nativePreedit?"Windows IMM":"Godot host callback",commitSource=OperatingSystem.IsWindows()?"WM_CHAR":"InputEventKey",pressed,released,held,drags,clicks,single=field.Value,multiline=memo.Value,singleChanges,multiChanges,pages,scrollNotifications=offsets.Count,overshoot};
            string json=JsonSerializer.Serialize(report);var args=OS.GetCmdlineUserArgs();
            if(args.Length>0)File.WriteAllText(Path.Combine(args[0],"input.json"),json);
            GD.Print("YIO_INPUT_OK "+json);GetTree().Quit();
        }
        catch(Exception error){GD.PushError(error.ToString());GetTree().Quit(1);}
    }
}
