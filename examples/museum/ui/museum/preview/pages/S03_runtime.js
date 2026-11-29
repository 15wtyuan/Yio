const find = id => document.getElementById(id);
const rules = [];
const local = find('plate-a').style;
const show = () => { find('rules-reading').textContent = '临时规则 ' + rules.length; };
function addRule(css) {
  const node = document.createElement('style');
  document.head.append(node);
  try {
    node.sheet.insertRule(css);
    return node;
  } catch (error) {
    node.remove();
    throw error;
  }
}
for (const [id, color] of [['add-coral','#ef896b'],['add-gold','#f4bd54']]) {
  find(id).addEventListener('click', () => {
    rules.push(addRule('.live-plate { --ink:' + color + ' }'));
    show();
  });
}
find('undo-rule').addEventListener('click', () => { rules.pop()?.remove(); show(); });
find('clear-rules').addEventListener('click', () => {
  for (const rule of rules.splice(0)) rule.remove();
  show();
});
const variables = {'--ink':'#b6a6c9', '--edge':'6px', '--alpha':'.5', '--cut':'circle(40%)'};
find('apply-vars').addEventListener('click', () => {
  for (const [name, value] of Object.entries(variables)) local.setProperty(name, value);
});
find('remove-vars').addEventListener('click', () => {
  for (const name of Object.keys(variables)) local.removeProperty(name);
});
find('try-invalid').addEventListener('click', () => {
  try {
    addRule('.live-plate[ { color:red }').remove();
    find('error-reading').textContent = '错误规则被接受';
  } catch {
    find('error-reading').textContent = '已拒绝错误规则';
  }
});
