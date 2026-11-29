function expandComponents(reg) {
  const tags = Object.keys(reg).map(name => CSS.escape(name)).join(',');
  if (!tags) return;
  expandComponentTree(reg, tags, document);
  new MutationObserver(changes => {
    for (const change of changes) for (const node of change.addedNodes) {
      if (node.nodeType === 1 && node.isConnected) expandComponentTree(reg, tags, node);
    }
  }).observe(document.body, {subtree:true, childList:true});
}

function expandComponentTree(reg, tags, scope) {
  let passes = 0;
  while (passes++ < 16) {
    const hosts = Array.from(scope.querySelectorAll(tags)).filter(el => !el.hasAttribute('data-yio-expanded'));
    if (scope.matches?.(tags) && !scope.hasAttribute('data-yio-expanded')) hosts.unshift(scope);
    if (!hosts.length) return;
    for (const host of hosts) {
      host.setAttribute('data-yio-expanded', '');
      const name = host.tagName.toLowerCase();
      const def = reg[name];
      const doc = new DOMParser().parseFromString(def.src, 'text/html');
      // 页面只加载重写过作用域的样式表，直接插入模板的 style 会影响其他组件。
      for (const st of Array.from(doc.querySelectorAll('style, link[rel~=stylesheet]'))) st.remove();

      // 模板资源相对组件文件解析。
      const compBase = new URL(def.url, document.baseURI);
      for (const el of Array.from(doc.querySelectorAll('[src],[href]'))) {
        const attr = el.hasAttribute('src') ? 'src' : 'href';
        el.setAttribute(attr, new URL(el.getAttribute(attr), compBase).href);
      }
      const root = doc.body.firstElementChild;
      if (!root) continue;
      root.setAttribute('data-yio-comp', name);
      const assign = {};
      const defaults = [];
      for (const ch of Array.from(host.childNodes)) {
        if (ch.nodeType === 3) {
          if (ch.textContent.trim()) defaults.push(ch);
          continue;
        }
        if (ch.nodeType !== 1) continue;
        const sn = ch.getAttribute && ch.getAttribute('slot');
        if (sn) (assign[sn] = assign[sn] || []).push(ch);
        else defaults.push(ch);
      }
      const imported = document.importNode(root, true);
      projectSlots(imported, assign, defaults);
      host.appendChild(imported);
      bindHostState(host, imported);
      for (const nodes of Object.values(assign)) {
        for (const n of nodes) {
          if (!n.parentNode) host.appendChild(n);
        }
      }
    }
  }
}

function projectSlots(root, assign, defaults) {
  for (const slot of Array.from(root.querySelectorAll('slot'))) {
    const name = slot.getAttribute('name');
    const kids = name != null ? assign[name] || [] : defaults;
    const parent = slot.parentNode;
    if (!parent) continue;
    if (kids.length) {
      for (const k of kids) parent.insertBefore(k, slot);
    } else {
      for (const c of Array.from(slot.childNodes)) parent.insertBefore(c, slot);
    }
    slot.remove();
  }
}

// 模板根保留自己的类，同时镜像宿主的状态，以匹配重写后的选择器。

function bindHostState(host, root) {
  const originalClasses = new Set(root.classList);
  const originalAttributes = new Map(Array.from(root.attributes, a => [a.name, a.value]));
  const synced = new Set();
  const sync = () => {
    root.className = [...new Set([...originalClasses, ...host.classList])].join(' ');
    for (const attr of synced) {
      if (!host.hasAttribute(attr)) {
        if (originalAttributes.has(attr)) root.setAttribute(attr, originalAttributes.get(attr));
        else root.removeAttribute(attr);
      }
    }
    synced.clear();
    for (const attr of host.attributes) {
      if (/^(data|aria)-/.test(attr.name) && !attr.name.startsWith('data-yio-')) {
        root.setAttribute(attr.name, attr.value);
        synced.add(attr.name);
      }
    }
  };
  sync();
  new MutationObserver(sync).observe(host, { attributes: true });
}
