let selections = 0;
document.getElementById('tree').addEventListener('change', () => {
  document.getElementById('selections').textContent = String(++selections);
});
