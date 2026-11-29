const mountedControls = new WeakSet();

function controlsIn(root, selector) {
  const descendants = [...root.querySelectorAll(selector)];
  if (root.matches?.(selector)) descendants.unshift(root);
  return descendants;
}

function mountOnce(node) {
  if (mountedControls.has(node)) return false;
  mountedControls.add(node);
  return true;
}

function wireSliders(root = document) {
  controlsIn(root, '[role="slider"]').forEach((slider) => {
    if (!slider.querySelector('[data-slot="thumb"]') || !mountOnce(slider)) return;

    const number = (name, fallback) => {
      const raw = slider.getAttribute(name);
      return raw?.trim() && Number.isFinite(Number(raw)) ? Number(raw) : fallback;
    };
    const read = () => {
      const min = number('aria-valuemin', 0), max = Math.max(min, number('aria-valuemax', 100));
      const val = Math.max(min, Math.min(max, number('aria-valuenow', 0)));
      return {min, max, val, step: number('data-step', 1)};
    };
    const render = () => {
      const fill = slider.querySelector('[data-slot="fill"]');
      const thumb = slider.querySelector('[data-slot="thumb"]');
      const s = read();
      if (slider.getAttribute('aria-valuenow') !== String(s.val)) slider.setAttribute('aria-valuenow', String(s.val));
      const pct = s.max > s.min ? (s.val - s.min) / (s.max - s.min) : 0;
      if (fill) fill.style.width = pct * 100 + '%';
      if (thumb) {
        const sw = slider.clientWidth || 0;
        const tw = thumb.clientWidth || thumb.offsetWidth || 0;
        thumb.style.position = 'absolute';
        thumb.style.top = '50%';
        thumb.style.transform = 'translateY(-50%)';
        thumb.style.left = Math.max(sw - tw, 0) * pct + 'px';
      }
    };
    const setValue = val => {
      const s = read();
      val = Math.max(s.min, Math.min(s.max, val));
      if (val === s.val) return false;
      slider.setAttribute('aria-valuenow', String(val));
      render();
      slider.dispatchEvent(new Event('input', { bubbles:true }));
      return true;
    };
    const setValueFromX = clientX => {
      const rect = slider.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / (rect.width || 1)));
      const s = read();
      const raw = s.min + ratio * (s.max - s.min);
      setValue(s.step > 0 ? s.min + Math.round((raw - s.min) / s.step) * s.step : raw);
    };
    slider.style.touchAction = 'none';
    if (!slider.hasAttribute('tabindex')) slider.tabIndex = 0;
    slider.addEventListener('keydown', event => {
      const s = read(), amount = s.step > 0 ? s.step : 1;
      const values = {ArrowRight:s.val+amount, ArrowUp:s.val+amount, ArrowLeft:s.val-amount,
        ArrowDown:s.val-amount, Home:s.min, End:s.max};
      if (!(event.key in values)) return;
      event.preventDefault();
      if (setValue(values[event.key])) slider.dispatchEvent(new Event('change', {bubbles:true}));
    });
    new ResizeObserver(render).observe(slider);
    new MutationObserver(render).observe(slider,
      {subtree:true,childList:true,attributes:true,attributeFilter:['aria-valuemin','aria-valuemax','aria-valuenow','data-step']});

    let dragging = false;
    slider.addEventListener('pointerdown', (e) => {
      dragging = true;
      slider.focus();
      slider.setPointerCapture(e.pointerId);
      setValueFromX(e.clientX);
      e.preventDefault();
    });
    slider.addEventListener('pointermove', (e) => {
      if (dragging) setValueFromX(e.clientX);
    });
    slider.addEventListener('pointercancel', () => { dragging = false; });
    slider.addEventListener('pointerup', (e) => {
      if (!dragging) return;
      dragging = false;
      slider.dispatchEvent(new Event('change', {bubbles:true}));
      try {
        slider.releasePointerCapture(e.pointerId);
      } catch (_) { /* Pointer capture may have ended before pointerup. */ }
    });
    render();
  });
}

