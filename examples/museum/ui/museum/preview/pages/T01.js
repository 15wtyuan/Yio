document.getElementById('measure-type').addEventListener('click', () => {
  const text = document.createRange();
  text.selectNodeContents(document.getElementById('left'));
  const rects = text.getClientRects();
  document.getElementById('font-reading').textContent = '山川 / ' + Math.round(rects[0].width) + ' px / ' + rects.length + ' 行';
});
