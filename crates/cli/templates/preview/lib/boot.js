import { expandComponents, fetchRegistry } from './expand.js';
import { wireFontEffects } from './font-effect.js';
import { wireControls } from './controls.js';

export const ready = boot();

async function boot() {
  injectBaseCss();
  try {
    const reg = await fetchRegistry();
    if (Object.keys(reg).length) expandComponents(reg);
  } catch (error) { console.error("Yio component preview", error); }
  wireControls();
  wireFontEffects();
}

function injectBaseCss() {
  // 默认预览样式先加载，页面自己的 CSS 可以覆盖它。
  const link = document.createElement('link');
  link.rel = 'stylesheet';
  link.setAttribute('data-yio-preview', 'base');
  link.href = '/yio-preview/lib/base.css';
  document.head.insertBefore(link, document.head.firstChild);
}
