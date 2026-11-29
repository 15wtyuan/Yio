const bar = document.getElementById("manual");
const reading = document.getElementById("tween-reading");
let active, completions = 0;
function go(width) {
  const start = bar.getBoundingClientRect().width;
  active?.cancel();
  active = bar.animate([{width:start + "px"}, {width:width + "px"}], {duration:1000, easing:"linear"});
  active.onfinish = () => {
    bar.style.width = width + "px";
    reading.textContent = "完成 " + ++completions;
  };
}
document.getElementById("tween-long").addEventListener("click", () => go(192));
document.getElementById("tween-short").addEventListener("click", () => go(96));
document.getElementById("tween-return").addEventListener("click", () => {
  active?.cancel();
  bar.style.width = "48px";
  active = bar.animate([{width:"48px"}, {width:"192px"}],
    {duration:800, iterations:2, direction:"alternate", easing:"linear"});
  active.onfinish = () => { reading.textContent = "完成 " + ++completions; };
});
