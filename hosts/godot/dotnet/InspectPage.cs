using Godot;

namespace Yio
{
    public partial class InspectPage : Godot.Node
    {
        public override void _Ready()
        {
            var driver = new GodotStageDriver();
            AddChild(driver);
            var request = YioInspection.Request();
            if (driver.Host != null && request != null)
                driver.Instantiate(request.package,request.page);
        }
    }
}
