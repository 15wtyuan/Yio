import { ready } from '/yio-preview/lib/boot.js';
import { fillList } from '/yio-preview/lib/fill.js';

ready.then(() => {
  document.querySelectorAll('[role="list"][data-fill]').forEach((list) => {
    const count = parseInt(list.getAttribute('data-fill'), 10) || 8;
    fillList(list, count);
  });
  // 每三行使用另一套模板，与游戏的行模板选择规则一致。
  const mt = document.querySelector('[role="list"][data-fill-mt]');
  if (mt) {
    const count = parseInt(mt.getAttribute('data-fill-mt'), 10) || 12;
    const tplNormal = mt.querySelector('template#row-tpl');
    const tplAccent = mt.querySelector('template#row-tpl-accent');
    for (let i = 0; i < count; i++) {
      const tpl = (i % 3 === 2) ? tplAccent : tplNormal;
      const node = tpl.content.cloneNode(true);
      const spans = node.querySelectorAll('span');
      if (spans.length >= 2) {
        spans[0].textContent = '#' + String(i).padStart(2, '0');
        spans[1].textContent = (i % 3 === 2) ? '强调行' : '普通行';
      }
      mt.appendChild(node);
    }
  }
});
