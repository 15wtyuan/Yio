const tree = document.getElementById('branches');
const branches = [...tree.querySelectorAll('[role="treeitem"]')].filter(
  item => [...item.children].some(child => child.getAttribute('role') === 'treeitem'));
function read() {
  const selected = tree.querySelector('[aria-selected="true"]');
  const open = branches.filter(item => item.getAttribute('aria-expanded') === 'true').length;
  document.getElementById('tree-reading').textContent =
    '展开 ' + open + ' / ' + branches.length + '　选中 ' + selected.id + ' · ' + selected.getAttribute('aria-level') + ' 层';
}
for (const branch of branches) branch.addEventListener('toggle', () => {
  document.getElementById('tree-event').textContent = branch.id + ' · ' + branch.getAttribute('aria-level') +
    ' 层 · ' + (branch.getAttribute('aria-expanded') === 'true' ? '展开' : '收起');
  read();
});
tree.addEventListener('change', read);
for (const [id, open] of [['expand-all', true], ['collapse-all', false]])
  document.getElementById(id).addEventListener('click', () => {
    for (const branch of branches) branch.setAttribute('aria-expanded', String(open));
    read();
  });
read();
