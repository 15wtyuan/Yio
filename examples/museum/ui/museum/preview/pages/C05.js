const list = document.getElementById('component-list');
const source = document.getElementById('row-source');
const gauges = [];
class RowGauge extends HTMLElement {
  disconnections = 0;
  ticks = 0;
  connectedCallback() {
    const tick = () => { this.ticks++; this.frame = requestAnimationFrame(tick); };
    this.frame = requestAnimationFrame(tick);
  }
  disconnectedCallback() { this.disconnections++; cancelAnimationFrame(this.frame); }
}
customElements.define('museum-gauge', RowGauge);
for (let i = 0; i < 3; i++) {
  const row = source.content.firstElementChild.cloneNode(true);
  row.querySelector('#row-name').textContent = '行 ' + (i+1);
  list.append(row);
  gauges.push(row.querySelector('museum-gauge'));
}
let previous = 0;
function read() {
  const disconnected = gauges.reduce((n, gauge) => n + gauge.disconnections, 0);
  document.getElementById('list-life').textContent = '已绑定 ' + gauges.length + ' / 断开 ' + disconnected;
}
document.getElementById('dispose-list').addEventListener('click', () => { list.remove(); read(); });
document.getElementById('sample-list').addEventListener('click', () => {
  const ticks = gauges.reduce((n, gauge) => n + gauge.ticks, 0);
  document.getElementById('list-sampling').textContent = ticks > previous ? '行组件仍在更新' : '行组件更新已停止';
  previous = ticks;
});
read();
