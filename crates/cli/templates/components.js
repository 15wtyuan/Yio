function expandComponents(reg) {
  let passes = 0;
  while (passes++ < 16) {
    const hosts = Array.from(document.querySelectorAll('*')).filter((el) => {
      const name = el.tagName.toLowerCase();
      return name.indexOf('-') >= 0 && reg[name] && !el.hasAttribute('data-yio-expanded');
    });
    if (!hosts.length) return;
    for (const host of hosts) {
      host.setAttribute('data-yio-expanded', '');
      const name = host.tagName.toLowerCase();
      const def = reg[name];
      const doc = new DOMParser().parseFromString(def.src, 'text/html');
      // <style> 只负责登记作用域样式表（server 改写版），节点本身不进页面——
      // 原样 import 会全局裸生效。
      for (const st of Array.from(doc.querySelectorAll('style, link[rel~=stylesheet]'))) st.remove();

      // 模板内相对 URL（src/href）按组件文件位置（server 给的 rel）解析成绝对
      // URL——镜像打包器的 html_rel 归一。不重写则按页面位置解析，fallback 图 404。
      const compBase = new URL(def.url, document.baseURI);
      for (const el of Array.from(doc.querySelectorAll('[src],[href]'))) {
        const attr = el.hasAttribute('src') ? 'src' : 'href';
        el.setAttribute(attr, new URL(el.getAttribute(attr), compBase).href);
      }
      const root = doc.body.firstElementChild;
      if (!root) continue;
      root.setAttribute('data-yio-comp', name);
      // Slot 分配自宿主 light children（slot 属性；纯空白文本丢弃）。投射是节点
      // 移动（insertBefore）——监听器/状态保留。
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
      // 初始快照先镜像一次：宿主**静态** class（HTML 里写死的 `class="sub"` 一类）
      // 不随任何 mutation 到来——core 侧 `stat-text.sub …` 链静态即命中，漏初始
      // 镜像会让这类规则在预览里静默死（#96 取证发现的残留缺口）。之后由
      // MutationObserver 跟踪运行时变更。
      bindHostState(host, imported);
      // 悬空投影（打包期会报错）：重新挂回宿主，退化预览里仍可测量。
      for (const nodes of Object.values(assign)) {
        for (const n of nodes) {
          if (!n.parentNode) host.appendChild(n);
        }
      }
    }
  }
}

// 把 root 下的 <slot> 替换为分到的 light children（无分配时回落 slot 的 fallback
// 子女）。assign: {name: [nodes]}，defaults: [nodes]。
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

// ---- 宿主状态镜像 ----
//
// 组件惯用「宿主标签开头」的规则寻址自身态（`skill-slot.is-press .slot`）——core
// 里这条匹配 host 节点（标签保留、状态类挂 host）再下探。预览没有 :host 伪类，
// 改写选择器后由模板根承接：把 host 的 class 与 data-*/aria-* 属性镜像到根
// （data-yio-comp 载体），使改写后的规则与 core 判定一致（Tripawd 狗粮实证：
// 无镜像时整套状态样式在预览里静默全坏）。
//
// 合并而非覆盖：根自身的类保留在前（组件样式链可能锚根自身类），host 类追加在后；
// 同名冲突时 CSS 以样式表语义裁决，属可接受近似。host 永远是真源——镜像只读，
// 不回写。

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
