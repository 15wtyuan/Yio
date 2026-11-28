const search = document.getElementById('search');
const marks = JSON.parse(sessionStorage.getItem('yio-museum-marks') || '{}');
const entries = Array.from(document.querySelectorAll('.entry'), row => {
  const id = row.id.slice(5);
  return { row, id, terms:document.getElementById('terms-'+id).textContent.toLowerCase(),
    mark:document.getElementById('mark-'+id) };
});
const names = { pending:'待验', difference:'有差异', pass:'通过' };
let group = 'all', status = 'all';
function refresh() {
  let count = 0;
  const groups = new Set();
  const word = search.value.trim().toLowerCase();
  for (const entry of entries) {
    const state = marks[entry.id] || 'pending';
    const show = (group === 'all' || group === entry.id[0]) && (status === 'all' || state === status)
      && entry.terms.includes(word);
    entry.row.style.display = show ? 'flex' : 'none';
    entry.mark.textContent = names[state];
    if (show) { count++; groups.add(entry.id[0]); }
  }
  for (const node of document.querySelectorAll('.family'))
    node.style.display = groups.has(node.id.slice(7)) ? 'flex' : 'none';
  for (const tab of document.querySelectorAll('.filter,.review'))
    tab.classList.toggle('chosen', tab.id === 'group-'+group || tab.id === 'status-'+status);
  document.getElementById('matches').textContent = count ? count+' 项' : '无匹配标本';
}
for (const tab of document.querySelectorAll('.filter'))
  tab.addEventListener('click', () => { group = tab.id.slice(6); refresh(); });
for (const tab of document.querySelectorAll('button[id^="status-"]'))
  tab.addEventListener('click', () => { status = tab.id.slice(7); refresh(); });
const last = sessionStorage.getItem('yio-museum-last');
if (entries.some(e => e.id === last)) {
  document.getElementById('last-name').textContent = '刚查看 '+last;
  for (const key of Object.keys(names))
    document.getElementById('mark-'+key).addEventListener('click', () => {
      marks[last] = key;
      sessionStorage.setItem('yio-museum-marks', JSON.stringify(marks));
      refresh();
    });
} else document.getElementById('last-review').style.display = 'none';
search.addEventListener('input', refresh);
refresh();
