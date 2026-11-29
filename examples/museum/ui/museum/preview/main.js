for (const button of document.querySelectorAll('button[id]')) {
  if (button.id === 'open-home') {
    const home = new URL('home.html', location.href);
    const originPage = document.referrer && new URL(document.referrer);
    const fromCatalog = originPage && originPage.origin === home.origin && originPage.pathname === home.pathname;
    if (fromCatalog) history.replaceState({ ...history.state, fromMuseumCatalog: true }, '');
    button.addEventListener('click', () => {
      if (history.state?.fromMuseumCatalog && history.length > 1) history.back();
      else location.assign(home);
    });
  } else if (button.id.startsWith('open-')) {
    button.addEventListener('click', () => location.assign(button.id.slice(5) + '.html'));
  } else if (button.id.startsWith('log-')) {
    button.addEventListener('click', () => { document.getElementById('readout').textContent = button.id.slice(4); });
  } else if (button.id === 'reset') {
    button.addEventListener('click', () => location.reload());
  } else if (button.id === 'variant') {
    button.addEventListener('click', () => document.getElementById('sample').classList.toggle('variant'));
  } else if (button.id === 'swap-bitmap') {
    let tall = false;
    button.addEventListener('click', () => {
      tall = !tall;
      for (const img of document.querySelectorAll('.spec-image'))
        img.src = '../reference/' + (tall ? 'tall' : 'wide') + '.png';
    });
  } else if (button.id.startsWith('toggle-')) {
    button.addEventListener('click', () => document.getElementById('sample').classList.toggle(button.id.slice(7)));
  } else if (button.id === 'count') {
    let taps = 0;
    button.addEventListener('click', () => { document.getElementById('readout').textContent = String(++taps); });
  }
}
document.documentElement.dataset.museumNavigationReady = 'true';
