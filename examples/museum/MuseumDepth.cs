using System;
using System.Collections.Generic;
using Godot;
using Yio;

public partial class Museum
{
    void BindDepthProjection()
    {
        var world = new Node3D { Name = "DepthWorld" };
        AddChild(world);
        var camera = new Camera3D { Name = "Camera", Position = new Vector3(0,0,5), Fov = 53.130102f, Current = true };
        world.AddChild(camera);
        var wall = new MeshInstance3D {
            Name = "Wall", Mesh = new BoxMesh { Size = new Vector3(.44f,.40f,.06f) },
            Position = new Vector3(0,0,2.5f), Visible = false,
            MaterialOverride = new StandardMaterial3D { ShadingMode = BaseMaterial3D.ShadingModeEnum.Unshaded, AlbedoColor = new Color("586478") },
        };
        world.AddChild(wall);
        string[] names = {"a","b","c"};
        Vector3[] home = {new(-1.15f,0,1),new(0,0,-1),new(2.3f,0,-3)};
        Vector3[] change = {new(.35f,.12f,0),new(.28f,-.14f,0),new(-.50f,.18f,0)};
        int[] start = {15,29,43}, moved = {44,20,32};
        var anchors = new Node3D[names.Length];
        var bars = new Yio.Container[names.Length];
        var bindings = new List<IDisposable>();
        var marks = new Dictionary<Yio.Container,IDisposable>();
        var layer = page;
        var template = layer.GetTemplate("burst-template");
        var reading = page.Get<TextElement>("depth-reading");
        bool shifted = false, distant = false;
        void Read() => reading.TextContent = $"临时标记 {marks.Count}  ·  绑定 {stage.WorldBindingCount}";
        for (int i=0; i<names.Length; i++) {
            var anchor = new Node3D { Name = "Anchor-"+names[i], Position = home[i] };
            world.AddChild(anchor);
            anchors[i] = anchor;
            bars[i] = page.Get<Yio.Container>("fill-"+names[i]);
            bindings.Add(stage.MountInWorld(page.Get<Yio.Container>("plate-"+names[i]),anchor,.008f));
            bindings.Add(stage.FollowWorld(page.Get<Yio.Container>("pin-"+names[i]),anchor,camera,new Vector2(-26,-32)));
        }
        void Place() {
            for (int i=0; i<names.Length; i++) {
                var point = home[i] + (shifted ? change[i] : Vector3.Zero);
                if (i==0 && distant) point.Z -= 4;
                anchors[i].Position = point;
                bars[i].Style.Width = Length.Px(shifted ? moved[i] : start[i]);
            }
            wall.GlobalPosition = camera.ProjectPosition(camera.UnprojectPosition(anchors[1].GlobalPosition),2.5f);
        }
        bool RemoveMark(Yio.Container mark) {
            if (!marks.Remove(mark,out var follow)) return false;
            follow.Dispose();
            if (!mark.IsDisposed) mark.Dispose();
            return true;
        }
        page.Get<Yio.Button>("shift-targets").Clicked += () => { shifted = !shifted; Place(); };
        page.Get<Yio.Button>("change-depth").Clicked += () => { distant = !distant; Place(); };
        page.Get<Yio.Button>("shift-view").Clicked += () => {
            camera.Position = new Vector3(camera.Position.X == 0 ? .48f : 0,0,5);
            Place();
        };
        page.Get<Yio.Button>("move-wall").Clicked += () => wall.Visible = !wall.Visible;
        page.Get<Yio.Button>("burst").Clicked += () => {
            foreach (var anchor in anchors) {
                var mark = layer.AddChild(template.Instantiate());
                marks.Add(mark,stage.FollowWorld(mark,anchor,camera,new Vector2(-6,-48)));
                var ink = mark.Get<Yio.Container>("spark");
                ink.Tween(TweenChannel.Translate).From(0,0).To(0,-28).Duration(.8f).Start();
                ink.Tween(TweenChannel.Opacity).From(1).To(0).Duration(.8f).Start();
                layer.Context.CallLater(.8f,() => { if (RemoveMark(mark)) Read(); });
            }
            Read();
        };
        releaseSpecimen = () => {
            foreach (var mark in new List<Yio.Container>(marks.Keys)) RemoveMark(mark);
            foreach (var binding in bindings) binding.Dispose();
            if (GodotObject.IsInstanceValid(world)) world.QueueFree();
        };
        Place();
        Read();
    }
}
