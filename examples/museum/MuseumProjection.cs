using System;
using Godot;
using Yio;

public partial class Museum
{
    void BindProjectionSpecimen()
    {
        var world = new Node3D { Name = "ProjectionWorld" };
        AddChild(world);
        var camera = new Camera3D {
            Name = "Camera", Position = new Vector3(0,0,5),
            Projection = Camera3D.ProjectionType.Orthogonal, Size = 4, Current = true,
        };
        world.AddChild(camera);
        var target = new Node3D { Name = "Target" };
        world.AddChild(target);
        target.AddChild(new MeshInstance3D {
            Mesh = new BoxMesh { Size = new Vector3(.32f,.24f,.08f) },
            MaterialOverride = new StandardMaterial3D {
                ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded, AlbedoColor = new Color("#427860"),
            },
        });
        var pin = page.Get<Yio.Container>("world-pin");
        var plate = page.Get<Yio.Container>("world-plate");
        var billboardTarget = new Node3D { Position = new Vector3(0,0,.08f) };
        target.AddChild(billboardTarget);
        var mount = stage.MountInWorld(plate, billboardTarget, .0074f);
        var follow = stage.FollowWorld(pin, target, camera, new Vector2(-6,-26));
        string state = "初始";
        var reading = page.Get<TextElement>("world-reading");
        bool Alive() => GodotObject.IsInstanceValid(target) && !target.IsQueuedForDeletion();
        void PositionTarget(string name, Vector3 position) {
            if (!Alive()) return;
            target.Position = position;
            state = name;
        }
        page.Get<Yio.Button>("move-camera").Clicked += () => {
            if (!Alive()) return;
            camera.Position = new Vector3(camera.Position.X == 0 ? .64f : 0, 0, 5);
            PositionTarget("相机移动", Vector3.Zero);
        };
        page.Get<Yio.Button>("target-out").Clicked += () => PositionTarget("屏外",new Vector3(20,0,0));
        page.Get<Yio.Button>("target-behind").Clicked += () => PositionTarget("镜后",new Vector3(0,0,8));
        page.Get<Yio.Button>("target-destroy").Clicked += () => {
            if (Alive()) target.QueueFree();
            state = "销毁";
        };
        string previous = null;
        updateSpecimen = _ => {
            bool visible = Alive() && camera.IsPositionInFrustum(target.GlobalPosition);
            var rect = pin.Geometry.WorldRect;
            string text = visible
                ? $"{state}  ·  标记 ({Mathf.RoundToInt(rect.X)}, {Mathf.RoundToInt(rect.Y)})  ·  绑定 {stage.WorldBindingCount}"
                : $"{state}  ·  标记隐藏  ·  绑定 {stage.WorldBindingCount}";
            if (text != previous) { reading.TextContent = text; previous = text; }
        };
        releaseSpecimen = () => {
            follow.Dispose();
            mount.Dispose();
            if (GodotObject.IsInstanceValid(world)) world.QueueFree();
        };
    }
}
