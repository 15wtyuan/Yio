const byId = id => document.getElementById(id);
const line = byId('mask'), memo = byId('memo'), modes = ['none', 'disc', 'circle', 'square'];
let mode = 0, changes = 0, submits = 0;
function showLine() {
  byId('line-reading').textContent = modes[mode] + '　原文 ' + line.value + '　变化 ' + changes + '　提交 ' + submits;
}
line.addEventListener('input', () => { changes++; showLine(); });
line.addEventListener('keydown', event => {
  if (event.key !== 'Enter' || event.isComposing) return;
  submits++;
  byId('last-submit').textContent = '已提交 ' + line.value;
  showLine();
});
memo.addEventListener('input', () => {
  byId('memo-reading').textContent = '多行长度 ' + memo.value.length + '　换行 ' + (memo.value.split('\n').length - 1);
});
byId('change-mask').addEventListener('click', () => {
  line.classList.remove(modes[mode]);
  mode = (mode + 1) % modes.length;
  line.classList.add(modes[mode]);
  showLine();
});
byId('select-middle').addEventListener('click', () => {
  line.focus();
  const chars = Array.from(line.value);
  line.setSelectionRange(chars.slice(0, 1).join('').length, chars.slice(0, 3).join('').length);
});
byId('restore-line').addEventListener('click', () => {
  if (line.value !== '12345678') {
    line.value = '12345678';
    line.dispatchEvent(new Event('input', {bubbles:true}));
  }
  line.focus(); line.setSelectionRange(8, 8);
});
byId('inspect-editors').addEventListener('click', () => {
  byId('locks-reading').textContent = ['readonly-note', 'disabled-note', 'disabled-line'].map(id => byId(id).value).join(' / ');
});
