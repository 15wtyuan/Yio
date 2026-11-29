const bench = document.getElementById('stress-bench');
const template = document.getElementById('meter');
const meters = [];
let half = false, follow = 500, revision = 0, last = '';
for (let i=0; i<500; i++) {
  const meter = template.content.firstElementChild.cloneNode(true);
  meter.firstElementChild.removeAttribute('id');
  meter.firstElementChild.style.width = (4+i*7%21)+'px';
  meter.style.left = (8+(i%25)*(bench.clientWidth-40)/25)+'px';
  meter.style.top = (4+Math.floor(i/25)*(bench.clientHeight-8)/20)+'px';
  bench.append(meter);
  meters.push(meter);
}
function restart() {
  const token = ++revision;
  const attached = meters.filter((_,i) => follow===500 || (follow===250 && i%2===0));
  meters.forEach((bar,i) => { bar.style.display = half && i%2 ? 'none' : 'flex'; });
  const visible = meters.filter(bar => bar.style.display !== 'none').length;
  const label = `显示 ${visible} / 跟随 ${attached.length}`;
  document.getElementById('meter-count').textContent = label+' · DOM 节点 '+document.querySelectorAll('*').length;
  document.getElementById('meter-time').textContent = '预热与采样中';
  document.getElementById('meter-prev').textContent = '上次 · '+(last || '无');
  const start = performance.now(), times = [];
  let previous, n = 0;
  function tick(now) {
    if (token !== revision) return;
    const shift = -.05*innerHeight/4*Math.sin(n++*Math.PI*2/120);
    for (const bar of attached) bar.style.transform = `translateX(${shift}px)`;
    if (now-start >= 1000 && previous !== undefined) times.push(now-previous);
    previous = now;
    if (times.length < 120) { requestAnimationFrame(tick); return; }
    const sorted = times.slice().sort((a,b) => a-b);
    const percentiles = [.5,.95,.99].map(p => sorted[Math.ceil(p*times.length)-1]);
    last = label+' · 120 帧 · '+percentiles.map(n => n.toFixed(2)).join(' / ')+' ms';
    document.getElementById('meter-time').textContent = last;
  }
  requestAnimationFrame(tick);
}
document.getElementById('toggle-half').addEventListener('click', () => { half = !half; restart(); });
document.getElementById('cycle-follow').addEventListener('click', () => { follow = follow===500 ? 250 : follow===250 ? 0 : 500; restart(); });
restart();
