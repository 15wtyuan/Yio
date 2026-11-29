using System;
using System.Collections.Generic;
using Godot;

namespace Yio
{
    public partial class GodotStageDriver
    {
        static readonly Dictionary<Viewport,List<GodotStageDriver>> Layers = new();
        static int serial;
        int _order, _serial;
        bool _acceptsInput = true, _ownsInput;
        uint _nextMount;
        readonly List<Binding> _worldBindings = new();

        [Export] public int StageOrder
        {
            get => _order;
            set { _order=value; if (_serial!=0) RefreshLayers(GetViewport()); }
        }
        [Export] public bool AcceptsInput
        {
            get => _acceptsInput;
            set { _acceptsInput=value; if (_serial!=0) RefreshLayers(GetViewport()); }
        }
        public int WorldBindingCount => _worldBindings.Count - shaders.Count;
        void RegisterLayer()
        {
            var viewport=GetViewport();
            if (Layers.Count == 0) GodotClipboard.Register();
            if (!Layers.TryGetValue(viewport,out var stages)) Layers[viewport]=stages=new();
            _serial=++serial;
            stages.Add(this);
            RefreshLayers(viewport);
        }
        void UnregisterLayer()
        {
            if (_serial==0) return;
            var viewport=GetViewport();
            Layers[viewport].Remove(this);
            _serial=0;
            SetInputOwner(false);
            RefreshLayers(viewport);
            if (Layers[viewport].Count==0) Layers.Remove(viewport);
            if (Layers.Count == 0) GodotClipboard.Unregister();
        }
        static void RefreshLayers(Viewport viewport)
        {
            var stages=Layers[viewport];
            stages.Sort((a,b)=>a._order!=b._order ? a._order.CompareTo(b._order) : a._serial.CompareTo(b._serial));
            foreach(var stage in stages)
            {
                RenderingServer.ViewportSetCanvasStacking(viewport.GetViewportRid(),stage._canvas,stage._order,stage._serial);
                stage.SetInputOwner(stage.IsInputOwner());
            }
        }
        bool IsInputOwner()
        {
            if (_serial==0 || !_acceptsInput) return false;
            var stages=Layers[GetViewport()];
            for (int i=stages.Count-1;i>=0;i--) if (stages[i]._acceptsInput) return stages[i]==this;
            return false;
        }
        void SetInputOwner(bool active)
        {
            if (_input==null) return;
            _input.Active=active;
            if (_ownsInput && !active) { _input.Deactivate(); _textInput?.Release(); }
            _ownsInput=active;
        }

        sealed class Binding : IDisposable
        {
            internal Func<bool> Update;
            internal Action Release;
            public void Dispose() { var release=Release; Release=null; release?.Invoke(); }
        }
        IDisposable Track(Func<bool> update, Action release)
        {
            var binding=new Binding{Update=update};
            binding.Release=()=>{ _worldBindings.Remove(binding); release(); };
            _worldBindings.Add(binding);
            return binding;
        }
        void UpdateWorldBindings()
        {
            for(int i=_worldBindings.Count-1;i>=0;i--)
                if (!_worldBindings[i].Update()) _worldBindings[i].Dispose();
        }
        void CheckSlot(Yio.Node slot)
        {
            if (_host==null || slot==null || slot.IsDisposed || slot.Context!=_host.Context)
                throw new ArgumentException("Expected a live UI node owned by this stage.",nameof(slot));
        }
        static bool Alive(Godot.Node node) => GodotObject.IsInstanceValid(node) && !node.IsQueuedForDeletion();
        static Vector2I SlotSize(Yio.Node slot)
        {
            var r=slot.Geometry.LayoutRect;
            return new Vector2I(Math.Max(2,Mathf.CeilToInt(r.Width)),Math.Max(2,Mathf.CeilToInt(r.Height)));
        }

