import { ready } from '/yio-preview/lib/boot.js';

const easeOutCubic = (t) => 1 - Math.pow(1 - t, 3);

function tweenHeight(el, from, to, dur, done) {
  const t0 = performance.now();
  const step = (now) => {
    const t = Math.min(1, (now - t0) / dur);
    el.style.height = (from + (to - from) * easeOutCubic(t)) + 'px';
    if (t < 1) requestAnimationFrame(step);
    else if (done) done();
  };
  requestAnimationFrame(step);
}

ready.then(() => {
  const fold = document.getElementById('fold-body');
  const btnFold = document.getElementById('btn-fold');
  if (fold && btnFold) {
    btnFold.addEventListener('click', () => {
      const open = fold.classList.toggle('open');
      btnFold.textContent = open ? '收起' : '展开';
    });
  }
  const pair = document.getElementById('sidebar-pair');
  const btnSide = document.getElementById('btn-sidebar');
  if (pair && btnSide) {
    btnSide.addEventListener('click', () => {
      const collapsed = pair.classList.toggle('collapsed');
      btnSide.textContent = collapsed ? '展开侧栏' : '收起侧栏';
    });
  }
  const vw = document.getElementById('vw-panel');
  const btnVw = document.getElementById('btn-vw');
  if (vw && btnVw) {
    btnVw.addEventListener('click', () => {
      const wide = vw.classList.toggle('wide');
      btnVw.textContent = wide ? '缩回' : '拉宽';
    });
  }
  const panel = document.getElementById('tween-panel');
  const btnTween = document.getElementById('btn-tween');
  if (panel && btnTween) {
    let tall = false;
    btnTween.addEventListener('click', () => {
      tall = !tall;
      tweenHeight(panel, tall ? 60 : 220, tall ? 220 : 60, 600);
      btnTween.textContent = tall ? 'C# 回落' : 'C# 动画';
    });
  }
});
