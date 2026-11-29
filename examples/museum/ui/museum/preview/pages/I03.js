const id = name => document.getElementById(name);
const slider = id('slider'), meter = id('progress');
let changes = 0, commits = 0, progress = 40;
function slideReading() {
  id('slide-reading').textContent = slider.getAttribute('aria-valuenow') + ' / 变化 ' + changes + ' / 提交 ' + commits;
}
slider.addEventListener('input', () => { changes++; slideReading(); });
slider.addEventListener('change', () => { commits++; slideReading(); });
for (const [field, reading] of [['number','number-reading'],['locked-number','locked-reading'],['short-number','short-reading']]) {
  let edits = 0;
  id(field).addEventListener('input', () => {
    const raw = id(field).getAttribute('aria-valuenow');
    const value = raw && Number.isFinite(Number(raw)) ? String(Number(raw)) : '空或未完成';
    id(reading).textContent = value + ' / 变化 ' + (++edits);
  });
}
function show() {
  const pending = id('sample').classList.contains('pending');
  if (pending) meter.removeAttribute('aria-valuenow'); else meter.setAttribute('aria-valuenow', progress);
  id('meter-reading').textContent = pending ? '不定态' : progress + ' / 100';
}
for (const [name, value] of [['above-max',130],['below-min',-30]]) id(name).addEventListener('click', () => {
  progress = Math.max(Number(meter.getAttribute('aria-valuemin')), Math.min(Number(meter.getAttribute('aria-valuemax')), value));
  show();
});
id('pending').addEventListener('click', () => { id('sample').classList.toggle('pending'); show(); });
id('change-min').addEventListener('click', () => {
  const bar = id('offset-meter');
  const min = bar.getAttribute('aria-valuemin') === '500' ? 0 : 500;
  bar.setAttribute('aria-valuemin', min);
  id('offset-reading').textContent = '600 / 1000 · 起点 ' + min;
});
