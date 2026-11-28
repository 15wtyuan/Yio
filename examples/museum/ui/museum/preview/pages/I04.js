const id = name => document.getElementById(name);
let toggles = 0, radios = 0, choices = 0;
id('sound').addEventListener('change', event => {
  const checked = event.target.getAttribute('aria-checked') === 'true';
  id('switch-reading').textContent = (checked ? '开' : '关') + ' / ' + (++toggles);
});
for (const radio of document.querySelectorAll('[role="radio"]')) {
  radio.addEventListener('change', () => { id('radio-reading').textContent = [radio.dataset.name, radio.id, ++radios].join(' / '); });
}
id('color').addEventListener('change', () => {
  const options = [...id('options').children], selected = options.find(option => option.getAttribute('aria-selected') === 'true');
  id('choice-reading').textContent = [options.indexOf(selected), selected.getAttribute('value'), ++choices].join(' / ');
});
id('select-east').addEventListener('click', () => {
  const east = id('east');
  east.setAttribute('aria-checked', 'true');
  id('radio-reading').textContent = [east.dataset.name, east.id, radios].join(' / ');
});
