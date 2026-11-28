const rail = document.getElementById('rail');
const cards = Array.from(rail.querySelectorAll('.panel'));
const offset = document.getElementById('snap-offset');
const currentPage = document.getElementById('snap-page');
const events = document.getElementById('snap-events');
let settled = -1, changes = 0;
rail.addEventListener('scroll', () => {
  offset.textContent = Math.round(rail.scrollLeft) + ' px';
});
function snapOffsets() {
  const left = rail.getBoundingClientRect().left;
  return cards.map(card => {
    const rect = card.getBoundingClientRect();
    const alignment = getComputedStyle(card).scrollSnapAlign;
    const free = rail.clientWidth - rect.width;
    return rect.left - left + rail.scrollLeft -
           (alignment === 'center' ? free/2 : alignment === 'end' ? free : 0);
  });
}
function reportPage() {
  const targets = snapOffsets();
  const page = targets.reduce((best, value, index) =>
    Math.abs(value-rail.scrollLeft) < Math.abs(targets[best]-rail.scrollLeft) ? index : best, 0);
  if (page === settled) return;
  settled = page;
  currentPage.textContent = `第 ${page+1} / ${cards.length} 页`;
  events.textContent = `结算 ${++changes} 次`;
}
rail.addEventListener('scrollend', reportPage);
requestAnimationFrame(reportPage);
function go(index, behavior) {
  const page = Math.min(index, cards.length-1);
  rail.scrollTo({left: snapOffsets()[page], behavior});
}
document.getElementById('first-page').addEventListener('click', () => go(0, 'instant'));
document.getElementById('next-page').addEventListener('click', () => go(settled+1, 'smooth'));
document.getElementById('calibrate').addEventListener('click', () => {
  go(0, 'instant');
  rail.classList.toggle('calibrated');
});
