const visible = [true, true, true];
for (const [index, id] of ['first-a', 'second-a', 'only-b'].entries()) {
  const img = document.getElementById('image-' + id);
  document.getElementById(id).addEventListener('click', () => {
    visible[index] = !visible[index];
    img.classList.toggle('off', !visible[index]);
    document.getElementById('visible-sprites').textContent = 'A 可见 ' + (Number(visible[0]) + Number(visible[1])) + ' / B 可见 ' + Number(visible[2]);
  });
}
