document.getElementById('read-tree').addEventListener('click', () => {
  const sample = document.getElementById('sample');
  const ids = Array.from(sample.children, child => child.id);
  document.getElementById('tree-reading').textContent = sample.id + ' / ' + ids.join(' · ');
});
