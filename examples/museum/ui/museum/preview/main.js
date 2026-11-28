for (const button of document.querySelectorAll('button[id]')) {
  if (button.id.startsWith('open-')) {
    button.addEventListener('click', () => location.assign(button.id.slice(5) + '.html'));
  } else if (button.id === 'reset') {
    button.addEventListener('click', () => location.reload());
  } else if (button.id === 'variant') {
    button.addEventListener('click', () => document.getElementById('sample').classList.toggle('variant'));
  } else if (button.id.startsWith('toggle-')) {
    button.addEventListener('click', () => document.getElementById('sample').classList.toggle(button.id.slice(7)));
  } else if (button.id === 'count') {
    let taps = 0;
    button.addEventListener('click', () => { document.getElementById('readout').textContent = String(++taps); });
  }
}
