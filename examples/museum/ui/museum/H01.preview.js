const slot = document.getElementById("native-slot");
const hit = document.getElementById("stage-hit");
let attached = true, upper = true, baseHits = 0, topHits = 0;
hit.style.border = "3px solid #eab356";
function paint() {
  slot.src = attached ? "../reference/section.png" : "../reference/foil-neutral.png";
  document.getElementById("stage-reading").textContent =
    `底层 ${baseHits}  /  上层 ${topHits}  ·  输入 ${upper ? "上层" : "底层"}  ·  场景 ${attached ? 1 : 0}`;
}
document.getElementById("switch-scene").addEventListener("click", () => { attached = !attached; paint(); });
document.getElementById("switch-stage").addEventListener("click", () => { upper = !upper; paint(); });
hit.addEventListener("click", () => { if (upper) topHits++; else baseHits++; paint(); });
paint();
