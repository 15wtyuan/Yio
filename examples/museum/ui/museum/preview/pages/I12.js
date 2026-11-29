const byId = id => document.getElementById(id);
const token = byId('token'), surface = byId('surface');
let starts = 0, ends = 0, releases = 0, x = 0, y = 0, press;
function show() {
  byId('drag-reading').textContent = '拖动' + (token.draggable ? '开' : '关') +
    '　开始 ' + starts + '　结束 ' + ends + '　释放 ' + releases;
}
function boardMatrix() {
  const matrix = new DOMMatrix(getComputedStyle(surface).transform);
  const box = surface.getBoundingClientRect();
  const corners = [[0,0], [surface.offsetWidth,0], [0,surface.offsetHeight], [surface.offsetWidth,surface.offsetHeight]]
    .map(([x,y]) => matrix.transformPoint({x,y}));
  matrix.e += box.x - Math.min(...corners.map(p => p.x));
  matrix.f += box.y - Math.min(...corners.map(p => p.y));
  return matrix;
}
token.addEventListener('dragstart', e => e.preventDefault());
token.addEventListener('touchmove', e => e.preventDefault(), {passive:false});
token.addEventListener('contextmenu', e => e.preventDefault());
token.addEventListener('pointerdown', e => {
  if (press) return;
  token.setPointerCapture(e.pointerId);
  const world = new DOMPoint(e.clientX,e.clientY);
  press = {id:e.pointerId, world, local:world.matrixTransform(boardMatrix().inverse()), x,y, dragging:false};
});
token.addEventListener('pointermove', e => {
  if (!press || e.pointerId !== press.id || !token.draggable) return;
  const world = new DOMPoint(e.clientX,e.clientY);
  if (!press.dragging) {
    const distance = Math.max(Math.abs(world.x - press.world.x), Math.abs(world.y - press.world.y));
    if (distance <= (e.pointerType === 'mouse' ? 2 : 10)) return;
    press.dragging = true; starts++; show();
  }
  const matrix = boardMatrix();
  const local = world.matrixTransform(matrix.inverse());
  const back = local.matrixTransform(matrix);
  x = press.x + local.x - press.local.x; y = press.y + local.y - press.local.y;
  token.style.transform = 'translate(' + x + 'px,' + y + 'px)';
  const error = Math.ceil(Math.max(Math.abs(back.x-world.x), Math.abs(back.y-world.y)) - 0.0001);
  byId('coordinates').textContent = '舞台 ' + Math.round(world.x) + ',' + Math.round(world.y) +
    '　板内 ' + Math.round(local.x) + ',' + Math.round(local.y) + '　往返误差 ' + error + 'px';
});
function finish(e) {
  if (!press || press.id !== e.pointerId) return;
  if (press.dragging) ends++;
  press = null; releases++; show();
}
token.addEventListener('pointerup', finish);
token.addEventListener('pointercancel', finish);
byId('switch-drag').addEventListener('click', () => { token.draggable = !token.draggable; show(); });

let stop = false;
const route = byId('route'), child = byId('child'), reading = byId('route-reading');
route.addEventListener('click', () => { reading.textContent = '父捕获'; }, true);
child.addEventListener('click', e => {
  reading.textContent += ' / 目标 ' + e.currentTarget.id;
  if (stop) e.stopPropagation();
});
route.addEventListener('click', () => { reading.textContent += ' / 父冒泡'; });
child.addEventListener('focus', () => { byId('focus-reading').textContent = '焦点进入子按钮'; });
child.addEventListener('blur', () => { byId('focus-reading').textContent = '焦点离开子按钮'; });
byId('switch-route').addEventListener('click', () => {
  stop = !stop; reading.textContent = stop ? '子项阻断开' : '子项阻断关';
});