let radioChanges;
function wireSwitchesAndRadios(root = document) {
  const group = radio => [...document.querySelectorAll('[role="radio"]')]
    .filter(other => (other.dataset.name || '') === (radio.dataset.name || ''));
  if (!radioChanges) {
    radioChanges = new MutationObserver(records => {
      for (const { target } of records.reverse()) {
        if (target.getAttribute('role') !== 'radio' || target.getAttribute('aria-checked') !== 'true') continue;
        for (const other of group(target)) {
          if (other !== target && other.getAttribute('aria-checked') === 'true') other.setAttribute('aria-checked', 'false');
        }
      }
    });
    radioChanges.observe(document.documentElement, {subtree:true, attributes:true, attributeFilter:['aria-checked']});
  }
  for (const control of controlsIn(root, '[role="switch"],[role="radio"]')) {
    if (!mountOnce(control)) continue;
    const isRadio = control.getAttribute('role') === 'radio';
    if (!control.hasAttribute('tabindex')) control.tabIndex = 0;
    const activate = () => {
      const checked = control.getAttribute('aria-checked') === 'true';
      if (isRadio && checked) return;
      if (isRadio) {
        for (const other of group(control)) other.setAttribute('aria-checked', String(other === control));
      } else {
        control.setAttribute('aria-checked', String(!checked));
      }
      control.dispatchEvent(new Event('change', {bubbles:true}));
    };
    let spacePressed = false;
    control.addEventListener('click', () => { control.focus(); activate(); });
    control.addEventListener('blur', () => { spacePressed = false; });
    control.addEventListener('keydown', event => {
      if (event.key === ' ') {
        event.preventDefault();
        spacePressed = true;
        return;
      }
      if (!isRadio || !['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(event.key)) return;
      event.preventDefault();
      const enabled = group(control).filter(other =>
        !other.closest('[aria-disabled="true"],[disabled]') && other.getClientRects().length);
      const offset = ['ArrowLeft','ArrowUp'].includes(event.key) ? -1 : 1;
      const next = enabled[(enabled.indexOf(control) + offset + enabled.length) % enabled.length];
      next?.click();
    });
    control.addEventListener('keyup', event => {
      if (event.key === ' ' && spacePressed) {
        event.preventDefault();
        spacePressed = false;
        activate();
      }
    });
  }
}

function wireComboboxes(root = document) {
  for (const cb of controlsIn(root, '[role="combobox"]')) {
    const listbox = () => cb.querySelector('[role="listbox"]');
    if (!listbox() || !mountOnce(cb)) continue;
    const items = () => [...(listbox()?.children || [])].filter(child => child.getAttribute('role') === 'option');
    const disabled = option => !!option.closest('[aria-disabled="true"],[disabled]');
    let selected = Math.max(0, items().findIndex(option => option.getAttribute('aria-selected') === 'true'));
    let saved = null;
    if (!cb.hasAttribute('tabindex')) cb.tabIndex = 0;

    function render() {
      const list = listbox(), options = items(), value = cb.querySelector('[data-slot="value"]');
      if (!list) return;
      const expanded = saved !== null;
      cb.setAttribute('aria-expanded', String(expanded));
      list.style.display = expanded ? 'block' : 'none';
      for (const [index, option] of options.entries()) option.setAttribute('aria-selected', String(index === selected));
      const text = options[selected]?.textContent ?? '';
      if (value && value.textContent !== text) {
        const walker = document.createTreeWalker(value, NodeFilter.SHOW_TEXT);
        const leaves = [];
        while (walker.nextNode()) leaves.push(walker.currentNode);
        if (!leaves.length) value.append(document.createTextNode(text));
        else {
          const target = leaves.find(node => node.data.trim()) || leaves[0];
          for (const leaf of leaves) leaf.data = leaf === target ? text : '';
        }
      }
      if (expanded && options[selected]?.id) cb.setAttribute('aria-activedescendant', options[selected].id);
      else cb.removeAttribute('aria-activedescendant');
    }
    const outside = event => { if (!cb.contains(event.target)) close(false); };
    function open() {
      cb.focus();
      saved = selected;
      document.addEventListener('pointerdown', outside);
      render();
    }
    function close(commit) {
      if (saved === null) return;
      document.removeEventListener('pointerdown', outside);
      const changed = commit && saved !== selected;
      if (!commit) selected = saved;
      saved = null;
      render();
      if (changed) cb.dispatchEvent(new Event('change', {bubbles:true}));
    }
    cb.addEventListener('click', event => {
      const options = items();
      const option = event.target.closest('[role="option"]');
      if (option && options.includes(option)) {
        if (!disabled(option)) { selected = options.indexOf(option); close(true); }
      } else if (!listbox()?.contains(event.target)) {
        if (saved === null) open();
        else close(false);
      }
    });
    cb.addEventListener('keydown', event => {
      const key = event.key;
      if (!['ArrowDown','ArrowUp','Enter',' ','Escape'].includes(key)) return;
      if (key === 'Escape' && saved === null) return;
      event.preventDefault();
      if (saved === null) open();
      else if (key === 'Escape') close(false);
      else if (key === 'Enter' || key === ' ') close(true);
      else {
        const options = items();
        const step = key === 'ArrowDown' ? 1 : -1;
        for (let index = selected + step; index >= 0 && index < options.length; index += step) {
          if (!disabled(options[index])) { selected = index; render(); break; }
        }
      }
    });
    cb.addEventListener('focusout', event => { if (!cb.contains(event.relatedTarget)) close(false); });
    new MutationObserver(render).observe(cb, {subtree:true, childList:true});
    render();
  }
}

function decimalPlaces(value) {
  const [mantissa, exponent = '0'] = String(value).split('e');
  return Math.max(0, (mantissa.split('.')[1]?.length ?? 0) - Number(exponent));
}

function snapToStep(value, step, origin) {
  const scale = 10 ** Math.min(100, Math.max(decimalPlaces(step), decimalPlaces(origin)));
  const unit = Math.round(step * scale), base = Math.round(origin * scale);
  const scaled = value * scale;
  const offset = ((scaled % unit - base % unit) % unit + unit) % unit;
  const delta = offset > unit / 2 || (offset === unit / 2 && scaled >= base) ? unit - offset : -offset;
  return Math.round(scaled + delta) / scale;
}

function wireSpinbuttons(root = document) {
  for (const field of controlsIn(root, '[role="spinbutton"]')) {
    if (!mountOnce(field)) continue;
    const value = () => field.getAttribute('aria-valuenow') ?? '';
    const readonly = () => field.getAttribute('aria-readonly') === 'true';
    const constrain = raw => {
      const lower = Number(field.getAttribute('aria-valuemin') ?? -Infinity);
      const upper = Number(field.getAttribute('aria-valuemax') ?? Infinity);
      const lo = Math.min(lower, upper), hi = Math.max(lower, upper);
      const step = Number(field.getAttribute('data-step'));
      const bounded = Math.max(lo, Math.min(hi, raw));
      const snapped = step > 0 ? snapToStep(bounded, step, Number.isFinite(lo) ? lo : 0) : bounded;
      return Math.max(lo, Math.min(hi, snapped));
    };
    const sync = (changes = []) => {
      if (changes.some(change => ['aria-valuemin', 'aria-valuemax'].includes(change.attributeName))) {
        const text = value(), raw = Number(text);
        if (text.trim() && Number.isFinite(raw) && raw !== constrain(raw)) {
          field.setAttribute('aria-valuenow', String(constrain(raw)));
        }
      }
      field.contentEditable = readonly() ? 'false' : 'plaintext-only';
      if (field.textContent !== value()) field.textContent = value();
    };
    if (!field.hasAttribute('tabindex')) field.tabIndex = 0;
    sync();
    new MutationObserver(sync).observe(field, {attributes:true, attributeFilter:['aria-valuenow','aria-readonly','aria-valuemin','aria-valuemax']});

    const accept = (text, retained) => {
      const limit = field.getAttribute('data-maxlength');
      const digits = text.replace(/[^0-9eE.\-]/g, '');
      return limit !== null && /^\+?\d+$/.test(limit)
        ? digits.slice(0, Math.max(0, Number(limit) - retained)) : digits;
    };
    field.addEventListener('beforeinput', event => {
      if (readonly() || event.inputType === 'insertParagraph' || event.inputType === 'insertLineBreak') {
        event.preventDefault();
        return;
      }
      if (event.isComposing || !event.cancelable || !event.inputType.startsWith('insert')) return;
      const text = event.data ?? event.dataTransfer?.getData('text/plain');
      if (text == null) return;
      const accepted = accept(text, value().length - window.getSelection().toString().length);
      if (accepted === text) return;
      event.preventDefault();
      // Let Chromium record the filtered replacement in the editor's native undo history.
      if (accepted) document.execCommand('insertText', false, accepted);
    });
    const changed = () => {
      const previous = value(), current = field.textContent;
      let start = 0, suffix = 0;
      while (start < previous.length && start < current.length && previous[start] === current[start]) start++;
      while (suffix < previous.length - start && suffix < current.length - start
             && previous[previous.length - 1 - suffix] === current[current.length - 1 - suffix]) suffix++;
      const inserted = current.slice(start, current.length - suffix);
      const replacement = accept(inserted, start + suffix);
      const next = readonly() || (inserted && !replacement) ? previous
        : previous.slice(0, start) + replacement + previous.slice(previous.length - suffix);
      // Empty contenteditable fields may contain a browser-generated br that obscures the placeholder.
      if (next !== current || (!next && field.firstChild)) field.textContent = next;
      if (next === previous) return false;
      field.setAttribute('aria-valuenow', next);
      return true;
    };
    field.addEventListener('input', event => {
      if (event instanceof InputEvent && (event.isComposing || !changed())) event.stopImmediatePropagation();
    }, true);
    field.addEventListener('compositionend', () => {
      if (changed()) field.dispatchEvent(new Event('input', {bubbles:true}));
    });
    field.addEventListener('keydown', event => {
      if (event.isComposing) return;
      if (event.key === 'Enter') { event.preventDefault(); return; }
      if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
      event.preventDefault();
      if (readonly()) return;
      const step = Number(field.getAttribute('data-step'));
      const amount = step > 0 ? step : 1;
      const next = constrain((Number(value()) || 0) + (event.key === 'ArrowUp' ? amount : -amount));
      const text = String(next);
      if (text === value()) return;
      field.setAttribute('aria-valuenow', text);
      field.textContent = text;
      window.getSelection().collapse(field.firstChild, text.length);
      field.dispatchEvent(new Event('input', {bubbles:true}));
    });
  }
}

function tabScope(node) {
  return node.closest('[data-yio-comp]') || document;
}

function wireTabs(root = document) {
  for (const list of controlsIn(root, '[role=tablist]')) {
    if (!mountOnce(list)) continue;
    const tabs = () => [...list.children].filter(tab => tab.getAttribute('role') === 'tab');
    const select = active => {
      const scope = tabScope(list);
      for (const tab of tabs()) {
        const selected = tab === active;
        tab.setAttribute('aria-selected', String(selected));
        tab.tabIndex = selected ? 0 : -1;
        const id = tab.getAttribute('aria-controls');
        const panel = [...scope.querySelectorAll('[id]')].find(node => node.id === id && tabScope(node) === scope);
        if (panel) panel.toggleAttribute('data-yio-tab-inactive', !selected);
      }
    };
    const initial = () => {
      const all = tabs();
      select(all.find(tab => tab.getAttribute('aria-selected') === 'true') || all[0]);
    };
    const targetTab = event => {
      const tab = event.target.closest('[role=tab]');
      return tab?.parentElement === list ? tab : null;
    };
    list.addEventListener('click', event => {
      const tab = targetTab(event);
      if (tab) select(tab);
    });
    list.addEventListener('keydown', event => {
      const tab = targetTab(event);
      if (!tab) return;
      const flex = getComputedStyle(list).flexDirection;
      const [previous, following] = flex.startsWith('column')
        ? ['ArrowUp','ArrowDown'] : ['ArrowLeft','ArrowRight'];
      const sign = flex.endsWith('reverse') ? -1 : 1;
      const enabled = tabs().filter(t => t.getClientRects().length && !t.matches('[disabled],[aria-disabled=true]'));
      const index = enabled.indexOf(tab);
      if (!['Home','End',previous,following].includes(event.key) || index < 0) return;
      const next = event.key === 'Home' ? enabled[0] : event.key === 'End' ? enabled.at(-1)
        : (enabled[index + (event.key === following ? sign : -sign)] || tab);
      event.preventDefault();
      next.focus();
      if (list.dataset.activation !== 'manual') select(next);
    });
    initial();
    new MutationObserver(initial).observe(list, {childList:true});
  }
  // A component may append its linked panels after its tab list.
  for (const panel of controlsIn(root, '[role=tabpanel][id]')) {
    const scope = tabScope(panel);
    const tab = [...scope.querySelectorAll('[role=tab][aria-controls]')].find(node =>
      tabScope(node) === scope && node.getAttribute('aria-controls') === panel.id);
    if (tab?.hasAttribute('aria-selected')) {
      panel.toggleAttribute('data-yio-tab-inactive', tab.getAttribute('aria-selected') !== 'true');
    }
  }
}

function wireTrees(root = document) {
  const isItem = (el) => el && el.getAttribute('role') === 'treeitem';
  const directItems = (el) => Array.from(el.children).filter(isItem);
  const itemsInOrder = (root) => {
    const out = [];
    const walk = (el) => {
      for (const c of el.children) {
        if (isItem(c)) { out.push(c); walk(c); }
        else walk(c);
      }
    };
    walk(root);
    return out;
  };
  const branchOf = (item) => directItems(item).length > 0;
  const setExpanded = (item, expanded, notify = true) => {
    item.setAttribute('aria-expanded', expanded ? 'true' : 'false');
    if (notify) item.dispatchEvent(new Event('toggle'));
  };
  const select = (item) => {
    const tree = item.closest('[role="tree"]');
    if (!tree) return;
    const changed = item.getAttribute('aria-selected') !== 'true';
    itemsInOrder(tree).forEach((i) => i.setAttribute('aria-selected', 'false'));
    item.setAttribute('aria-selected', 'true');
    if (changed) tree.dispatchEvent(new Event('change', { bubbles:true }));
  };
  controlsIn(root, '[role="tree"]').forEach((tree) => {
    if (!mountOnce(tree)) return;
    const items = itemsInOrder(tree);
    const stampLevel = (el, level) => {
      for (const c of el.children) {
        if (isItem(c)) { c.setAttribute('aria-level', String(level)); stampLevel(c, level + 1); }
        else stampLevel(c, level);
      }
    };
    stampLevel(tree, 1);
    const initial = tree.querySelector('[role="treeitem"][aria-selected="true"]') || items[0];
    if (initial) select(initial);
  });
  controlsIn(root, '[role="treeitem"]').forEach((item) => {
    if (!mountOnce(item)) return;
    if (!item.hasAttribute('tabindex')) item.tabIndex = 0;
    if (branchOf(item)) setExpanded(item, item.getAttribute('aria-expanded') === 'true', false);
    item.addEventListener('click', (e) => {
      e.stopPropagation();
      select(item);
      if (branchOf(item)) setExpanded(item, item.getAttribute('aria-expanded') !== 'true');
    });
    item.addEventListener('keydown', (e) => {
      if (e.target !== item) return;
      const items = itemsInOrder(item.closest('[role="tree"]')).filter(i => i.getClientRects().length);
      const index = items.indexOf(item);
      const expanded = item.getAttribute('aria-expanded') === 'true';
      let next;
      switch (e.key) {
        case 'ArrowUp': next = items[index - 1]; break;
        case 'ArrowDown': next = items[index + 1]; break;
        case 'Home': next = items[0]; break;
        case 'End': next = items.at(-1); break;
        case 'ArrowRight':
          if (expanded) next = directItems(item)[0];
          else if (branchOf(item)) setExpanded(item, true);
          break;
        case 'ArrowLeft':
          if (expanded) setExpanded(item, false);
          else next = item.parentElement.closest('[role="treeitem"]');
          break;
        case 'Enter': case ' ': item.click(); break;
        default: return;
      }
      e.preventDefault();
      e.stopPropagation();
      if (next) { next.focus(); select(next); }
    });
  });
}

let dialogsWired = false;
function wireDialogs() {
  if (dialogsWired) return;
  dialogsWired = true;
  const opened = [];
  const shielded = new Set();
  const installed = new WeakSet();
  const scoped = new WeakSet();
  const heldKeys = new Map();
  const inputs = ['keydown','keyup','click','pointerdown','pointerup','pointermove','wheel','touchstart','touchend'];
  const active = () => opened.findLast(state => state.modal)?.dialog;
  const visible = node => node?.isConnected && !node.hidden && node.getClientRects().length !== 0;
  function focusables(dialog) {
    return [...dialog.querySelectorAll('button, input, textarea, a[href], [tabindex]')]
      .filter(node => node.tabIndex >= 0 && visible(node) && !node.closest('[disabled],[aria-disabled="true"]'))
      .sort((a,b) => (a.tabIndex || Infinity) - (b.tabIndex || Infinity));
  }
  function enterFocus(dialog) {
    const first = focusables(dialog)[0];
    if (first) first.focus();
    else {
      if (!dialog.hasAttribute('tabindex')) dialog.tabIndex = -1;
      dialog.focus();
    }
  }
  function shield() {
    const wanted = new Set();
    for (let child = active(); child?.parentElement && child !== document.body; child = child.parentElement)
      for (const sibling of child.parentElement.children) if (sibling !== child) wanted.add(sibling);
    for (const node of shielded) if (!wanted.has(node)) { node.inert = false; shielded.delete(node); }
    for (const node of wanted) if (!node.inert) { node.inert = true; shielded.add(node); }
  }
  function enter(dialog, opener) {
    const old = opened.findIndex(state => state.dialog === dialog);
    if (old !== -1) opened.splice(old,1);
    opened.push({dialog,opener,modal:dialog.getAttribute('aria-modal') === 'true'});
    shield();
    enterFocus(dialog);
  }
  function leave(dialog) {
    const index = opened.findIndex(state => state.dialog === dialog);
    const [state] = index === -1 ? [] : opened.splice(index,1);
    shield();
    if (visible(state?.opener) && !state.opener.closest('[inert]')) state.opener.focus();
    else if (active()) enterFocus(active());
  }
  function close(dialog) { dialog.hidden = true; leave(dialog); }
  function sync() {
    for (const {dialog} of [...opened].reverse()) if (!visible(dialog)) leave(dialog);
    for (const dialog of document.querySelectorAll('[role="dialog"]')) {
      if (!installed.has(dialog)) {
        installed.add(dialog);
        for (const type of inputs) dialog.addEventListener(type, e => {
          if (scoped.has(e) && dialog.getAttribute('aria-modal') === 'true') e.stopPropagation();
        });
      }
      if (dialog.getAttribute('aria-modal') === 'true' && visible(dialog) && !opened.some(s => s.dialog === dialog))
        enter(dialog, document.activeElement);
    }
    if (active()) shield();
  }
  for (const type of inputs) document.addEventListener(type, e => {
    const dialog = active();
    if (type === 'keyup' && heldKeys.has(e.code)) {
      const origin = heldKeys.get(e.code); heldKeys.delete(e.code);
      if (origin !== dialog) { e.preventDefault(); e.stopImmediatePropagation(); return; }
    }
    if (dialog) {
      if (!dialog.contains(e.target)) { e.preventDefault(); e.stopImmediatePropagation(); return; }
      if (type === 'keydown') {
        heldKeys.set(e.code,dialog);
        if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); close(dialog); return; }
        if (e.key === 'Tab') {
          e.preventDefault(); e.stopImmediatePropagation();
          const options = focusables(dialog);
          const at = options.indexOf(document.activeElement);
          const next = e.shiftKey ? (at <= 0 ? options.length-1 : at-1) : (at+1) % options.length;
          if (options[next]) options[next].focus(); else enterFocus(dialog);
          return;
        }
      }
      scoped.add(e);
    }
    if (type !== 'click') return;
    const control = e.target.closest?.('button');
    if (!control || control.closest('[disabled],[aria-disabled="true"]')) return;
    if (control.hasAttribute('data-open-dialog')) {
      const scope = control.closest('[data-yio-comp]') || document;
      const id = control.getAttribute('data-open-dialog');
      const target = [...scope.querySelectorAll('[role="dialog"][id]')].find(el => el.id === id &&
        (el.closest('[data-yio-comp]') || document) === scope);
      if (target) { target.hidden = false; if (visible(target)) enter(target,control); }
    } else if (control.hasAttribute('data-close-dialog')) {
      const target = control.closest('[role="dialog"]');
      if (target) close(target);
    }
  },{capture:true,passive:false});
  document.addEventListener('focusin', e => { const d = active(); if (d && !d.contains(e.target)) enterFocus(d); },true);
  sync();
  new MutationObserver(sync).observe(document.body,{subtree:true,childList:true,attributes:true,attributeFilter:['hidden','class','style','aria-modal']});
}

