function wireNineSlices() {
  const images = new Map();
  const rules = document.createElement('style');
  rules.dataset.yioPreview = 'nine-slice';
  document.head.appendChild(rules);
  let generation = 0;
  async function update() {
    const current = ++generation;
    rules.disabled = true;
    for (const old of document.querySelectorAll('[data-yio-nine]')) old.removeAttribute('data-yio-nine');
    const boxes = [];
    for (const element of document.querySelectorAll('body *')) {
      const css = getComputedStyle(element);
      const slices = css.borderImageSlice.replace(/\s*fill\s*/, '').trim();
      if (slices === '100%' || !slices || css.borderImageSource !== 'none') continue;
      const url = element.currentSrc || /^url\(["']?(.*?)["']?\)$/.exec(css.backgroundImage)?.[1];
      if (url) boxes.push({element, slices, url});
    }
    rules.disabled = false;
    const resolved = await Promise.all(boxes.map(async ({element, slices, url}, i) => {
      if (!images.has(url)) {
        const image = new Image();
        image.src = url;
        images.set(url, image.decode().then(() => image).catch(() => null));
      }
      const image = await images.get(url);
      if (!image) return '';
      const [top, right=top, bottom=top, left=right] = slices.split(/\s+/);
      const widths = [top,right,bottom,left].map((n, k) => {
        const scale = n.endsWith('%') ? (k % 2 ? image.width : image.height) / 100 : 1;
        return parseFloat(n) * scale + 'px';
      });
      if (current !== generation) return '';
      element.dataset.yioNine = i;
      return '[data-yio-nine="'+i+'"]{background-size:0 0!important;object-position:-100000px -100000px!important;border-image:url('+
        JSON.stringify(url)+') '+slices+' fill / '+widths.join(' ')+' / 0 stretch!important}';
    }));
    if (current === generation) rules.textContent = resolved.join('\n');
  }
  update();
  window.addEventListener('load', update, {once:true});
  new MutationObserver(update).observe(document.body, {subtree:true,childList:true,attributes:true,
    attributeFilter:['class','style','src']});
}
