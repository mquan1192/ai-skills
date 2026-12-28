/* Behaviour for micro-interactions.css. No dependency, no network. Each function takes the root element of one control and
   returns an object with destroy(), which removes its listeners, timers, observers and running animations.
   Parts are found by data-part, faces of a swap by data-face. Words stay in the markup or come in as options.
   A comment such as [M07 M08] opens a block and names the samples that use it: a block goes when all of them go. */
(() => {
  const qfx = window.qfx = {};

  /* [base] used by every sample */
  /** Everything a control starts goes through its scope, so destroy() can take it all back. */
  function scope() {
    const abort = new AbortController(), timers = new Set(), undo = new Set();
    return {
      on(el, types, fn, options) { for (const t of types.split(' ')) el.addEventListener(t, fn, {...options, signal: abort.signal}); },
      after(wait, fn) { if (abort.signal.aborted) return 0; const id = setTimeout(() => { timers.delete(id); fn(); }, wait); timers.add(id); return id; },
      stop(id) { clearTimeout(id); timers.delete(id); },
      also(fn) { undo.add(fn); },
      get ended() { return abort.signal.aborted; },
      destroy() { abort.abort(); timers.forEach(id => clearTimeout(id)); timers.clear(); undo.forEach(fn => fn()); undo.clear(); }
    };
  }
  /** A time token in ms, read when it is needed: a changed token or a changed motion setting counts at once. */
  function ms(name) {
    const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
    return v.endsWith('ms') ? parseFloat(v) : parseFloat(v) * 1000 || 0;
  }
  const still = () => ms('--q-duration-control') === 0;
  const $ = (root, name) => root.querySelector(`[data-part="${name}"]`);
  const $$ = (root, name) => [...root.querySelectorAll(`[data-part="${name}"]`)];
  function face(swap, name) { for (const el of swap.children) el.classList.toggle('is-on', el.dataset.face === name); }
  const shown = swap => swap.querySelector(':scope > .is-on')?.textContent.trim() ?? '';
  /** Announce through the control's own role="status" element; the same text twice is announced twice. */
  function say(root, text) { const out = $(root, 'status'); if (out) out.textContent = out.textContent === text ? text + '\u00a0' : text; }
  Object.assign(qfx, {scope, ms, still, $, $$, face, shown, say});

  /* [M07 M19 M27 M28 M29 M30] something new comes in */
  function rise(el, kind, wait = 0) {
    if (still()) return;
    el.classList.add(kind, 'is-from'); el.style.transitionDelay = wait ? `${wait}ms` : ''; el.offsetWidth; el.classList.remove('is-from');
  }
  qfx.rise = rise;

  /* [M11 M12 M19] children travel to their new place */
  /** Change order or number of children, then let each one travel from where it was on screen (not a child with data-stay). */
  function travel(list, change) {
    const old = new Map([...list.children].map(el => [el, el.getBoundingClientRect()]));
    const hold = () => { for (const el of list.children) { el.classList.add('is-still'); el.style.transform = ''; } };
    hold(); change(); hold();
    if (!still()) for (const el of list.children) {
      const a = old.get(el), b = el.getBoundingClientRect();
      if (a && !el.hasAttribute('data-stay') && (a.left !== b.left || a.top !== b.top)) el.style.transform = `translate(${a.left - b.left}px, ${a.top - b.top}px)`;
    }
    list.offsetWidth;
    for (const el of list.children) { el.classList.remove('is-still'); el.style.transform = ''; }
  }
  qfx.travel = travel;

  /* [M08 M23 M27 M28 M29 M30] loops stop off screen */
  /** Loops inside el stop while it is off screen. */
  function rest(s, el) {
    const eye = new IntersectionObserver(([e]) => el.classList.toggle('is-away', !e.isIntersecting));
    eye.observe(el); s.also(() => eye.disconnect());
  }
  qfx.rest = rest;

  /* [M09 M15 M22 M23 M24 M26] a busy sign only when it is needed */
  /** Run work; call busy() only when it takes longer than --q-fx-wait, then keep that sign at least --q-fx-keep. */
  async function patient(s, work, busy) {
    let at = 0; const t = s.after(ms('--q-fx-wait'), () => { at = performance.now(); busy(); });
    try { return await work(); }
    finally { s.stop(t); const left = at ? ms('--q-fx-keep') - (performance.now() - at) : 0; if (left > 0) await new Promise(r => s.after(left, r)); }
  }
  qfx.patient = patient;

  /* [M10 M13 M15 M24] mark a row that has just changed */
  /** E-ROW-3 once; the class goes again, so it can run next time. */
  function flash(s, el) { el.classList.remove('q-fx-row-new'); el.offsetWidth; el.classList.add('q-fx-row-new'); s.after(1900, () => el.classList.remove('q-fx-row-new')); }
  qfx.flash = flash;

  /* [M01 M02 M27 M28] open and fold */
  function fold(root, {onchange = () => {}} = {}) {
    const s = scope(), button = $(root, 'button'), body = $(root, 'body'), key = button.getAttribute('role') === 'switch' ? 'aria-checked' : 'aria-expanded';
    const isOpen = () => button.getAttribute(key) === 'true';
    function set(open) { button.setAttribute(key, open); body.inert = !open; body.classList.toggle('is-open', open); }
    set(isOpen()); body.dataset.fx = '';
    s.on(button, 'click', () => { set(!isOpen()); onchange(isOpen()); });
    return {set, isOpen, destroy: s.destroy};
  }
  qfx.fold = fold;

  /* [M09 M22 M24] a button: busy, then done */
  function submit(root, {work}) {
    const s = scope(), button = $(root, 'button'), swap = $(root, 'swap'); let busy = false, timer;
    async function run() {
      if (busy) return;
      busy = true; s.stop(timer); button.setAttribute('aria-busy', 'true'); let end = 'done';
      try { await patient(s, work, () => face(swap, 'busy')); } catch { end = 'fail'; }
      if (s.ended) return;
      busy = false; button.removeAttribute('aria-busy'); face(swap, end === 'done' ? 'done' : 'rest'); say(root, end === 'done' ? shown(swap) : button.dataset.fail ?? '');
      root.classList.toggle('is-failed', end === 'fail'); if (end === 'done') timer = s.after(ms('--q-fx-note'), () => face(swap, 'rest'));
      return end;
    }
    s.on(button, 'click', run); s.also(() => { if (!busy) return; button.removeAttribute('aria-busy'); face(swap, 'rest'); });
    return {run, destroy: s.destroy};
  }
  qfx.submit = submit;
  /* [end] */
})();

