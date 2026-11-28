function paintGlyphs(element) {
  const style = getComputedStyle(element);
  const effect = style.getPropertyValue('--yio-font-effect').trim();
  if (!effect || effect === 'none') {
    if (element.hasAttribute('data-yio-font-ink')) {
      element.removeAttribute('data-yio-font-ink');
      element.style.removeProperty('--yio-painted-fill');
      element.style.removeProperty('--yio-painted-shadow');
    }
    return;
  }
  const shadows = [];
  let fill = 'currentColor';
  for (const part of effect.split(/,\s*(?=(?:glow|blur)\()/)) {
    const match = /^(glow|blur)\(\s*([-+.\d]+)(?:px)?(?:\s+(.+?))?\s*\)$/.exec(part.trim());
    if (!match) continue;
    const width = Math.max(0, Number(match[2]));
    if (match[1] === 'blur') {
      if (width > 0) {
        fill = 'transparent';
        shadows.unshift('0 0 ' + width + 'px ' + style.color);
      }
    } else {
      const color = match[3] || '#fff';
      shadows.push('0 0 ' + width + 'px ' + color);
    }
  }
  const sourceShadow = style.getPropertyValue('--yio-text-shadow').trim();
  if (sourceShadow && sourceShadow !== 'none') shadows.push(sourceShadow);
  const shadow = shadows.join(', ') || 'none';
  if (element.style.getPropertyValue('--yio-painted-shadow') !== shadow)
    element.style.setProperty('--yio-painted-shadow', shadow);
  if (element.style.getPropertyValue('--yio-painted-fill') !== fill)
    element.style.setProperty('--yio-painted-fill', fill);
  if (!element.hasAttribute('data-yio-font-ink')) element.setAttribute('data-yio-font-ink', '');
}

export function wireFontEffects() {
  let active = false;
  let pending = false;
  function update() {
    pending = false;
    active ||= [...document.styleSheets].some(sheet => {
      try { return [...sheet.cssRules].some(rule => rule.cssText.includes('--yio-font-effect')); }
      catch { return false; }
    }) || !!document.querySelector('[style*="--yio-font-effect"]');
    if (active) {
      for (const element of document.body.querySelectorAll('*')) {
        if (element.hasAttribute('data-yio-font-ink') ||
            [...element.childNodes].some(node => node.nodeType === Node.TEXT_NODE && node.data.trim()))
          paintGlyphs(element);
      }
    }
  }
  function schedule() {
    if (!pending) { pending = true; requestAnimationFrame(update); }
  }
  new MutationObserver(schedule).observe(document.documentElement,
    {subtree:true, childList:true, attributes:true, attributeFilter:['class','style','id','checked','disabled']});
  document.addEventListener('load', schedule, true);
  for (const event of ['pointerover','pointerout','focusin','focusout','input','change'])
    document.addEventListener(event, () => { if (active) schedule(); }, true);
  window.addEventListener('resize', () => { if (active) schedule(); });
  update();
}
