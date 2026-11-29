const rack = document.getElementById('rack');
let serial = 0, clicks = 0;
function showOrder() {
  const labels = Array.from(rack.querySelectorAll('.clone #serial'), n => n.textContent);
  document.getElementById('order').textContent = labels.join(' · ') || '无实例';
}
document.getElementById('clone-row').addEventListener('click', () => {
  const row = document.getElementById('blueprint').content.firstElementChild.cloneNode(true);
  const number = String(++serial);
  row.querySelector('#serial').textContent = number;
  row.querySelector('#pick').addEventListener('click', () => {
    row.classList.toggle('selected');
    document.getElementById('readout').textContent = '点击 ' + (++clicks) + ' · ' + number;
  });
  rack.append(row);
  showOrder();
});
document.getElementById('remove-row').addEventListener('click', () => {
  rack.querySelector('.clone')?.remove();
  showOrder();
});
