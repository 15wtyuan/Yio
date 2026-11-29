const zone = document.getElementById('custom-zone'), mark = document.getElementById('cursor-mark');
document.addEventListener('pointermove', event => {
  const node = document.elementFromPoint(event.clientX, event.clientY);
  const cursor = getComputedStyle(node).cursor;
  document.getElementById('cursor-reading').textContent = cursor === 'none' ? '自绘' : cursor === 'pointer' ? '手形' : '箭头';
  mark.classList.toggle('shown', cursor === 'none');
  if (cursor === 'none') {
    const rect = zone.getBoundingClientRect();
    mark.style.transform = 'translate(' + (event.clientX - rect.x - 4) + 'px,' + (event.clientY - rect.y - 4) + 'px)';
  }
}, true);
