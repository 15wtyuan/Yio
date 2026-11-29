const search = document.getElementById('search');
const entries = Array.from(document.querySelectorAll('.entry'), row => {
  const id = row.id.slice(5);
  return { row, group:id[0], terms:document.getElementById('terms-'+id).textContent.toLowerCase() };
});
const filters = document.querySelectorAll('.filter');
let group = 'all';
function refresh() {
  let count = 0;
  const groups = new Set();
  const word = search.value.trim().toLowerCase();
  for (const entry of entries) {
    const show = (group === 'all' || group === entry.group) && entry.terms.includes(word);
    entry.row.style.display = show ? 'flex' : 'none';
    if (show) { count++; groups.add(entry.group); }
  }
  for (const node of document.querySelectorAll('.family'))
    node.style.display = groups.has(node.id.slice(7)) ? 'flex' : 'none';
  for (const tab of filters)
    tab.classList.toggle('chosen', tab.id === 'group-'+group);
  document.getElementById('matches').textContent = count ? count+' 项' : '无匹配标本';
}
for (const tab of filters)
  tab.addEventListener('click', () => { group = tab.id.slice(6); refresh(); });
search.addEventListener('input', refresh);
refresh();
