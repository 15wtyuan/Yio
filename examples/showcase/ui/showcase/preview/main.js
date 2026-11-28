const link = document.createElement('link');
link.rel = 'stylesheet';
link.href = 'preview/preview-base.css';
document.head.insertBefore(link, document.head.firstChild);

const NAV = {
  'nav-settings': 'settings',
  'nav-inventory': 'inventory',
  'nav-mail': 'mail',
  'nav-shop': 'shop',
  'nav-character': 'character',
  'nav-form': 'form',
  'nav-lab': 'lab',
  'nav-anim': 'm2-animation',
  'nav-infra': 'api-infra',
  'nav-tree': 'tree', 'nav-layout': 'layout-anim', 'nav-shape': 'shape-mask',
  'nav-swipe': 'swipe', 'nav-rtcss': 'runtime-css', 'nav-comp': 'component-lab', 'nav-fx': 'effects',
  'nav-world': 'world', 'nav-stress': 'stress', 'nav-adapt': 'adapt', 'nav-evict': 'texture-lab',
};

wireNav();
installAnimReplay();

function pageDir() {
  return location.href.substring(0, location.href.lastIndexOf('/') + 1);
}

function goPage(name) {
  location.href = pageDir() + name + '.html';
}

function wireNav() {
  const bind = (id, fn) => {
    for (const el of document.querySelectorAll('#' + id)) el.addEventListener('click', fn);
  };
  for (const [id, page] of Object.entries(NAV)) {
    for (const key of [id, 'quick-' + page, 'hero-' + page]) bind(key, () => goPage(page));
  }
  bind('back-home', () => goPage('home'));
  bind('btn-replay', replayAnimations);
}

function replayAnimations() {
  document.querySelectorAll('.root, .root *').forEach((el) => {
    if (getComputedStyle(el).animationName !== 'none') {
      el.style.animation = 'none';
      void el.offsetWidth;
      el.style.animation = '';
    }
  });
}

function installAnimReplay() {
  const btn = document.createElement('button');
  btn.id = 'yio-anim-replay';
  btn.textContent = '↻ 重播动画';
  btn.addEventListener('click', replayAnimations);
  document.body.appendChild(btn);
}
