import { ready } from '/yio-preview/lib/boot.js';
await ready;
for (const group of ['a', 'b', 'c']) {
  const strip = document.querySelector('#sprites-' + group);
  const button = document.querySelector('#btn-grp-' + group);
  button.addEventListener('click', () => {
    const hide = strip.style.display !== 'none';
    strip.style.display = hide ? 'none' : 'flex';
    button.textContent = (hide ? '显示 ' : '隐藏 ') + group.toUpperCase() + ' 组';
  });
}
document.querySelector('#ro-alive').textContent = '当前预览使用浏览器图片缓存';
document.querySelector('#btn-refresh').addEventListener('click', () => {
  const count = [...document.querySelectorAll('.grp-icons')].filter(el => el.style.display !== 'none').length;
  document.querySelector('#ro-evicted').textContent = '可见图集组：' + count;
});