/* open and fold (M01 and M02 are fold() in 0-core.js). Load after 0-core.js. */
(() => {
  const {$, face, ms, scope, still} = qfx;

  /* [M03] read more */
  function more(root, {closed = 72} = {}) {
    const s = scope(), button = $(root, 'button'), body = $(root, 'body'), swap = $(root, 'swap'); let timer;
    body.style.height = closed + 'px';
    function set(open) {
      const from = body.offsetHeight; body.style.height = 'auto'; const full = body.scrollHeight;
      body.classList.remove('is-moving'); body.style.height = from + 'px'; body.offsetWidth;
      body.classList.add('is-moving'); body.classList.toggle('is-open', open); body.style.height = (open ? full : closed) + 'px';
      button.setAttribute('aria-expanded', open); face(swap, open ? 'open' : 'closed');
      s.stop(timer); timer = s.after(ms('--q-duration-disclosure') + 50, () => { body.classList.remove('is-moving'); if (open) body.style.height = 'auto'; });
      if (!open && body.getBoundingClientRect().top < 0) body.scrollIntoView({block: 'nearest', behavior: still() ? 'auto' : 'smooth'});
    }
    s.on(button, 'click', () => set(button.getAttribute('aria-expanded') !== 'true'));
    return {set, destroy: s.destroy};
  }
  qfx.more = more;

  /* [M04] a notice closes */
  function notices(list) {
    const s = scope();
    function close(item) {
      if (item.classList.contains('is-gone')) return;
      const all = [...list.children].filter(el => !el.classList.contains('is-gone')), next = all[all.indexOf(item) + 1] ?? all[all.indexOf(item) - 1];
      if (item.contains(document.activeElement)) (next ? next.querySelector('[data-close]') : list).focus({preventScroll: true});
      item.classList.add('is-gone'); item.inert = true; s.after(ms('--q-duration-control') + 50, () => item.remove());
    }
    s.on(list, 'click', e => { const b = e.target.closest('[data-close]'); if (b) close(b.closest('.q-fx-leave')); });
    return {close, destroy: s.destroy};
  }
  qfx.notices = notices;
  /* [end] */
})();

/* copy, load, progress (M09 is submit() in 0-core.js). Load after 0-core.js. */
(() => {
  const {$, face, ms, rest, rise, say, scope, shown} = qfx;

  /* [M05] copy */
  function copy(root, {text, write = t => navigator.clipboard.writeText(t)}) {
    const s = scope(), button = $(root, 'button'), swap = $(root, 'swap'), source = $(root, 'text'); let timer, turn = 0, now = 'rest';
    s.on(button, 'click', async () => {
      const mine = ++turn; let to = 'done';
      try { await write(typeof text === 'function' ? text() : text); } catch { to = 'fail'; }
      if (mine !== turn) return;                         // a later press, or destroy(), has taken over
      if (now !== to) { now = to; face(swap, to); say(root, shown(swap)); }
      if (to === 'fail' && source) getSelection().selectAllChildren(source);
      s.stop(timer); timer = s.after(ms('--q-fx-note'), () => { now = 'rest'; face(swap, 'rest'); });
    });
    s.also(() => { turn++; });
    return {destroy: s.destroy};
  }
  qfx.copy = copy;

  /* [M06] download inside the button. start(report, signal) returns a promise; report(0..1) */
  function fetchFile(root, {start}) {
    const s = scope(), button = $(root, 'button'), stop = $(root, 'stop'), swap = $(root, 'swap'), part = $(root, 'part'); let job, timer;
    function show(state) { button.dataset.state = state; button.setAttribute('aria-disabled', state === 'busy'); face(swap, state); stop.classList.toggle('is-open', state === 'busy'); }
    const report = (mine, p) => { if (job !== mine) return; button.style.setProperty('--q-fx-part', p); part.textContent = `${Math.round(p * 100)} %`; };
    async function run() {
      if (job) return;
      s.stop(timer); const mine = job = new AbortController(); report(mine, 0); show('busy'); say(root, button.dataset.begin ?? '');
      let end = 'done'; try { await start(p => report(mine, p), mine.signal); } catch { end = mine.signal.aborted ? 'rest' : 'fail'; }
      if (job !== mine) return;
      job = null; if (end !== 'done') button.style.setProperty('--q-fx-part', 0);
      if (stop.contains(document.activeElement)) button.focus({preventScroll: true});
      show(end); say(root, shown(swap)); if (end === 'done') timer = s.after(ms('--q-fx-note'), () => show('rest'));
    }
    s.on(button, 'click', run); s.on(stop, 'click', () => job?.abort());
    s.also(() => { const j = job; job = null; j?.abort(); });
    return {run, destroy: s.destroy};
  }
  qfx.fetchFile = fetchFile;

  /* [M07 M08] the number and the bar of one job */
  function meter(root) {
    const track = $(root, 'track'), part = $(root, 'part');
    return p => { const n = Math.round(p * 100); root.style.setProperty('--q-fx-part', p); track.setAttribute('aria-valuenow', n); if (part) part.textContent = `${n} %`; };
  }
  qfx.meter = meter;

  /* [M07] drop files, one bar per file. send(file, report, signal) returns a promise */
  function uploads(root, {send}) {
    const s = scope(), zone = $(root, 'zone'), input = $(root, 'input'), list = $(root, 'list'), total = $(root, 'total'), model = root.querySelector('template');
    const jobs = new Map(); let depth = 0;
    const count = () => { const all = [...jobs.values()], done = all.filter(j => j.state === 'done').length; total.textContent = `${done} / ${all.length}`; };
    async function run(row, job) {
      const set = meter(row), swap = $(row, 'swap'), mine = job.abort = new AbortController();
      const show = state => { job.state = row.dataset.state = state; face(swap, state); $(row, 'again').hidden = state !== 'fail'; count(); };
      set(0); show('busy');
      try { await send(job.file, set, mine.signal); if (!mine.signal.aborted) show('done'); } catch { if (!mine.signal.aborted) show('fail'); }
      if (!s.ended && !mine.signal.aborted) say(root, `${job.file.name}: ${shown(swap)}`);
    }
    function add(files) {
      [...files].forEach((file, i) => {
        const row = model.content.firstElementChild.cloneNode(true), job = {file}; $(row, 'name').textContent = file.name;
        $(row, 'drop').setAttribute('aria-label', `${$(row, 'drop').title} ${file.name}`);
        jobs.set(row, job); list.append(row); rise(row, 'q-fx-rise', Math.min(i, 5) * 40);
        s.on($(row, 'again'), 'click', () => run(row, job));
        s.on($(row, 'drop'), 'click', () => { job.abort.abort(); jobs.delete(row); row.remove(); count(); input.focus({preventScroll: true}); });
        run(row, job);
      });
    }
    const files = e => [...e.dataTransfer?.types ?? []].includes('Files');
    s.on(zone, 'dragenter', e => { if (files(e)) { depth++; zone.classList.add('is-over'); } });
    s.on(zone, 'dragover', e => { if (files(e)) e.preventDefault(); });
    s.on(zone, 'dragleave', () => { if (depth && !--depth) zone.classList.remove('is-over'); });
    s.on(zone, 'drop', e => { if (!files(e)) return; e.preventDefault(); depth = 0; zone.classList.remove('is-over'); add(e.dataTransfer.files); });
    s.on(input, 'change', () => { add(input.files); input.value = ''; });
    s.also(() => jobs.forEach(j => j.abort?.abort()));
    count(); return {add, over: on => zone.classList.toggle('is-over', on), destroy: s.destroy};
  }
  qfx.uploads = uploads;

  /* [M08] a waiting bar becomes a progress bar */
  function job(root) {
    const s = scope(), track = $(root, 'track'), bar = $(root, 'bar'), swap = $(root, 'swap'), number = meter(root); let timer;
    const show = state => { root.dataset.state = state; face(swap, state); say(root, shown(swap)); };
    function wait() { s.stop(timer); bar.style.transform = ''; bar.classList.remove('is-meeting'); bar.classList.add('q-fx-pace'); track.removeAttribute('aria-valuenow'); show('wait'); }
    function set(p) {
      if (root.dataset.state !== 'busy') {
        const at = getComputedStyle(bar).transform; bar.style.transition = 'none'; bar.style.transform = at; bar.classList.remove('q-fx-pace');
        bar.offsetWidth; bar.style.transition = ''; bar.classList.add('is-meeting'); show('busy'); number(p); bar.style.transform = '';
        timer = s.after(ms('--q-duration-disclosure'), () => bar.classList.remove('is-meeting'));
      } else number(p);
    }
    rest(s, root);
    return {wait, set, end: show, destroy: s.destroy};
  }
  qfx.job = job;
  /* [end] */
})();

