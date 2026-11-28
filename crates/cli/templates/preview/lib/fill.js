import { expandComponentsNow } from './expand.js';

export function fillList(list, count, decorate) {
  const tpl = list.querySelector('template');
  if (!tpl) return;
  const existing = [...list.children].filter(row => row.matches('li, [role="listitem"]')).length;
  for (let i = existing; i < count; i++) {
    const node = tpl.content.cloneNode(true);
    if (decorate) decorate(i, node);
    list.appendChild(node);
  }
  // 新克隆的行可能含有组件，需要再次展开。
  expandComponentsNow();
}

export function pageDir() {
  return location.href.substring(0, location.href.lastIndexOf('/') + 1);
}
