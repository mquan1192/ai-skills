/* Original, framework-independent theme controller: light and dark, chosen with a three-position switch
   (auto / light / dark). Load it in <head> as a plain blocking script, after <meta name="color-scheme"> and before
   the stylesheets: no defer, no async, no type="module". It then sets the theme before the first paint.
   Auto follows the sun when <html data-lat="35.68" data-lon="139.69"> names a place (degrees, north and east
   positive), and the operating system when it does not. No network call, no location permission. */
(() => {
  const root = document.documentElement;
  const KEY = 'qwd-theme';
  const system = matchMedia('(prefers-color-scheme: dark)');
  // Only an explicit choice is stored. No key, or a value such as "system" from an older version, means auto.
  const clean = value => value === 'light' || value === 'dark' ? value : 'auto';
  let preference = 'auto';
  const read = () => { try { preference = clean(localStorage.getItem(KEY)); } catch {} };
  read();

  /** True while the sun is up at the place: its centre is higher than 0.8333 degrees below the horizon, the usual
      definition of sunrise and sunset. Sun position from Meeus, Astronomical Algorithms, ch. 12 and 25 (low accuracy). */
  function sunIsUp(time, lat, lon) {
    const rad = Math.PI / 180, sin = d => Math.sin(d * rad), cos = d => Math.cos(d * rad);
    const days = time / 86400000 + 2440587.5 - 2451545, t = days / 36525;
    const m = 357.52911 + 35999.05029 * t;
    const node = 125.04 - 1934.136 * t;
    const long = 280.46646 + 36000.76983 * t + (1.914602 - 0.004817 * t) * sin(m) + 0.019993 * sin(2 * m)
      + 0.000289 * sin(3 * m) - 0.00569 - 0.00478 * sin(node);
    const tilt = 23.43929 - 0.0130042 * t + 0.00256 * cos(node);
    const ascension = Math.atan2(cos(tilt) * sin(long), cos(long)) / rad;
    const declination = Math.asin(sin(tilt) * sin(long)) / rad;
    const hour = 280.46061837 + 360.98564736629 * days + lon - ascension;
    return sin(lat) * sin(declination) + cos(lat) * cos(declination) * cos(hour) > sin(-0.8333);
  }
  function auto() {
    const {lat, lon} = root.dataset;
    const usable = lat?.trim() && lon?.trim() && Math.abs(lat) <= 90 && Math.abs(lon) <= 180;
    if (usable) return sunIsUp(Date.now(), Number(lat), Number(lon)) ? 'light' : 'dark';
    return system.matches ? 'dark' : 'light';
  }
  function sync() {
    for (const input of document.querySelectorAll('[data-q-theme-switch] input')) input.checked = input.value === preference;
  }
  function apply() {
    const theme = preference === 'auto' ? auto() : preference;
    const changed = root.dataset.theme !== theme || root.dataset.themePref !== preference;
    if (changed) {
      root.dataset.theme = theme;
      root.dataset.themePref = preference;
      // Same values as the token file; the meta covers the time before the stylesheet has loaded.
      document.querySelector('meta[name="color-scheme"]')?.setAttribute('content', `only ${theme}`);
    }
    sync();
    if (changed) root.dispatchEvent(new CustomEvent('qwd:theme', {detail: {preference, resolved: theme}}));
  }

  document.addEventListener('change', event => {
    if (!event.target.matches?.('[data-q-theme-switch] input')) return;
    preference = clean(event.target.value);
    try {
      if (preference === 'auto') localStorage.removeItem(KEY); else localStorage.setItem(KEY, preference);
    } catch {}
    apply();
  });
  window.addEventListener('storage', event => {
    if (event.key === KEY || event.key === null) { preference = clean(event.newValue); apply(); }
  });
  system.addEventListener('change', apply);
  // A page left open changes at sunrise and sunset: one check a minute, and one when the tab is shown again.
  setInterval(() => { if (!document.hidden) apply(); }, 60000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) apply(); });
  // The switch is parsed after this script: check the right position as it arrives, before it is painted. Waiting for
  // DOMContentLoaded alone would show Auto until every deferred script has loaded.
  if (document.readyState === 'loading') {
    const parsing = new MutationObserver(sync);
    parsing.observe(root, {childList: true, subtree: true});
    document.addEventListener('DOMContentLoaded', () => { parsing.disconnect(); apply(); });
  }
  // Back may bring a page out of the cache with an old choice, and a reload may restore old radio states.
  window.addEventListener('pageshow', event => { if (event.persisted) read(); apply(); });
  // A framework that renders the switch later fires this once on mount, so the right position is checked.
  document.addEventListener('qwd:theme-sync', apply);
  apply();
})();