/* lists and tables. Load after 0-core.js. */
(() => {
  const {$, $$, face, flash, ms, patient, say, scope, shown, still, travel} = qfx;

  /* [M10 M13] one undo bar with a clock. It stops while the pointer or the keyboard focus is on it */
  function undoBar(s, bar, onend) {
    const line = $(bar, 'clock'); let left = 0, since = 0, timer, run;
    const go = () => { if (!left || since) return; since = performance.now(); run?.play(); timer = s.after(left, () => { close(); onend(); }); };
    const wait = () => { if (!since) return; left -= performance.now() - since; since = 0; s.stop(timer); run?.pause(); };
    function close() { s.stop(timer); run?.cancel(); run = null; left = since = 0; bar.classList.remove('is-open'); }
    function open() {
      close(); left = ms('--q-fx-undo'); bar.classList.add('is-open');
      if (line && !still()) { run = line.animate({transform: ['scaleX(1)', 'scaleX(0)']}, {duration: left, fill: 'forwards'}); run.pause(); }
      if (!bar.matches(':hover')) go();
    }
    s.on(bar, 'pointerenter', wait); s.on(bar, 'pointerleave', () => { if (!bar.querySelector(':focus-visible')) go(); });
    s.on(bar, 'focusin', () => { if (bar.querySelector(':focus-visible')) wait(); }); s.on(bar, 'focusout', go);
    s.also(() => run?.cancel());
    return {open, close};
  }
  qfx.undoBar = undoBar;

  /* [M10] remove rows, one undo for all of them. The delete is final only when the clock ends: destroy() before that puts the rows back */
  function removable(root, {label, commit = () => {}}) {
    const s = scope(), list = $(root, 'list'), bar = $(root, 'undo'), text = $(root, 'label'); const gone = new Set();
    const undo = undoBar(s, bar, () => { const rows = [...gone]; gone.clear(); commit(rows); rows.forEach(r => r.remove()); });
    const live = () => [...list.children].filter(r => !gone.has(r));
    function remove(row) {
      if (gone.has(row)) return;
      const rows = live(), i = rows.indexOf(row), next = rows[i + 1] ?? rows[i - 1], focus = row.contains(document.activeElement);
      gone.add(row); if (focus) (next ? next.querySelector('[data-remove]') : $(root, 'back')).focus({preventScroll: true});
      row.classList.add('is-gone'); row.inert = true; text.textContent = label([...gone]); undo.open();
    }
    s.on(list, 'click', e => { const b = e.target.closest('[data-remove]'); if (b) remove(b.closest('.q-fx-leave')); });
    function back() { const rows = [...gone]; gone.clear(); undo.close(); for (const r of rows) { r.inert = false; r.classList.remove('is-gone'); } return rows; }
    s.on($(root, 'back'), 'click', () => {
      const rows = back(); if (!rows.length) return;
      for (const r of rows) flash(s, r);
      rows[0].querySelector('[data-remove]').focus({preventScroll: true});
    });
    s.also(back);
    return {remove, destroy: s.destroy};
  }
  qfx.removable = removable;

  /* [M11] order by hand: pointer on the grip, Space + arrows on the grip, or the up / down buttons */
  function sort(list, {place, onchange = () => {}, status} = {}) {
    const s = scope(); let drag, lift;
    const at = el => [...list.children].indexOf(el);
    const tell = el => { if (status) status.textContent = place(el, at(el) + 1, list.children.length); };
    function move(el, to) {
      const from = at(el); to = Math.max(0, Math.min(list.children.length - 1, to));
      const focus = el.contains(document.activeElement) ? document.activeElement : null;
      travel(list, () => { if (to !== from) list.insertBefore(el, list.children[to > from ? to + 1 : to] ?? null); });
      focus?.focus({preventScroll: true}); if (to !== from) { onchange(); tell(el); }
    }
    function release(keep) {
      if (!lift) return; const {el, from} = lift; lift = null; el.classList.remove('is-lifted');
      el.querySelector('.q-fx-sort-grip').setAttribute('aria-pressed', 'false'); if (!keep) move(el, from);
    }
    s.on(list, 'click', e => { const b = e.target.closest('[data-move]'); if (b) { release(true); const el = b.closest('.q-fx-sort > *'); move(el, at(el) + Number(b.dataset.move)); } });
    s.on(list, 'keydown', e => {
      const grip = e.target.closest('.q-fx-sort-grip'); if (!grip || drag) return; const el = grip.closest('.q-fx-sort > *');
      if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); if (e.repeat) return; if (lift) return release(true); lift = {el, from: at(el)}; el.classList.add('is-lifted'); grip.setAttribute('aria-pressed', 'true'); tell(el); }
      else if (lift && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) { e.preventDefault(); move(el, at(el) + (e.key === 'ArrowUp' ? -1 : 1)); }
      else if (lift && e.key === 'Escape') { e.preventDefault(); release(false); }
    });
    s.on(list, 'focusout', e => { if (lift && !lift.el.contains(e.relatedTarget)) queueMicrotask(() => { if (lift && !lift.el.contains(document.activeElement)) release(true); }); });
    s.on(list, 'pointerdown', e => {
      const grip = e.target.closest('.q-fx-sort-grip'); if (!grip || e.button || drag) return;
      release(true); travel(list, () => {});             // settle a move that is still running
      const el = grip.closest('.q-fx-sort > *'), items = [...list.children], from = items.indexOf(el);
      for (const i of items) i.classList.add('is-still'); const tops = items.map(i => i.offsetTop); for (const i of items) i.classList.remove('is-still');
      drag = {el, grip, items, from, to: from, y: e.clientY, tops, step: tops.length > 1 ? tops[1] - tops[0] : 0, id: e.pointerId};
      grip.setPointerCapture(e.pointerId); el.classList.add('is-held'); el.style.transform = 'scale(1.02)';
      list.style.setProperty('--q-fx-slot-h', el.offsetHeight + 'px'); list.style.setProperty('--q-fx-slot', tops[from] + 'px'); list.classList.add('is-sorting');
    });
    s.on(list, 'pointermove', e => {
      if (!drag || e.pointerId !== drag.id) return;
      const {el, items, from, tops, step} = drag, last = tops.length - 1;
      const dy = Math.max(tops[0] - tops[from], Math.min(tops[last] - tops[from], e.clientY - drag.y));
      drag.to = Math.max(0, Math.min(last, from + Math.round(dy / (step || 1)))); drag.out = Math.abs(e.clientX - list.getBoundingClientRect().left - list.offsetWidth / 2) > list.offsetWidth;
      el.style.transform = `translateY(${dy}px) scale(1.02)`; list.style.setProperty('--q-fx-slot', tops[drag.to] + 'px');
      items.forEach((item, i) => { if (item === el) return;
        const shift = i > from && i <= drag.to ? -step : i < from && i >= drag.to ? step : 0; item.style.transform = shift ? `translateY(${shift}px)` : ''; });
    });
    function drop(keep) { if (!drag) return; const {el, from, to, out} = drag; drag = null; el.classList.remove('is-held'); list.classList.remove('is-sorting'); move(el, keep && !out ? to : from); }
    s.on(list, 'pointerup', () => drop(true)); s.on(list, 'pointercancel lostpointercapture', () => drop(false));
    s.on(document, 'keydown', e => { if (e.key === 'Escape' && drag) { e.preventDefault(); drop(false); } });
    s.also(() => { drag = lift = null; list.classList.remove('is-sorting'); for (const el of list.children) { el.style.transform = ''; el.classList.remove('is-held', 'is-lifted', 'is-still'); } });
    return {move, destroy: s.destroy};
  }
  qfx.sort = sort;

  /* [M12] rows travel to their new place. More than 20 rows change at once */
  function sortable(root, {key}) {
    const s = scope(), body = $(root, 'rows');
    function by(button) {
      const th = button.closest('th'), up = th.getAttribute('aria-sort') !== 'ascending';
      for (const h of root.querySelectorAll('th[aria-sort]')) h.setAttribute('aria-sort', 'none'); th.setAttribute('aria-sort', up ? 'ascending' : 'descending');
      const order = [...body.children].sort((a, b) => { const x = key(a, button.dataset.sort), y = key(b, button.dataset.sort); return (typeof x === 'number' ? x - y : x.localeCompare(y)) * (up ? 1 : -1); });
      const change = () => body.append(...order); order.length > 20 ? change() : travel(body, change);
    }
    s.on(root, 'click', e => { const b = e.target.closest('[data-sort]'); if (b) by(b); });
    return {by, destroy: s.destroy};
  }
  qfx.sortable = sortable;

  /* [M13] actions for the chosen rows. act(rows) does the work, undo(rows) takes it back */
  function bulk(root, {act, undo, words}) {
    const s = scope(), bar = $(root, 'bar'), all = $(root, 'all'), number = $(root, 'number'), swap = $(root, 'swap'); let last = [], tell;
    const boxes = () => $$(root, 'pick').filter(b => !b.closest('tr').hidden), picked = () => boxes().filter(b => b.checked);
    const clock = undoBar(s, bar, () => { last = []; });
    function sync() {
      const n = picked().length, total = boxes().length; all.checked = n > 0 && n === total; all.indeterminate = n > 0 && n < total;
      for (const b of boxes()) b.closest('tr').setAttribute('aria-selected', b.checked);
      if (n) { clock.close(); last = []; face(swap, 'pick'); number.textContent = n; bar.classList.add('is-open'); } else if (!last.length) bar.classList.remove('is-open');
      s.stop(tell); tell = s.after(400, () => { if (!last.length) say(root, words.picked(n)); });
    }
    s.on(root, 'change', e => { if (e.target === all) for (const b of boxes()) b.checked = all.checked; if (e.target.matches('[data-part="pick"], [data-part="all"]')) sync(); });
    s.on($(root, 'none'), 'click', () => { for (const b of boxes()) b.checked = false; sync(); all.focus({preventScroll: true}); });
    s.on($(root, 'act'), 'click', () => { last = picked().map(b => b.closest('tr')); act(last); for (const r of last) $(r, 'pick').checked = false; sync();
      s.stop(tell); $(root, 'result').textContent = words.done(last.length); say(root, words.done(last.length)); face(swap, 'done'); clock.open(); all.focus({preventScroll: true}); });
    s.on($(root, 'back'), 'click', () => { const rows = last; last = []; clock.close(); undo(rows); rows.forEach(r => flash(s, r)); sync(); all.focus({preventScroll: true}); });
    return {sync, destroy: s.destroy};
  }
  qfx.bulk = bulk;

  /* [M14] details beside the list. fill(face, row) writes one face. The panel is a <dialog> */
  /** Wide screen: the panel lies over the list and does not block it. Narrow screen: a modal dialog that fills the screen. */
  function side(root, {fill, narrow = '(max-width: 767px)'}) {
    const s = scope(), list = $(root, 'list'), panel = $(root, 'panel'), swap = $(root, 'swap'), small = matchMedia(narrow); let row = null, front = 'a', timer;
    const rows = () => [...list.querySelectorAll('[data-row]')], modal = () => panel.matches(':modal');
    function place() {
      s.stop(timer); if (panel.open && modal() === small.matches) return;
      panel.close(); if (small.matches) panel.showModal(); else panel.setAttribute('open', ''); panel.offsetWidth;
    }
    function open(next) {
      if (next === row) return;
      const first = !row; for (const r of rows()) r.setAttribute('aria-current', r === next); row = next;
      if (!first) front = front === 'a' ? 'b' : 'a';
      const target = swap.querySelector(`[data-face="${front}"]`); fill(target, next); face(swap, front);
      panel.inert = false; place(); panel.classList.add('is-open'); if (modal()) $(root, 'close').focus({preventScroll: true});     // showModal() finds nothing to focus while the panel is hidden
      say(root, target.textContent.trim().replace(/\s+/g, ' '));
    }
    function close() {
      if (!row) return; const back = row; row = null; back.setAttribute('aria-current', 'false'); panel.classList.remove('is-open');
      if (modal()) { timer = s.after(ms('--q-duration-control'), () => { panel.close(); back.focus({preventScroll: true}); }); return; }
      if (panel.contains(document.activeElement)) back.focus({preventScroll: true}); panel.inert = true;
    }
    function resize() { if (row) return place(); if (small.matches) { s.stop(timer); panel.close(); } else { place(); panel.inert = true; } }
    resize(); s.on(small, 'change', resize);
    s.on(list, 'click', e => { const r = e.target.closest('[data-row]'); if (r) open(r); });
    s.on(list, 'keydown', e => { const d = {ArrowUp: -1, ArrowDown: 1}[e.key], r = e.target.closest('[data-row]'); if (!d || !r) return; e.preventDefault(); const next = rows()[rows().indexOf(r) + d]; if (next) { next.focus(); if (row) open(next); } });
    s.on(root, 'keydown', e => { if (e.key === 'Escape' && row) { e.preventDefault(); close(); } });
    s.on(panel, 'cancel', e => { e.preventDefault(); close(); });              // the back gesture of a phone
    s.on(panel, 'close', () => { if (row && !panel.open) close(); });          // closed by the browser itself
    s.on($(root, 'close'), 'click', close); s.also(() => { if (modal()) panel.close(); });
    return {open, close, destroy: s.destroy};
  }
  qfx.side = side;

  /* [M15] edit in place. Enter or leaving the field saves, Escape gives the old value back */
  function edit(root, {save}) {
    const s = scope(), view = $(root, 'view'), text = $(root, 'text'), input = $(root, 'input'), swap = $(root, 'swap'); let open = false, busy = false, timer;
    function show(on) { open = on; view.hidden = on; input.hidden = !on; }
    function begin() { s.stop(timer); face(swap, 'rest'); input.value = text.textContent; show(true); input.focus({preventScroll: true}); input.select(); }
    function end(focus) { show(false); if (focus) view.focus({preventScroll: true}); }
    async function commit(focus) {
      if (!open || busy) return; const value = input.value.trim(); if (!value || value === text.textContent) return end(focus);
      busy = true; input.readOnly = true; let ok = true; try { await patient(s, () => save(value), () => face(swap, 'busy')); } catch { ok = false; }
      if (s.ended) return; busy = false; input.readOnly = false; face(swap, ok ? 'done' : 'fail'); say(root, shown(swap)); if (!ok) return input.focus();
      text.textContent = value; end(focus || document.activeElement === input); flash(s, view); timer = s.after(ms('--q-fx-note'), () => face(swap, 'rest'));
    }
    s.on(view, 'click', begin); s.on(input, 'blur', () => commit(false));
    s.on(input, 'keydown', e => { if (e.isComposing) return; if (e.key === 'Enter') { e.preventDefault(); commit(true); } if (e.key === 'Escape' && !busy) { e.preventDefault(); end(true); } });
    return {begin, commit, input, destroy: s.destroy};
  }
  qfx.edit = edit;
  /* [end] */
})();

