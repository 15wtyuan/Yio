const pane = document.getElementById("list-window"), list = document.getElementById("spec-list");
const rows = Array.from({length:10000}, (_,i) => ({id:i, version:1}));
const slots = [];
let offsets = [], picked = -1, next = rows.length, reuses = 0, taps = 0, allTall = false;
const icons = ["amber","sky","moss"];
const choose = (row) => allTall || row.id % 3 === 2 ? "tall" : "short";
function useSelector(selector) {
  const next = [0];
  for (const row of rows) {
    const template = selector(row);
    if (template !== "short" && template !== "tall") throw new TypeError("Missing row template");
    next.push(next.at(-1) + (template === "tall" ? 38 : 26));
  }
  offsets = next;
  list.style.height = offsets.at(-1) + "px";
}
list.style.position = "relative";
function indexRows() {
  useSelector(choose);
  list.style.flexShrink = "0";
}
function firstVisible(y) {
  let low = 0, high = rows.length;
  while (low < high) {
    const mid = (low+high) >> 1;
    if (offsets[mid+1] <= y) low = mid+1;
    else high = mid;
  }
  return low;
}
function materialize() {
  const first = firstVisible(pane.scrollTop), last = Math.min(rows.length-1, firstVisible(pane.scrollTop+pane.clientHeight-1));
  const start = Math.max(0, first-1), end = Math.min(rows.length-1,last+1);
  for (const slot of slots) {
    if (slot.index < start || slot.index > end) { slot.index = -1; slot.element.style.display = "none"; }
  }
  for (let i=start; i<=end; i++) {
    let slot = slots.find(s => s.index === i) || slots.find(s => s.index === -1);
    if (!slot) {
      const element = document.getElementById("short").content.firstElementChild.cloneNode(true);
      Object.assign(element.style,{position:"absolute",left:"0",width:"100%"});
      list.append(element);
      slot = {index:-1, element, record:-1};
      slots.push(slot);
      element.addEventListener("click", () => { picked = slot.record; taps++; materialize(); });
    }
    const row = rows[i], element = slot.element;
    if (slot.record !== -1 && slot.record !== row.id) reuses++;
    slot.index = i;
    slot.record = row.id;
    element.dataset.index = String(i);
    element.style.display = "flex";
    element.style.top = offsets[i]+"px";
    element.classList.toggle("tall",choose(row) === "tall");
    element.classList.toggle("picked",row.id === picked);
    const variant = (row.id + row.version - 1) % icons.length;
    element.querySelector("img").src = "../reference/" + icons[variant] + ".png";
    element.querySelector(".wear-fill").style.width = (8 * (variant + 1)) + "px";
    element.querySelector("span").textContent = `[${i}]  记录 ${String(row.id).padStart(5,"0")}  /  v${row.version}`;
  }
  document.getElementById("list-total").textContent = "数据 "+rows.length;
  document.getElementById("list-range").textContent = `可见索引 ${rows.length ? first : -1} – ${last}`;
  document.getElementById("list-pool").textContent = `实例 ${slots.length}  /  复用 ${reuses}`;
  document.getElementById("list-selection").textContent = "选中 · "+(picked < 0 ? "无" : String(picked).padStart(5,"0"));
  const index = picked < 0 ? -1 : rows.findIndex(row => row.id === picked);
  document.getElementById("list-identity").textContent = index < 0 ? "未选择记录" : `索引 ${index} · v${rows[index].version} · 点击 ${taps}`;
}
function jump(i) {
  pane.scrollTop = offsets[Math.max(0, Math.min(i,rows.length-1))];
  materialize();
}
pane.addEventListener("scroll",materialize);
document.getElementById("list-jump").addEventListener("click",()=>jump(8000));
document.getElementById("list-home").addEventListener("click",()=>jump(0));
document.getElementById("list-insert").addEventListener("click",()=>{ rows.unshift({id:next++,version:1}); indexRows(); jump(0); });
document.getElementById("list-update").addEventListener("click",()=>{ if (rows.length) rows[0].version++; jump(0); });
document.getElementById("list-delete").addEventListener("click",()=>{
  if (!rows.length) return;
  jump(0);
  const ghost = slots.find(s=>s.index===0).element.cloneNode(true);
  ghost.removeAttribute("data-index");
  ghost.style.pointerEvents = "none";
  ghost.classList.add("exiting");
  list.append(ghost);
  ghost.addEventListener("animationend",()=>ghost.remove(),{once:true});
  if (picked === rows.shift().id) picked = -1;
  indexRows(); jump(0);
});
document.getElementById("list-move").addEventListener("click", () => {
  const from = rows.findIndex(row => row.id === picked);
  if (from < 0 || rows.length < 2) return;
  const to = from === 0 ? Math.min(3, rows.length - 1) : 0;
  const [record] = rows.splice(from, 1);
  rows.splice(to, 0, record);
  indexRows(); jump(0);
});
document.getElementById("list-batch").addEventListener("click", () => {
  for (const row of rows.slice(0, 4)) row.version++;
  materialize();
});
document.getElementById("list-template").addEventListener("click", () => {
  allTall = !allTall;
  indexRows(); materialize();
  document.getElementById("list-templates").textContent = allTall ? "全部高行" : "每三项一高行";
});
document.getElementById("list-invalid").addEventListener("click", () => {
  try { useSelector(row => row === rows[0] ? null : choose(row)); }
  catch { document.getElementById("list-templates").textContent = "已拒绝空模板"; }
});
indexRows(); materialize();
