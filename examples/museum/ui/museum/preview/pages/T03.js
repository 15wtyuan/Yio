let activations = 0;
for (const link of document.querySelectorAll('#passage a, .swatch a')) {
  link.addEventListener('click', event => {
    event.preventDefault();
    document.getElementById('link-reading').textContent = (++activations) + ' / ' + link.getAttribute('href');
  });
}
