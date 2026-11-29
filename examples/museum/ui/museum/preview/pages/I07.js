const byId = id => document.getElementById(id);
const increment = id => byId(id).textContent = String(Number(byId(id).textContent) + 1);
byId('background').addEventListener('click', () => increment('clicks'));
byId('confirm').addEventListener('click', () => increment('decisions'));
document.addEventListener('keydown', e => { if (e.code === 'KeyM' && !e.repeat) increment('ui-keys'); });
window.addEventListener('keydown', e => { if (e.code === 'KeyM' && !e.repeat) increment('host-keys'); });
