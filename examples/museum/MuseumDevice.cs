using Godot;
using System;
using System.Buffers.Binary;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text.Json;
using Yio;

public partial class Museum
{
    int backgroundCount, resumeCount;
    Action refreshDevice;

    public override void _Notification(int what)
    {
        if (what == NotificationApplicationPaused) backgroundCount++;
        else if (what == NotificationApplicationResumed) resumeCount++;
        else return;
        refreshDevice?.Invoke();
    }

    void BindDeviceSpecimen()
    {
        int marker = 0;
        byte[] bytes = stage.ReadBytesFile("ui/museum.pkg.bin");
        if (bytes == null || bytes.Length < 8 || !bytes.AsSpan(0,4).SequenceEqual("YPKG"u8))
            throw new InvalidOperationException("museum.pkg.bin has no YPKG header");
        uint version = BinaryPrimitives.ReadUInt32LittleEndian(bytes.AsSpan(4,4));
        string sha = Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant();
        string platform = OS.GetName();
        var arch = RuntimeInformation.ProcessArchitecture;
        string abi = (platform,arch) switch {
            ("Android",Architecture.Arm64) => "arm64-v8a", ("Android",Architecture.X64) => "x86_64", _ => arch.ToString(),
        };
        void Set(string id,string value) => page.Get<TextElement>(id).TextContent = value;
        void Read()
        {
            var safe = stage.SafeViewportRect;
            var size = GetViewport().GetVisibleRect().Size;
            Set("device-platform",$"{platform} {OS.GetVersion()}  ·  {abi}  ·  {OS.GetModelName()}");
            string engine = Engine.GetVersionInfo()["string"].AsString();
            Set("device-host",$"Godot {engine}  ·  .NET {System.Environment.Version}");
            Set("device-window",$"{size.X} × {size.Y}  ·  ({safe.Position.X}, {safe.Position.Y}) {safe.Size.X} × {safe.Size.Y}");
            Set("device-package",$"YPKG {version}  ·  SHA-256 {sha[..16]}…");
            Set("device-life",$"退后台 {backgroundCount}  /  恢复 {resumeCount}  /  标记 {marker}");
            GD.Print("MUSEUM_DEVICE "+JsonSerializer.Serialize(new {
                platform,abi,engine,packageFormat=version,packageSha256=sha,marker,backgroundCount,resumeCount,
                viewport=new[]{size.X,size.Y},safeRect=new[]{safe.Position.X,safe.Position.Y,safe.Size.X,safe.Size.Y},
            }));
        }
        refreshDevice = Read;
        page.Get<Yio.Button>("device-mark").Clicked += () => { marker++; Read(); };
        page.Get<Yio.Button>("device-refresh").Clicked += Read;
        releaseSpecimen = () => refreshDevice = null;
        Read();
    }
}