        /// <summary>The slot takes ownership of an unparented scene with its own current Camera3D.</summary>
        public IDisposable BindNativeScene(Yio.Image slot,Node3D content)
        {
            CheckSlot(slot);
            if (!Alive(content) || content.GetParent()!=null) throw new ArgumentException("Supply an unparented scene instance.",nameof(content));
            var view=new SubViewport {Size=SlotSize(slot), TransparentBg=true, OwnWorld3D=true,
                World2D=new World2D(), RenderTargetUpdateMode=SubViewport.UpdateMode.Always};
            AddChild(view);
            view.AddChild(content);
            string old=slot.Src, key="yio_scene_"+view.GetInstanceId();
            _backend.Sprites.SceneTextures.Add(key,view.GetTexture());
            slot.Src=key;
            return Track(()=>{
                if (slot.IsDisposed || !Alive(content) || slot.Src!=key) return false;
                var size=SlotSize(slot);
                if(view.Size!=size) view.Size=size;
                return true;
            },()=>{
                if(!slot.IsDisposed && slot.Src==key) slot.Src=old;
                _backend.Sprites.SceneTextures.Remove(key);
                if(Alive(view)) view.QueueFree();
            });
        }

        /// <summary>Render an existing UI subtree on a billboard attached to a world node.</summary>
        public IDisposable MountInWorld(Yio.Node node,Node3D target,float pixelSize=.01f)
        {
            CheckSlot(node);
            if(!Alive(target) || !float.IsFinite(pixelSize) || pixelSize<=0) throw new ArgumentException("Expected a world target and a positive pixel size.");
            var view=new SubViewport {Size=SlotSize(node), TransparentBg=true, Disable3D=true,
                World2D=new World2D(), RenderTargetUpdateMode=SubViewport.UpdateMode.Always};
            AddChild(view);
            uint mount=++_nextMount;
            _backend.SetMount(mount,view);
            _host.SetNodeMount(node._id,mount);
            var sprite=new Sprite3D {Texture=view.GetTexture(),PixelSize=pixelSize,Billboard=BaseMaterial3D.BillboardModeEnum.Enabled,
                Shaded=false,TextureFilter=BaseMaterial3D.TextureFilterEnum.Nearest};
            target.AddChild(sprite);
            return Track(()=>{
                if(node.IsDisposed || !Alive(target) || !Alive(sprite)) return false;
                var size=SlotSize(node);
                if(view.Size!=size) { view.Size=size; _backend.SetMount(mount,view); }
                return true;
            },()=>{
                if(!node.IsDisposed) _host.SetNodeMount(node._id,0);
                _backend.ClearMount(mount,view.World2D.Canvas);
                if(Alive(sprite)) sprite.QueueFree();
                if(Alive(view)) view.QueueFree();
            });
        }

        /// <summary>Position the UI origin at a world point projected into this viewport.</summary>
        public IDisposable FollowWorld(Yio.Node node,Node3D target,Camera3D camera,Vector2 viewportOffset=default)
        {
            CheckSlot(node);
            if(!Alive(target) || !Alive(camera) || camera.GetViewport()!=GetViewport())
                throw new ArgumentException("The target needs a camera in this stage's viewport.");
            var initial=node.Transform.Position;
            return Track(()=>{
                if(node.IsDisposed || !Alive(target) || !Alive(camera)) return false;
                var point=camera.UnprojectPosition(target.GlobalPosition)+viewportOffset;
                bool visible=camera.IsPositionInFrustum(target.GlobalPosition) && GetViewport().GetVisibleRect().HasPoint(point);
                _host.SetNodeRenderVisible(node._id,visible);
                var screen=visible ? ToDesign(point) : new Vector2(-100000,-100000);
                var desired=new YioVector2(screen.X,screen.Y);
                var origin=node.Geometry.LocalToGlobal(YioVector2.Zero);
                if(node.Parent is { } parent)
                {
                    origin=parent.Geometry.GlobalToLocal(origin);
                    desired=parent.Geometry.GlobalToLocal(desired);
                }
                var pos=node.Transform.Position;
                node.Transform.Position=new YioVector2(pos.X+desired.X-origin.X,pos.Y+desired.Y-origin.Y);
                return true;
            },()=>{
                if(!node.IsDisposed) { node.Transform.Position=initial; _host.SetNodeRenderVisible(node._id,true); }
            });
        }
    }
}
