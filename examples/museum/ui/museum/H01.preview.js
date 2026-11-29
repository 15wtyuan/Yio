const slot = document.getElementById("native-slot");
const hit = document.getElementById("stage-hit");
let attached = true, upper = true, baseHits = 0, topHits = 0;
let paused = false, nativeHits = 0, chip = null, requestPending = false;
let registered = null, template = null, loads = 0, packageState = "子包已卸载";
const hostReading = document.getElementById("host-reading");
function readHost() {
  hostReading.textContent = `世界${paused ? "已暂停" : "运行中"}  ·  原生点击 ${nativeHits}  ·  ${packageState}`;
}
const motion = slot.animate([{transform:"translateX(-3px)"},{transform:"translateX(3px)"}],
  {duration:1100,iterations:Infinity,direction:"alternate"});
document.getElementById("host-control").addEventListener("click", () => { nativeHits++; readHost(); });
document.getElementById("pause-world").addEventListener("click", () => {
  paused = !paused;
  if (paused || !attached) motion.pause(); else motion.play();
  readHost();
});
document.getElementById("switch-package").addEventListener("click", async () => {
  if (requestPending) return;
  if (registered) {
    registered = null;
    chip.style.backgroundColor = "#80b6a0";
    try {
      template();
      packageState = "子包已卸载 · 旧模板仍可创建";
    } catch (error) {
      if (error.name !== "InvalidStateError") throw error;
      packageState = "子包已卸载 · 旧实例可修改 / 旧模板已拒绝";
    }
  }
  else {
    requestPending = true;
    try {
      const workspace = await (await fetch("/api/workspace.json")).json();
      const source = workspace.packages.find(pkg => pkg.name === "swatch").pages.find(p => p.name === "chip");
      const html = await (await fetch(source.url)).text();
      registered = new DOMParser().parseFromString(html, "text/html").getElementById("chip");
      template = () => {
        if (!registered) throw new DOMException("子包已卸载", "InvalidStateError");
        return registered.cloneNode(true);
      };
      chip = template();
      document.getElementById("package-host").replaceChildren(chip);
      packageState = `host-swatch 已载入 · 新模板 ${++loads}`;
    } finally { requestPending = false; }
  }
  readHost();
});
hit.style.border = "3px solid #eab356";
function paint() {
  slot.src = attached ? "../reference/section.png" : "../reference/foil-neutral.png";
  if (!attached) { motion.pause(); motion.currentTime = 550; }
  else if (!paused) motion.play();
  document.getElementById("stage-reading").textContent =
    `底层 ${baseHits}  /  上层 ${topHits}  ·  输入 ${upper ? "上层" : "底层"}  ·  场景 ${attached ? 1 : 0}`;
}
document.getElementById("switch-scene").addEventListener("click", () => { attached = !attached; paint(); });
document.getElementById("switch-stage").addEventListener("click", () => { upper = !upper; paint(); });
hit.addEventListener("click", () => { if (upper) topHits++; else baseHits++; paint(); });
paint();
