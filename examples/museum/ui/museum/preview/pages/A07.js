const bar = document.getElementById("manual");
let tall = false, handle, count = 0;
document.getElementById("height-tween").addEventListener("click", () => {
  const from = bar.getBoundingClientRect().height;
  tall = !tall;
  const height = tall ? 48 : 8;
  handle?.cancel();
  handle = bar.animate([{height:from+"px"}, {height:height+"px"}], {duration:700, easing:"linear"});
  handle.onfinish = () => {
    bar.style.height = height + "px";
    document.getElementById("reading").textContent = "完成 " + ++count;
  };
});
