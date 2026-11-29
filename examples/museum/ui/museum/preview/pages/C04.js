const find = id => document.getElementById(id);
const family = find('family'), primary = find('primary'), reserve = find('reserve');
const progress = find('progress');
class MuseumGauge extends HTMLElement {
  connections = 0;
  disconnections = 0;
  ticks = 0;
  connectedCallback() {
    this.connections++;
    const tick = () => { this.ticks++; this.frame = requestAnimationFrame(tick); };
    this.frame = requestAnimationFrame(tick);
  }
  disconnectedCallback() { this.disconnections++; cancelAnimationFrame(this.frame); }
}
customElements.define('museum-gauge', MuseumGauge);
let previousTicks = 0, rule = null;
let guest = null, extraRow = null, extraConnected = 0, extraDisconnected = 0;
function readExtra() {
  find('extra-reading').textContent = '单件在架 ' + Number(guest !== null) + ' / 连接 ' + extraConnected + ' / 断开 ' + extraDisconnected;
}
function removeExtra() {
  if (!guest) return;
  extraRow.remove();
  extraDisconnected += guest.disconnections;
  extraRow = guest = null;
  readExtra();
}
find('attach-extra').addEventListener('click', () => {
  if (guest || !family.isConnected) return;
  extraRow = find('extra-template').content.firstElementChild.cloneNode(true);
  find('extra-gauges').append(extraRow);
  guest = extraRow.querySelector('museum-gauge');
  extraConnected += guest.connections;
  readExtra();
});
find('detach-extra').addEventListener('click', removeExtra);
function read() {
  find('lifecycle-reading').textContent = '连接 ' + (primary.connections + reserve.connections) + ' / 断开 ' + (primary.disconnections + reserve.disconnections);
}
find('duplicate').addEventListener('click', () => {
  try { customElements.define('museum-gauge', MuseumGauge); find('registration').textContent = '重复注册被接受'; }
  catch { find('registration').textContent = '重复注册已拒绝'; }
});
find('part-rule').addEventListener('click', () => {
  if (rule) { rule.remove(); rule = null; }
  else {
    rule = document.createElement('style');
    rule.textContent = '.primary [part="strip"] { background-color:#f4bd54 }';
    document.head.append(rule);
  }
});
find('set-meter').addEventListener('click', () => { progress.setAttribute('aria-valuenow', progress.getAttribute('aria-valuenow') === '60' ? '100' : '60'); });
find('read-ticks').addEventListener('click', () => {
  const ticks = primary.ticks + reserve.ticks;
  find('tick-reading').textContent = ticks > previousTicks ? '组件仍在更新' : '组件更新已停止';
  previousTicks = ticks;
  read();
});
find('remove-family').addEventListener('click', () => { family.remove(); removeExtra(); read(); });
read();
readExtra();
