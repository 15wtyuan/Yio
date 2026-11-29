function wireProgressbars(bars = document.querySelectorAll('[role="progressbar"]')) {
  for (const bar of bars) {
    if (!bar.querySelector('[data-slot="fill"]') || !mountOnce(bar)) continue;
    const update = () => {
      const fill = bar.querySelector('[data-slot="fill"]');
      if (!fill) return;
      if (!bar.hasAttribute('aria-valuenow')) {
        fill.style.removeProperty('width');
        bar.setAttribute('aria-indeterminate', 'true');
        return;
      }
      bar.setAttribute('aria-indeterminate', 'false');
      const min = Number(bar.getAttribute('aria-valuemin') ?? 0);
      const max = Number(bar.getAttribute('aria-valuemax') ?? 100);
      const value = Number(bar.getAttribute('aria-valuenow') ?? 0);
      const ratio = max > min ? Math.max(0, Math.min(1, (value - min) / (max - min))) : 0;
      fill.style.width = (ratio * 100) + '%';
    };
    update();
    new MutationObserver(update).observe(bar, {subtree:true, childList:true, attributes:true, attributeFilter:['aria-valuemin','aria-valuemax','aria-valuenow']});
  }
}