/* fields. Load after 0-core.js. */
(() => {
  const {$, $$, face, ms, rise, say, scope, shown, still, travel} = qfx;

  /* [M16] a number steps. The new value is in the page at once, only its look slides one notch */
  function stepper(root, {onchange = () => {}} = {}) {
    const s = scope(), input = $(root, 'input'), show = $(root, 'show'), old = $(root, 'old'), less = $(root, 'less'), more = $(root, 'more'), min = Number(input.min), max = Number(input.max);
    let runs = [], timer, held = false; const halt = () => s.stop(timer);
    function set(next, slide = true) {
      const was = Number(show.textContent), value = Math.max(min, Math.min(max, Math.round(next) || 0)); input.value = value;
      for (const [b, edge] of [[less, value <= min], [more, value >= max]]) b.setAttribute('aria-disabled', edge);
      face($(root, 'swap'), value <= min ? 'min' : value >= max ? 'max' : 'rest');
      if (value === was) return false;
      runs.forEach(r => r.cancel()); runs = []; show.textContent = value;
      if (slide && !still()) { const d = value > was ? 10 : -10, time = {duration: ms('--q-duration-feedback'), easing: 'cubic-bezier(.16,1,.3,1)'}; old.textContent = was;
        runs = [show.animate([{opacity: 0, transform: `translateY(${d}px)`}, {opacity: 1, transform: 'none'}], time), old.animate([{opacity: 1, transform: 'none'}, {opacity: 0, transform: `translateY(${-d}px)`}], time)]; }
      onchange(value); return true;
    }
    const by = d => set(Number(input.value) + d);
    for (const [b, d] of [[less, -1], [more, 1]]) {
      s.on(b, 'pointerdown', e => { if (e.button) return; halt(); held = false; const again = wait => { timer = s.after(wait, () => { held = true; if (by(d)) again(80); }); }; again(400); });
      s.on(b, 'pointerup pointerleave pointercancel blur', halt); s.on(b, 'click', () => { if (held) { held = false; return; } by(d); });
    }
    s.on(input, 'keydown', e => { const d = {ArrowUp: 1, ArrowDown: -1, PageUp: 10, PageDown: -10}[e.key]; if (d) { e.preventDefault(); by(d); } });
    s.on(input, 'input', () => { if (input.value !== '') show.textContent = Math.round(input.value); });
    s.on(input, 'change', () => { const v = Number(input.value); show.textContent = ''; set(v, false); });
    set(Number(input.value), false); s.also(() => runs.forEach(r => r.cancel()));
    return {set, by, destroy: s.destroy};
  }
  qfx.stepper = stepper;

  /* [M17] show the password; rules and strength follow the text */
  function password(root, {rules}) {
    const s = scope(), input = $(root, 'input'), button = $(root, 'button'), bar = $(root, 'meter'), word = $(root, 'word'), marks = $$(root, 'rule'); let level = -1;
    function peek(open) { const {selectionStart: a, selectionEnd: b} = input; input.type = open ? 'text' : 'password'; button.setAttribute('aria-pressed', open); face(button.querySelector('.q-fx-swap'), open ? 'open' : 'shut');
      if (document.activeElement === input) input.setSelectionRange(a, b); }
    function check() {
      const passed = rules.map(r => r(input.value)); marks.forEach((m, i) => { m.dataset.ok = passed[i]; face(m.querySelector('.q-fx-swap'), passed[i] ? 'yes' : 'no'); });
      const now = input.value ? Math.max(1, passed.filter(Boolean).length) : 0; if (now === level) return; const first = level < 0; level = now;
      bar.dataset.level = now; face(word, now === 0 ? 'none' : now < 2 ? 'weak' : now < 4 ? 'fair' : 'good'); if (!first) say(root, shown(word));
    }
    s.on(button, 'pointerdown', e => { if (document.activeElement === input) e.preventDefault(); });   // the caret stays in the field
    s.on(button, 'click', () => peek(input.type === 'password')); s.on(input, 'input', check); if (input.form) s.on(input.form, 'submit', () => peek(false));
    check(); return {peek, check, input, destroy: s.destroy};
  }
  qfx.password = password;

  /* [M18] characters left */
  function counter(root, {max, words}) {
    const s = scope(), input = $(root, 'input'), out = $(root, 'count'), left = $(root, 'left'), ghost = $(root, 'ghost'), error = $(root, 'error'), go = $(root, 'go'); let zone = '';
    function check() {
      const n = [...input.value].length, rest = max - n, over = rest < 0; out.textContent = `${n} / ${max}`;
      const near = !over && rest <= max * .2; left.textContent = over || near ? words(rest) : ''; for (const el of [out, left]) { el.classList.toggle('is-near', near); el.classList.toggle('is-over', over); }
      const mark = document.createElement('mark'); mark.textContent = [...input.value].slice(max).join(''); ghost.replaceChildren([...input.value].slice(0, max).join(''), mark, '\u200b'); ghost.scrollTop = input.scrollTop;
      input.setAttribute('aria-invalid', over); error.classList.toggle('is-open', over); go.disabled = over;
      const now = over ? 'over' : rest <= 10 ? 'near' : ''; if (now !== zone) { zone = now; if (now) say(root, words(rest)); }
    }
    s.on(input, 'input', check); s.on(input, 'scroll', () => { ghost.scrollTop = input.scrollTop; }); check();
    return {check, input, destroy: s.destroy};
  }
  qfx.counter = counter;

  /* [M19] chips. Enter or comma adds; Backspace marks the last chip, then removes it */
  function chips(root, {max = 5, valid = () => true}) {
    const s = scope(), list = $(root, 'list'), input = $(root, 'input'), model = root.querySelector('template'), note = $(root, 'note');
    const live = () => [...list.querySelectorAll('.q-fx-chip:not(.is-gone)')], x = chip => chip.querySelector('button');
    function full() { const on = live().length >= max; input.disabled = on; face(note, on ? 'full' : 'rest'); }
    function add(value) {
      value = value.trim(); if (!value || live().length >= max) return false;
      const chip = model.content.firstElementChild.cloneNode(true); $(chip, 'text').textContent = value; x(chip).setAttribute('aria-label', `${x(chip).title} ${value}`);
      if (!valid(value, live().map(c => $(c, 'text').textContent))) { chip.classList.add('is-bad'); $(chip, 'why').hidden = false; }
      input.closest('li').before(chip); rise(chip, 'q-fx-rise--chip'); say(root, chip.textContent.trim()); full(); return true;
    }
    function remove(chip) {
      if (chip.classList.contains('is-gone')) return; const all = live(), next = all[all.indexOf(chip) + 1] ?? all[all.indexOf(chip) - 1], focus = chip.contains(document.activeElement);
      chip.classList.add('is-gone'); chip.inert = true; full(); if (focus) (next ? x(next) : input).focus({preventScroll: true});
      s.after(ms('--q-duration-feedback'), () => travel(list, () => chip.remove()));
    }
    const unmark = () => list.querySelector('.is-marked')?.classList.remove('is-marked');
    const take = () => { const kept = add(input.value); if (kept) input.value = ''; return kept; };
    s.on(input, 'keydown', e => {
      if (e.isComposing) return;
      if (['Enter', ','].includes(e.key)) { e.preventDefault(); take(); return unmark(); }
      const last = live().at(-1);
      if (e.key === 'Backspace' && !input.value && last) { if (last.classList.contains('is-marked')) remove(last); else last.classList.add('is-marked'); return; }
      if (e.key === 'ArrowLeft' && !input.selectionStart && last) { e.preventDefault(); x(last).focus(); } unmark();
    });
    s.on(input, 'blur', unmark);
    s.on(list, 'keydown', e => { const chip = e.target.closest('.q-fx-chip'); if (!chip) return; const all = live(), i = all.indexOf(chip);
      if (e.key === 'ArrowLeft' && i > 0) x(all[i - 1]).focus(); if (e.key === 'ArrowRight') (all[i + 1] ? x(all[i + 1]) : input).focus(); if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); remove(chip); } });
    s.on(list, 'click', e => { const chip = e.target.closest('.q-fx-chip'); if (chip && e.target.closest('button')) remove(chip); else if (e.target === list) input.focus(); });
    full(); return {add, remove, live, destroy: s.destroy};
  }
  qfx.chips = chips;

  /* [M20] a summary of errors that leads to each field. check(field) returns '' or the message */
  function errors(root, {check, title}) {
    const s = scope(), form = $(root, 'form'), box = $(root, 'summary'), list = $(root, 'list'), head = $(root, 'title'); let sent = false; box.dataset.fx = ''; box.inert = true;
    const fields = () => [...form.querySelectorAll('[data-field]')];
    function draw(field) { const why = check(field), out = document.getElementById(field.getAttribute('aria-describedby')); field.setAttribute('aria-invalid', !!why); if (why) out.firstElementChild.textContent = why; out.classList.toggle('is-open', !!why); return why; }
    function sum() {
      const bad = fields().filter(f => check(f)); if (bad.length) head.textContent = title(bad.length);
      const keep = new Set(bad.map(f => f.id)); for (const li of [...list.children]) if (!keep.has(li.dataset.for)) li.remove();
      for (const f of bad) if (![...list.children].some(li => li.dataset.for === f.id)) { const li = document.createElement('li'), a = document.createElement('a'); li.dataset.for = f.id; a.href = '#' + f.id; a.textContent = f.labels[0].textContent; li.append(a); list.append(li); }
      box.inert = !bad.length; box.classList.toggle('is-open', !!bad.length); return bad.length;
    }
    function send() { sent = true; fields().forEach(draw); const n = sum(); if (n) $(root, 'alert').focus({preventScroll: true}); else say(root, title(0)); return n; }
    s.on(form, 'submit', e => { e.preventDefault(); send(); });
    s.on(form, 'input', e => { if (sent && e.target.matches('[data-field]') && !check(e.target)) { draw(e.target); sum(); } }); s.on(form, 'focusout', e => { if (sent && e.target.matches('[data-field]')) { draw(e.target); sum(); } });
    s.on(list, 'click', e => { const a = e.target.closest('a'); if (!a) return; e.preventDefault(); const f = document.getElementById(a.hash.slice(1)); f.focus({preventScroll: true}); f.scrollIntoView({block: 'nearest', behavior: still() ? 'auto' : 'smooth'}); });
    return {send, sum, destroy: s.destroy};
  }
  qfx.errors = errors;
  /* [end] */
})();

