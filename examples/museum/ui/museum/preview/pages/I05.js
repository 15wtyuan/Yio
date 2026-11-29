let selections = 0;
document.getElementById('tree').addEventListener('change', () => {
  document.getElementById('selections').textContent = String(++selections);
});
document.getElementById('read-tabs').addEventListener('click', () => {
  document.getElementById('tab-reading').textContent =
    [...document.querySelectorAll('[role="tab"][aria-selected="true"]')].map(item => item.textContent).join(' / ');
});