function cssEsc(s) {
  return String(s).replace(/["\\]/g, '\\$&');
}

function mountControls(root) {
  wireTabs(root); wireTrees(root); wireProgressbars(controlsIn(root, '[role="progressbar"]'));
  wireSliders(root); wireSwitchesAndRadios(root); wireComboboxes(root); wireSpinbuttons(root);
}

let controlMounts;
function wireControls() {
  mountControls(document);
  if (controlMounts) return;
  const guard = e => {
    if (e.type === 'keydown' && e.key === 'Tab') return;
    if (!e.target.closest?.('[disabled],[aria-disabled="true"]')) return;
    e.preventDefault();
    e.stopImmediatePropagation();
  };
  for (const event of ['click','pointerdown','keydown','beforeinput']) document.addEventListener(event,guard,true);
  wireDialogs();
  controlMounts = new MutationObserver(records => {
    for (const {addedNodes} of records) for (const node of addedNodes) {
      if (node.nodeType !== Node.ELEMENT_NODE || !node.isConnected) continue;
      mountControls(node);
      const owner = node.parentElement?.closest('[role=slider],[role=progressbar],[role=combobox],[role=tablist]');
      if (owner && !mountedControls.has(owner)) mountControls(owner);
    }
  });
  controlMounts.observe(document.documentElement, {subtree:true, childList:true});
}