/* confirm a risky action. Load after 0-core.js. */
(() => {
  const {$, face, ms, say, scope, shown, submit} = qfx;

  /* [M21] press and hold. A short press, or a click by assistive technology, calls ask() instead */
  function hold(root, {confirm = () => {}, ask}) {
    const s = scope(), button = $(root, 'button'), swap = $(root, 'swap'); let timer, back, since = 0, done = false;
    function finish() { since = 0; done = true; s.stop(timer); s.stop(back); button.classList.remove('is-holding'); button.disabled = true; face(swap, 'done'); say(root, shown(swap)); confirm(); }
    function press() { if (done || since) return; since = performance.now(); s.stop(back); button.classList.add('is-holding'); face(swap, 'holding'); timer = s.after(ms('--q-fx-hold'), finish); }
    function release(cancel) { if (!since) return; const time = performance.now() - since; since = 0; s.stop(timer); button.classList.remove('is-holding');
      if (time < 250 && cancel !== true) { face(swap, 'rest'); return ask(); } face(swap, 'hint'); back = s.after(ms('--q-fx-note'), () => face(swap, 'rest')); }
    s.on(button, 'pointerdown', e => { if (!e.button) press(); }); s.on(button, 'pointerup', release); s.on(button, 'pointerleave pointercancel blur', () => release(true));
    s.on(button, 'keydown', e => { if (e.key === 'Escape') return release(true); if (e.key !== ' ' && e.key !== 'Enter') return; e.preventDefault(); if (!e.repeat) press(); });
    s.on(button, 'keyup', e => { if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); release(); } });
    s.on(button, 'contextmenu', e => { if (since) e.preventDefault(); }); s.on(button, 'click', e => { if (!done && !e.detail) ask(); });
    return {press, release, finish, destroy: s.destroy};
  }
  qfx.hold = hold;

  /* [M22] type the name to delete */
  function typed(root, {name, work, done = () => {}}) {
    const s = scope(), dialog = $(root, 'dialog'), input = $(root, 'input'), go = $(root, 'button'), send = submit($(root, 'send'), {work});
    const check = () => { go.disabled = input.value.trim() !== name; };
    const open = () => { input.value = ''; check(); dialog.showModal(); input.focus(); };
    s.on($(root, 'open'), 'click', open); s.on($(root, 'cancel'), 'click', () => dialog.close()); s.on(input, 'input', check);
    s.on(input, 'keydown', e => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); if (!go.disabled) go.click(); } });
    const run = async () => { input.readOnly = true; const watch = () => { if (s.ended) return; if (go.hasAttribute('aria-busy')) return s.after(50, watch); input.readOnly = false; if (dialog.open && !root.classList.contains('is-failed')) { dialog.close(); done(); } }; s.after(50, watch); };
    s.on(go, 'click', run); s.also(() => { send.destroy(); input.readOnly = false; if (dialog.open) dialog.close(); });
    return {open, check, input, destroy: s.destroy};
  }
  qfx.typed = typed;
  /* [end] */
})();

