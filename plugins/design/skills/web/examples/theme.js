/* Original, framework-independent preference controller. */
(() => {
  const root = document.documentElement;
  const control = document.querySelector('#theme-select');
  const system = matchMedia('(prefers-color-scheme: dark)');
  const valid = value => ['light', 'dark', 'system'].includes(value);
  let preference = 'system';
  try { const saved = localStorage.getItem('qwd-theme'); if (valid(saved)) preference = saved; } catch {}
  function apply() {
    root.dataset.theme = preference === 'system' ? (system.matches ? 'dark' : 'light') : preference;
    if (control) control.value = preference;
    root.dispatchEvent(new CustomEvent('qwd:theme', {detail: {preference, resolved: root.dataset.theme}}));
  }
  control?.addEventListener('change', () => {
    preference = valid(control.value) ? control.value : 'system';
    try { localStorage.setItem('qwd-theme', preference); } catch {}
    apply();
  });
  system.addEventListener('change', () => { if (preference === 'system') apply(); });
  window.addEventListener('storage', event => {
    if (event.key === 'qwd-theme' || event.key === null) {
      preference = valid(event.newValue) ? event.newValue : 'system'; apply();
    }
  });
  apply();
})();
