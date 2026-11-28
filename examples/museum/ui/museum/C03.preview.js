const pane = document.getElementById("list-window"), list = document.getElementById("spec-list");
const rows = Array.from({length:10000}, (_,i) => ({id:i, version:1}));
const slots = [];
let offsets = [], picked = -1, next = rows.length, reuses = 0;
list.style.position = "relative";
function indexRows() {
  offsets = [0];
  for (const row of rows) offsets.push(offsets.at(-1) + (row.id % 3 === 2 ? 38 : 26));
  list.style.height = offsets.at(-1)+"px";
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
      element.addEventListener("click", () => { picked = slot.record; materialize(); });
    }
    const row = rows[i], element = slot.element;
    if (slot.record !== -1 && slot.record !== row.id) reuses++;
    slot.index = i;
    slot.record = row.id;
    element.dataset.index = String(i);
    element.style.display = "flex";
    element.style.top = offsets[i]+"px";
    element.classList.toggle("tall",row.id % 3 === 2);
    element.classList.toggle("picked",row.id === picked);
    element.firstElementChild.textContent = `[${i}]  记录 ${String(row.id).padStart(5,"0")}  /  v${row.version}`;
  }
  document.getElementById("list-total").textContent = "数据 "+rows.length;
  document.getElementById("list-range").textContent = `可见索引 ${rows.length ? first : -1} – ${last}`;
  document.getElementById("list-pool").textContent = `实例 ${slots.length}  /  复用 ${reuses}`;
  document.getElementById("list-selection").textContent = "选中 · "+(picked < 0 ? "无" : String(picked).padStart(5,"0"));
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
indexRows(); materialize();
