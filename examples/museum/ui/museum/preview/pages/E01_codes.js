const cards = [...document.querySelectorAll('.diagnostic')];
const position = document.getElementById('position');
const query = document.getElementById('diagnostic-query');
let matches = cards, index = 0, shown = cards[0];
function show() {
  shown?.classList.remove('shown');
  shown = matches[index];
  shown?.classList.add('shown');
  position.textContent = shown ? (index+1) + ' / ' + matches.length + ' · ' + shown.id.slice(5) : '没有匹配的诊断码';
}
function move(delta) {
  if (!matches.length) return;
  index = (index + delta + matches.length) % matches.length;
  show();
}
query.addEventListener('input', () => {
  const pattern = query.value.toLowerCase().trim();
  matches = cards.filter(card => card.id.slice(5).toLowerCase().includes(pattern));
  index = 0;
  show();
});
document.getElementById('previous-code').addEventListener('click', () => move(-1));
document.getElementById('next-code').addEventListener('click', () => move(1));
show();
