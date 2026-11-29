const controls = ["letterbox", "fit-width", "fit-height"];
const selector = window.frameElement && parent.document.querySelector("#match");
const reading = document.getElementById("mode-reading");
function read() {
  reading.textContent = selector ? selector.value : "打开适配模式可进入预览工作台";
}
for (const mode of controls) {
  document.getElementById("mode-" + mode).addEventListener("click", () => {
    if (selector) {
      selector.value = mode;
      selector.dispatchEvent(new Event("change", {bubbles:true}));
      read();
    } else {
      localStorage.setItem("yioPreview.matchMode", mode);
      location.assign("/#/museum/L04");
    }
  });
}
if (selector) {
  selector.addEventListener("change", read);
  window.addEventListener("pagehide", () => selector.removeEventListener("change", read), {once:true});
}
read();