/* saved, unsaved, loading. Load after 0-core.js. */
(() => {
  const {$, $$, face, flash, patient, rest, say, scope, shown, submit} = qfx;

  /* [M23] saved by itself. The host calls touch() on every input, run(work) for each save, offline(true / false) */
  function autosave(root) {
    const s = scope(), swap = $(root, 'swap'); let turn = 0, off = false, last;
    const show = name => { if (root.dataset.state === name) return; root.dataset.state = name; face(swap, name); };
    async function run(work, sign = 'busy') {
      last = work; const mine = ++turn; if (off) return show('off'); let ok = true;
      try { await patient(s, work, () => { if (mine === turn) show(sign); }); } catch { ok = false; }
      if (mine !== turn || s.ended) return;              // newer text is already being saved
      if (ok) { last = null; for (const t of $$(root, 'time')) t.textContent = new Date().toLocaleTimeString([], {hour: '2-digit', minute: '2-digit', hour12: false}); }
      show(ok ? 'done' : 'fail'); say(root, shown(swap));
    }
    function offline(on) { off = on; if (on) { turn++; if (last) { show('off'); say(root, shown(swap)); } } else if (last) run(last, 'sync'); }
    rest(s, root); s.also(() => { turn++; });
    return {run, offline, touch() { turn++; }, destroy: s.destroy};   // touch: a save still running no longer counts as the last one
  }
  qfx.autosave = autosave;

  /* [M24] unsaved changes */
  function unsaved(root, {save}) {
    const s = scope(), form = $(root, 'form'), bar = $(root, 'bar'), number = $(root, 'number'), send = submit(bar, {work: save}); let leave, asking;
    const value = f => f.type === 'checkbox' ? f.checked : f.value, fields = () => [...form.elements].filter(f => f.name); let first = new Map(fields().map(f => [f, value(f)]));
    const changed = () => fields().filter(f => value(f) !== first.get(f));
    function sync() { s.stop(leave); const n = changed().length; if (n) number.textContent = n; bar.classList.toggle('is-open', n > 0); bar.inert = !n; }
    s.on(form, 'input change', sync); s.on(form, 'submit', e => e.preventDefault());
    s.on($(root, 'reset'), 'click', () => { const all = changed(); for (const f of all) { if (f.type === 'checkbox') f.checked = first.get(f); else f.value = first.get(f); flash(s, f.closest('[data-line]')); } sync(); all[0]?.focus({preventScroll: true}); });
    s.on($(bar, 'button'), 'click', () => { const now = new Map(fields().map(f => [f, value(f)])); const watch = () => { if ($(bar, 'button').hasAttribute('aria-busy')) return s.after(50, watch); if (bar.classList.contains('is-failed')) return; first = now;
      if (changed().length) return sync(); leave = s.after(1500, () => { if (bar.contains(document.activeElement)) fields()[0].focus({preventScroll: true}); sync(); }); }; s.after(50, watch); });
    /** The host calls this when the user tries to leave: true = free to go. */
    function tryLeave() { if (!changed().length) return true; bar.classList.add('is-asking'); $(bar, 'button').focus({preventScroll: true}); s.stop(asking); asking = s.after(1200, () => bar.classList.remove('is-asking')); return false; }
    s.also(() => send.destroy()); sync(); return {sync, tryLeave, destroy: s.destroy};
  }
  qfx.unsaved = unsaved;

  /* [M25] failed to load, tries again by itself. waits = seconds before each new try */
  function retry(root, {load, waits = [8, 16, 30], word}) {
    const s = scope(), swap = $(root, 'swap'), clock = $(root, 'clock'); let n = 0, timer, busy = false;
    function count(left) { clock.textContent = word(left); if (left > 0) timer = s.after(1000, () => left > 1 ? count(left - 1) : run()); }
    async function run() {
      if (busy) return; busy = true; s.stop(timer); clock.textContent = word(-1); let ok = true; try { await load(); } catch { ok = false; } if (s.ended) return; busy = false;
      if (ok) { n = 0; face(swap, 'data'); return say(root, word('back')); } const was = swap.querySelector('[data-face="fail"]').classList.contains('is-on'); face(swap, 'fail'); if (!was) say(root, word('lost')); count(waits[n++] ?? 0);
    }
    s.on($(root, 'now'), 'click', run); return {run, destroy: s.destroy};
  }
  qfx.retry = retry;

  /* [M26] the skeleton gives way to the content in one step */
  function skeleton(root, {load, fill}) {
    const s = scope(), swap = $(root, 'swap'); let turn = 0;
    async function run() { const mine = ++turn; root.setAttribute('aria-busy', 'true'); face(swap, 'none'); const data = await patient(s, load, () => { if (mine === turn) face(swap, 'bones'); }); if (mine !== turn || s.ended) return; fill(data); root.setAttribute('aria-busy', 'false'); face(swap, 'data'); }
    return {run, destroy: s.destroy};
  }
  qfx.skeleton = skeleton;
  /* [end] */
})();

