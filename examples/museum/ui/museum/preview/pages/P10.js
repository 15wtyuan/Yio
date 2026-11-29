const variable = document.getElementById('log-variable');
let rule;
document.getElementById('change-masks').addEventListener('click', () => {
  if (rule) {
    rule.remove();
    rule = null;
    variable.style.removeProperty('--cut');
  } else {
    rule = document.createElement('style');
    document.head.append(rule);
    rule.sheet.insertRule('.runtime-mask { clip-path:circle(22px at 32px 40px) }');
    variable.style.setProperty('--cut', 'polygon(68px 8px,114px 40px,68px 72px)');
  }
});
