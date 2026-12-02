/* Original optional recipe. Supply timing from the approved target design. */
let active;
let revision = 0;
/** apply commits visual theme state only. Do not pass a business write. */
export async function revealTheme(apply, {origin, durationMs, easing}) {
  if (!Number.isFinite(durationMs) || durationMs < 0 || typeof easing !== 'string') {
    throw new TypeError('Supply approved durationMs and easing');
  }
  const root = document.documentElement;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const request = ++revision;
  const previous = active;
  previous?.animation?.cancel();
  previous?.transition.skipTransition();
  // skipTransition still runs its queued update. Let it finish before a newer commit.
  if (previous) await previous.transition.updateCallbackDone.catch(() => {});
  if (request !== revision) return;
  if (reduce.matches || !document.startViewTransition || durationMs === 0) {
    root.classList.remove('qwd-theme-reveal');
    active = undefined;
    await apply();
    return;
  }
  const x = Math.max(0, Math.min(innerWidth, origin?.x ?? innerWidth / 2));
  const y = Math.max(0, Math.min(innerHeight, origin?.y ?? innerHeight / 2));
  const radius = Math.hypot(Math.max(x, innerWidth-x), Math.max(y, innerHeight-y));
  const run = {transition: null, animation: null};
  root.classList.add('qwd-theme-reveal');
  run.transition = document.startViewTransition(apply);
  active = run;
  const onReduce = () => {
    if (reduce.matches) { run.animation?.cancel(); run.transition.skipTransition(); }
  };
  reduce.addEventListener('change', onReduce);
  try {
    await run.transition.ready;
    if (active !== run || reduce.matches) { run.transition.skipTransition(); return; }
    run.animation = root.animate(
      {clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`]},
      {duration: durationMs, easing, pseudoElement: '::view-transition-new(root)'}
    );
    await run.animation.finished;
  } catch (error) {
    // Skipped/superseded transitions may reject ready/finished. Preserve update errors.
    await run.transition.updateCallbackDone;
    if (error?.name !== 'AbortError' && error?.name !== 'InvalidStateError') throw error;
  } finally {
    reduce.removeEventListener('change', onReduce);
    await run.transition.finished.catch(() => {});
    if (active === run) { active = undefined; root.classList.remove('qwd-theme-reveal'); }
  }
}