/* an AI assistant at work. Load after 0-core.js. */
(() => {
  const {$, $$, face, fold, ms, rest, rise, say, scope, shown} = qfx;

  /* [M27] steps of a long task. steps = [{name, work(signal) → short result}] */
  function trail(root, {steps, word}) {
    const s = scope(), list = $(root, 'list'), head = $(root, 'swap'), stop = $(root, 'stop'), model = root.querySelector('template'), folder = fold(root); let ctl;
    const rows = steps.map(step => { const li = model.content.firstElementChild.cloneNode(true); $(li, 'name').textContent = step.name; list.append(li); return li; });
    const mark = (li, state, note = '') => { li.dataset.state = state; face(li.querySelector('.q-fx-swap'), state); const out = $(li, 'note'); if (out.textContent !== note) { out.textContent = note; if (note) rise(out, 'q-fx-word'); } };
    async function run() {
      const mine = ctl = new AbortController(), t0 = performance.now(); folder.set(true); rows.forEach(r => mark(r, 'todo')); face(head, 'busy'); stop.classList.add('is-open'); let end = 'done';
      for (const [i, step] of steps.entries()) {
        mark(rows[i], 'busy'); say(root, step.name);
        try { mark(rows[i], 'done', await step.work(mine.signal)); } catch (e) { if (s.ended || ctl !== mine) return; end = mine.signal.aborted ? 'stop' : 'fail'; mark(rows[i], 'fail', mine.signal.aborted ? word.stopped : e.message); rows.slice(i + 1).forEach(r => mark(r, 'todo', word.skipped)); break; }
        if (s.ended || ctl !== mine) return;
      }
      if (stop.contains(document.activeElement)) $(root, 'button').focus({preventScroll: true});
      $(root, 'sum').textContent = word.sum(steps.length, Math.round((performance.now() - t0) / 1000)); stop.classList.remove('is-open'); face(head, end); say(root, shown(head)); if (end === 'done') folder.set(false);
    }
    s.on(stop, 'click', () => ctl?.abort()); s.also(() => { ctl?.abort(); folder.destroy(); }); rest(s, root); return {run, destroy: s.destroy};
  }
  qfx.trail = trail;

  /* [M28] thinking */
  function thought(root) {
    const s = scope(), swap = $(root, 'swap'), text = $(root, 'text'); let touched = false; const folder = fold(root, {onchange: () => { touched = true; }}); rest(s, root); s.also(folder.destroy);
    return { start() { touched = false; text.textContent = ''; face(swap, 'busy'); }, add(t) { const w = document.createElement('span'); w.textContent = t; text.append(w); rise(w, 'q-fx-word'); },
      end(label) { $(root, 'sum').textContent = label; face(swap, 'done'); say(root, label); if (!touched) folder.set(false); }, set: folder.set, destroy: s.destroy };
  }
  qfx.thought = thought;

  /* [M29] an answer that arrives in pieces. ask(add, signal) returns a promise */
  function stream(root, {ask}) {
    const s = scope(), box = $(root, 'box'), text = $(root, 'text'), button = $(root, 'button'), swap = $(root, 'swap'), jump = $(root, 'jump'), caret = $(root, 'caret'); let ctl, follow = true, last = 0;
    const leave = () => { follow = false; if (ctl) jump.classList.add('is-open'); };
    const end = () => box.scrollHeight - box.scrollTop - box.clientHeight < 8, down = () => { box.scrollTop = box.scrollHeight; };
    async function run() {
      const mine = ctl = new AbortController(); text.textContent = ''; follow = true; caret.hidden = false; box.setAttribute('aria-busy', 'true'); face(swap, 'stop'); jump.classList.remove('is-open');
      const add = t => { if (ctl !== mine || mine.signal.aborted) return; const w = document.createElement('span'); w.textContent = t; text.append(w); rise(w, 'q-fx-word'); if (follow) down(); else jump.classList.add('is-open'); };
      try { await ask(add, mine.signal); } catch {} if (s.ended || ctl !== mine) return; ctl = null; caret.hidden = true; text.textContent = text.textContent; box.setAttribute('aria-busy', 'false'); face(swap, 'again'); say(root, text.textContent);
    }
    const halt = () => ctl?.abort();
    s.on(button, 'click', () => ctl ? halt() : run()); s.on(root, 'keydown', e => { if (e.key === 'Escape' && ctl) { e.preventDefault(); halt(); } });
    s.on(box, 'wheel', e => { if (e.deltaY < 0 && box.scrollTop > 0) leave(); }, {passive: true});     // at once: the next piece must not pull the text back
    s.on(box, 'scroll', () => { const up = box.scrollTop < last; last = box.scrollTop; if (end()) { follow = true; jump.classList.remove('is-open'); } else if (up) leave(); });
    s.on(jump, 'click', () => { follow = true; down(); jump.classList.remove('is-open'); box.focus({preventScroll: true}); }); rest(s, root); s.also(halt); return {run, halt, destroy: s.destroy};
  }
  qfx.stream = stream;

  /* [M30] the assistant asks before it runs something. One question at a time */
  function approvals(root, {asks, run}) {
    const s = scope(), list = $(root, 'list'), model = root.querySelector('template'); let i = 0;
    function next() {
      const ask = asks[i++]; if (!ask) return; const card = model.content.firstElementChild.cloneNode(true), swap = $(card, 'swap'), body = $(card, 'body'); body.dataset.fx = ''; body.classList.add('is-open');
      for (const c of $$(card, 'command')) c.textContent = ask.command; list.append(card); rise(card, 'q-fx-rise'); say(root, `${shown(swap)} ${ask.command}`);
      const answer = async yes => { const focus = card.contains(document.activeElement); body.inert = true; body.classList.remove('is-open'); face(swap, yes ? 'busy' : 'no'); if (focus) list.focus({preventScroll: true});
        if (yes) { let note; try { note = await run(ask); } catch (e) { note = e.message; } if (s.ended) return; $(card, 'result').textContent = note; face(swap, 'done'); } say(root, shown(swap)); s.after(ms('--q-duration-control'), next); };
      s.on($(card, 'yes'), 'click', () => answer(true)); s.on($(card, 'no'), 'click', () => answer(false));
    }
    rest(s, root); return {start() { list.textContent = ''; i = 0; next(); }, destroy: s.destroy};
  }
  qfx.approvals = approvals;
  /* [end] */
})();
