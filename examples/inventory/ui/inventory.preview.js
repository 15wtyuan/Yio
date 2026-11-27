const items = {
  compass: ["黄铜罗盘", "在林线以下辨认方向。"],
  journal: ["野外手记", "记下沿路遇到的植物与地形。"],
  flint: ["营地火种", "在潮湿的山谷里生起篝火。"],
};

function selectItem(id) {
  for (const button of document.querySelectorAll(".item")) {
    button.classList.toggle("selected", button.id === id);
  }
  document.getElementById("detail-name").textContent = items[id][0];
  document.getElementById("detail-description").textContent = items[id][1];
}

for (const [id, [name]] of Object.entries(items)) {
  const button = document.getElementById(id);
  button.textContent = name;
  button.addEventListener("click", () => selectItem(id));
}
selectItem("compass");
