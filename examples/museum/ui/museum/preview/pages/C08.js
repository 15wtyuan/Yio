const list = document.getElementById('swatches');
const items = Array.from(list.children);
document.getElementById('static-count').textContent = '直接子项 ' + items.length;
for (const item of items) item.addEventListener('click', () => {
  for (const swatch of items) swatch.classList.toggle('picked', swatch === item);
  document.getElementById('picked-swatch').textContent = '当前色票 ' + item.id;
});
