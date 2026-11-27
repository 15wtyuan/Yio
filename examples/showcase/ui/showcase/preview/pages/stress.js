import { ready } from '/yio-preview/lib/boot.js';
await ready;
const root = document.querySelector('.root'), bars = [];
const read = document.querySelector('#st-read');
let follow = false, half = false;
document.querySelector('#btn-st-make').onclick = () => {
  if (bars.length) return;
  const fragment = document.createDocumentFragment();
  for (let i = 0; i < 500; i++) {
    const node = document.querySelector('#st-bar').content.firstElementChild.cloneNode(true);
    node.querySelector('#st-fill').style.width = (18 + i % 68) + 'px';
    node.style.left = 360 + (i % 20) * 75 + 'px';
    node.style.top = 88 + Math.floor(i / 20) * 36 + 'px';
    bars.push(node); fragment.appendChild(node);
  }
  root.appendChild(fragment); read.textContent = '500 条 · 已生成';
};
document.querySelector('#btn-st-follow').onclick = () => {
  follow = !follow; read.textContent = bars.length + ' 条 · 跟随 ' + (follow ? bars.length : 0);
  for (const bar of bars) {
    for (const animation of bar.getAnimations()) animation.cancel();
    if (follow) bar.animate([{translate:'-8px 0'},{translate:'8px 0'}], {duration:1600,iterations:Infinity,direction:'alternate'});
  }
};
document.querySelector('#btn-st-hide').onclick = () => {
  half = !half;
  bars.slice(0, 250).forEach(bar => bar.style.display = half ? 'none' : 'block');
  read.textContent = bars.length + ' 条 · 可见 ' + (half ? Math.floor(bars.length / 2) : bars.length);
};
