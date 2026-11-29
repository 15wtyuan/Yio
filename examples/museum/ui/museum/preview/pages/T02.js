document.getElementById('read-name').addEventListener('click', () => {
  const names = ['long-cn', 'long-en'].map(id => document.getElementById(id).textContent);
  document.getElementById('detail').textContent = names.join(' / ');
});
