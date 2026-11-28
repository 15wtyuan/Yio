document.getElementById('inspect-input').addEventListener('click', () => {
  const length = document.getElementById('limited').value.length;
  const breaks = document.getElementById('sample').value.split('\n').length - 1;
  const locked = document.getElementById('locked').value;
  document.getElementById('input-reading').textContent =
    '单行长度 ' + length + '　手动换行 ' + breaks + '　只读值 ' + locked;
});
