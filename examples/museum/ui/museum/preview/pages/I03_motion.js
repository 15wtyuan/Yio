const byId = id => document.getElementById(id), bar = byId('meter');
let frame;
function animate(value, duration, reverse = false) {
  cancelAnimationFrame(frame);
  const from = Number(bar.getAttribute('aria-valuenow'));
  const min = Number(bar.getAttribute('aria-valuemin')), max = Number(bar.getAttribute('aria-valuemax'));
  const goal = Math.min(max, Math.max(min, value)), start = performance.now();
  byId('motion-target').textContent = '目标 ' + goal;
  function tick(now) {
    const t = Math.min(1, (now-start) / duration);
    bar.setAttribute('aria-valuenow', String(from + (goal-from) * (1 - (1-t)**3)));
    const width = byId('fill').getBoundingClientRect().width;
    if (reverse && width >= 96 && width < 240) {
      byId('motion-state').textContent = '越过四成，正在折返';
      animate(min - 50, 450);
    } else if (t < 1) frame = requestAnimationFrame(tick);
    else if (goal === min) byId('motion-state').textContent = '从中段折返，已到下限';
  }
  frame = requestAnimationFrame(tick);
}
byId('run').addEventListener('click', () => {
  bar.setAttribute('aria-valuenow', bar.getAttribute('aria-valuemin'));
  byId('motion-state').textContent = '向上限移动';
  animate(100, 1200, true);
});
byId('upper').addEventListener('click', () => {
  byId('motion-state').textContent = '改往上限'; animate(100, 450);
});
