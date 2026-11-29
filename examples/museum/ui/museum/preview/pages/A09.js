const motor = document.getElementById("motor");
const reading = document.getElementById("handle-reading");
let handle;
function bind(id, fn) { document.getElementById("handle-" + id).addEventListener("click", fn); }
bind("start", () => {
  handle?.cancel();
  handle = motor.animate([{transform:"translateX(0px)"}, {transform:"translateX(120px)"}], {duration:2000, easing:"linear", fill:"forwards"});
  handle.onfinish = () => { reading.textContent = "结束"; };
  reading.textContent = "播放中";
});
bind("pause", () => { if (handle?.playState === "running") { handle.pause(); reading.textContent = "暂停"; } });
bind("seek", () => { if (handle && handle.playState !== "finished") { handle.pause(); handle.currentTime = 1500; reading.textContent = "75%"; } });
bind("resume", () => { if (handle?.playState === "paused") { handle.play(); reading.textContent = "播放中"; } });
bind("stop", () => { handle?.cancel(); handle = null; reading.textContent = "停止"; });
