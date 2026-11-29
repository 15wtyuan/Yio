const find = id => document.getElementById(id);
let ticks = 0, lastRead = 0, frame = null, timer = null, completions = 0, nextFrames = 0;
function tick() { ticks++; frame = requestAnimationFrame(tick); }
frame = requestAnimationFrame(tick);
find('pause-clock').addEventListener('click', () => {
  if (frame === null) {
    frame = requestAnimationFrame(tick);
    find('clock-state').textContent = '逐帧订阅中';
  } else {
    cancelAnimationFrame(frame);
    frame = null;
    find('clock-state').textContent = '逐帧订阅已停';
  }
});
find('read-clock').addEventListener('click', () => {
  find('elapsed').textContent = '累计 ' + ticks + ' 帧';
  find('elapsed-change').textContent = ticks > lastRead ? '比上次增加' : '与上次相同';
  lastRead = ticks;
});
find('start-timer').addEventListener('click', () => {
  clearTimeout(timer);
  let remaining = 3;
  function tickTimer() {
    find('countdown').textContent = remaining === 0 ? '倒数结束 ' + ++completions + ' 次' : '倒数 ' + remaining;
    if (remaining-- > 0) timer = setTimeout(tickTimer,150);
  }
  tickTimer();
});
find('queue-frame').addEventListener('click', () => {
  find('next-frame').textContent = '已排入下一帧';
  requestAnimationFrame(() => { find('next-frame').textContent = '下一帧已执行 ' + ++nextFrames + ' 次'; });
});
find('measure-bar').addEventListener('click', () => {
  const bar = find('bar');
  bar.classList.toggle('wide');
  requestAnimationFrame(() => { find('measured').textContent = '布局完成 ' + Math.round(bar.getBoundingClientRect().width) + ' px'; });
});
