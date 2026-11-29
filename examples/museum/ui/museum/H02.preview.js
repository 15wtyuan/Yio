const pin = document.getElementById("world-pin"), plate = document.getElementById("world-plate");
document.documentElement.style.backgroundColor = "#f0eee6";
const target = document.getElementById("reference-target"), readout = document.getElementById("world-reading");
let state = "初始", shifted = false;
function draw() {
  const visible = state === "初始" || state === "相机移动";
  const cx = innerWidth / 2 - (shifted ? .64 * innerHeight / 4 : 0), cy = innerHeight / 2;
  for (const [element, x, y, w, h] of [
    [target, cx-.16*innerHeight/4, cy-.12*innerHeight/4, .32*innerHeight/4, .24*innerHeight/4],
    [plate, cx-14*.0074*innerHeight/4, cy-3*.0074*innerHeight/4, 28*.0074*innerHeight/4, 6*.0074*innerHeight/4],
    [pin, cx-6, cy-26, 12, 12],
  ]) {
    Object.assign(element.style,{display:visible ? "flex" : "none",left:x+"px",top:y+"px",width:w+"px",height:h+"px"});
  }
  const value = visible ? `标记 (${Math.round(cx-6)}, ${Math.round(cy-26)})` : "标记隐藏";
  readout.textContent = `${state}  ·  ${value}  ·  绑定 ${state === "销毁" ? 0 : 2}`;
}
for (const [id, name] of [["move-camera","相机移动"],["target-out","屏外"],["target-behind","镜后"],["target-destroy","销毁"]]) {
  document.getElementById(id).addEventListener("click", () => {
    if (state === "销毁") return;
    if (id === "move-camera") shifted = !shifted;
    state = name;
    draw();
  });
}
addEventListener("resize", draw);
draw();
