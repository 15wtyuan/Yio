const find = id => document.getElementById(id);
const rack = find('rack');
const a = find('A');
let count = 0;
function readOrder() {
  find('order').textContent = Array.from(rack.children, child => child.id).join(' · ');
}
a.addEventListener('click', () => { find('clicks').textContent = 'A 点击 ' + ++count; });
find('rotate').addEventListener('click', () => { rack.prepend(rack.lastElementChild); readOrder(); });
find('swap').addEventListener('click', () => {
  const first = rack.firstElementChild;
  rack.prepend(rack.lastElementChild);
  rack.append(first);
  readOrder();
});
find('park').addEventListener('click', () => {
  if (a.parentElement === rack) a.remove();
  else rack.insertBefore(a, rack.children[1]);
  readOrder();
});
