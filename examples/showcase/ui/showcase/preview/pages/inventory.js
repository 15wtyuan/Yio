import { ready } from '/yio-preview/lib/boot.js';
import { fillList } from '/yio-preview/lib/fill.js';

const icons = ['item-potion', 'item-chest', 'item-gem', 'item-scroll', 'item-staff', 'item-wand'];
const names = ['治疗药水', '精铁宝箱', '潮汐宝石', '航海卷轴', '守望法杖', '月影魔杖'];
await ready;
const list = document.querySelector('#inv-list');
fillList(list, 120, (i, fragment) => {
  const row = fragment.querySelector('[role=listitem]');
  const src = '../res/icons/' + icons[i % icons.length] + '.png';
  row.querySelector('img').src = src;
  row.querySelector('.item-badge').textContent = 'x' + (i * 13 % 99 + 1);
  row.querySelector('[role=progressbar]').setAttribute('aria-valuenow', i * 7 % 100);
  row.querySelector('[data-slot=fill]').style.width = i * 7 % 100 + '%';
  row.classList.toggle('selected', i === 1);
  row.addEventListener('click', () => {
    list.querySelector('.selected')?.classList.remove('selected');
    row.classList.add('selected');
    document.querySelector('#inv-icon').src = src;
    document.querySelector('#inv-name').textContent = names[i % names.length];
  });
});
