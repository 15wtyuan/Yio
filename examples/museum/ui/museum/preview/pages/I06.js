const pad = document.getElementById('pad');
const totals = { down:0, up:0, clicks:0, held:0, starts:0, ends:0, presses:0, releases:0 };
let press;
function render() {
  document.getElementById('events').textContent = `按下 ${totals.down}　释放 ${totals.up}　点击 ${totals.clicks}`;
  document.getElementById('motion').textContent = `长按 ${totals.held}　开始 ${totals.starts}　结束 ${totals.ends}`;
  document.getElementById('keys').textContent = `按键 ${totals.presses}　松键 ${totals.releases}`;
}
function paint(state) {
  pad.classList.remove('tapped','held','dragged');
  pad.classList.add(state);
}
pad.addEventListener('dragstart', e => e.preventDefault());
pad.addEventListener('touchmove', e => e.preventDefault(), { passive:false });
pad.addEventListener('contextmenu', e => e.preventDefault());
pad.addEventListener('pointerdown', e => {
  if (press) return;
  pad.focus();
  pad.setPointerCapture(e.pointerId);
  press = { id:e.pointerId, x:e.clientX, y:e.clientY, dragged:false, held:false };
  totals.down++;
  press.timer = setTimeout(() => { press.held = true; totals.held++; paint('held'); render(); }, 1500);
  render();
});
pad.addEventListener('pointermove', e => {
  if (!press || press.id !== e.pointerId || press.dragged) return;
  if (Math.hypot(e.clientX-press.x,e.clientY-press.y) <= (e.pointerType === 'mouse' ? 2 : 10)) return;
  clearTimeout(press.timer);
  press.dragged = true;
  totals.starts++;
  render();
});
function finish(e) {
  if (!press || e.pointerId !== press.id) return;
  clearTimeout(press.timer);
  totals.up++;
  if (press.dragged) { totals.ends++; paint('dragged'); }
  else if (e.type === 'pointerup') { totals.clicks++; if (!press.held) paint('tapped'); }
  press = null;
  render();
}
pad.addEventListener('pointerup', finish);
pad.addEventListener('pointercancel', finish);
pad.addEventListener('keydown', () => { totals.presses++; render(); });
pad.addEventListener('keyup', () => { totals.releases++; render(); });
