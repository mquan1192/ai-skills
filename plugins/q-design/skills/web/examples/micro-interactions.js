/* Behaviour for micro-interactions.css. No dependency, no network. Each function takes the root element of one control and
   returns an object with destroy(), which removes its listeners, timers, observers and running animations, stops work that
   still runs and puts the markup back at rest: no busy sign, no half-open panel. What the user has already done stays.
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
  /** A failure: the optional part "error" opens (on = true) or closes; returns the words to announce. */
  function fault(root, on, text) { const why = $(root, 'error'); if (why && on && text) why.firstElementChild.textContent = text; why?.classList.toggle('is-open', on); return text || (why?.textContent.trim() ?? ''); }
  const shown = swap => swap.querySelector(':scope > .is-on')?.textContent.trim() ?? '';
  /** Announce through the control's own role="status" element; the same text twice is announced twice. */
  function say(root, text) { const out = $(root, 'status'); if (out) out.textContent = text && out.textContent === text ? text + '\u00a0' : text; }
  /** destroy() puts a swap back on the face it has now. */
  function reset(s, swap) { const first = swap.querySelector(':scope > .is-on')?.dataset.face; s.also(() => face(swap, first)); }
  Object.assign(qfx, {scope, ms, still, $, $$, face, shown, say, fault, reset});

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
  function flash(s, el) { el.classList.remove('q-fx-row-new'); el.offsetWidth; el.classList.add('q-fx-row-new');
    const off = () => { el.classList.remove('q-fx-row-new'); }; s.after(ms('--q-duration-highlight') + 100, off); s.also(off); }
  qfx.flash = flash;

  /* [M01 M02 M27 M28] open and fold */
  function fold(root, {onchange = () => {}} = {}) {
    const s = scope(), button = $(root, 'button'), body = $(root, 'body'), key = button.getAttribute('role') === 'switch' ? 'aria-checked' : 'aria-expanded';
    const isOpen = () => button.getAttribute(key) === 'true';
    function set(open) {
      if (!open && body.contains(document.activeElement)) button.focus({preventScroll: true});
      button.setAttribute(key, open); body.inert = !open; body.classList.toggle('is-open', open);
    }
    body.style.transition = 'none'; body.dataset.fx = ''; set(isOpen()); body.offsetWidth; body.style.transition = '';    // the first state is not played
    s.on(button, 'click', () => { set(!isOpen()); onchange(isOpen()); });
    s.also(() => { delete body.dataset.fx; body.inert = false; });       // as without script: the content is open
    return {set, isOpen, destroy: s.destroy};
  }
  qfx.fold = fold;

  /* [M09 M22 M24] a button: busy, then done */
  /** onend('done' | 'fail') runs after the look has changed. A part "error" opens with the
      message when the work fails. voice is the element that holds the status region. */
  function submit(root, {work, onend = () => {}, voice = root}) {
    const s = scope(), button = $(root, 'button'), swap = $(root, 'swap'), why = $(root, 'error') ?? $(voice, 'error'); let busy = false, timer;
    const failed = on => { root.classList.toggle('is-failed', on); why?.classList.toggle('is-open', on); };
    function rest() { if (busy) return; s.stop(timer); face(swap, 'rest'); failed(false); }
    async function run() {
      if (busy) return;
      busy = true; s.stop(timer); failed(false); button.setAttribute('aria-busy', 'true'); let end = 'done';
      try { await patient(s, work, () => face(swap, 'busy')); } catch { end = 'fail'; }
      if (s.ended) return;
      busy = false; button.removeAttribute('aria-busy'); failed(end === 'fail'); face(swap, end === 'done' ? 'done' : 'rest');
      say(voice, end === 'done' ? shown(swap) : why?.textContent.trim() ?? button.dataset.fail ?? '');
      if (end === 'done') timer = s.after(ms('--q-fx-note'), () => face(swap, 'rest')); onend(end);
      return end;
    }
    s.on(button, 'click', run); s.also(() => { busy = false; button.removeAttribute('aria-busy'); rest(); });
    return {run, rest, destroy: s.destroy};
  }
  qfx.submit = submit;
  /* [end] */
})();

/* open and fold (M01 and M02 are fold() in 0-core.js). Load after 0-core.js. */
(() => {
  const {$, face, ms, scope, still} = qfx;

  /* [M03] read more */
  function more(root, {closed = 72} = {}) {
    const s = scope(), button = $(root, 'button'), body = $(root, 'body'), swap = $(root, 'swap'), isOpen = () => button.getAttribute('aria-expanded') === 'true'; let timer;
    function set(open) {
      const from = body.offsetHeight; body.style.height = 'auto'; const full = body.scrollHeight;
      body.classList.remove('is-moving'); body.style.height = from + 'px'; body.offsetWidth;
      body.classList.add('is-moving'); body.classList.toggle('is-open', open); body.style.height = (open ? full : closed) + 'px';
      button.setAttribute('aria-expanded', open); face(swap, open ? 'open' : 'closed');
      s.stop(timer); timer = s.after(ms('--q-duration-disclosure') + 50, () => { body.classList.remove('is-moving'); if (open) body.style.height = 'auto'; });
      if (!open && body.getBoundingClientRect().top < 0) body.scrollIntoView({block: 'nearest', behavior: still() ? 'auto' : 'smooth'});
    }
    button.hidden = body.scrollHeight <= closed;         // a short text needs no button
    if (!button.hidden) { body.dataset.fx = ''; body.classList.toggle('is-open', isOpen()); if (!isOpen()) body.style.height = closed + 'px'; }
    s.on(button, 'click', () => set(!isOpen()));
    s.also(() => { delete body.dataset.fx; body.classList.remove('is-moving'); body.style.height = ''; });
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
    s.also(() => { for (const el of [...list.children]) if (el.classList.contains('is-gone')) el.remove(); });
    s.on(list, 'click', e => { const b = e.target.closest('[data-close]'); if (b) close(b.closest('.q-fx-leave')); });
    return {close, destroy: s.destroy};
  }
  qfx.notices = notices;
  /* [end] */
})();

/* copy, load, progress (M09 is submit() in 0-core.js). Load after 0-core.js. */
(() => {
  const {$, face, ms, reset, rest, rise, say, scope, shown} = qfx;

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
    s.also(() => { turn++; }); reset(s, swap);
    return {destroy: s.destroy};
  }
  qfx.copy = copy;

  /* [M06] download inside the button. start(report, signal) returns a promise; report(0..1) */
  function fetchFile(root, {start}) {
    const s = scope(), button = $(root, 'button'), stop = $(root, 'stop'), swap = $(root, 'swap'), part = $(root, 'part'), track = $(root, 'track'); let job, timer;
    function show(state) { button.dataset.state = state; button.setAttribute('aria-disabled', state === 'busy'); face(swap, state); stop.classList.toggle('is-open', state === 'busy'); if (track) track.hidden = state !== 'busy'; }
    const report = (mine, p) => { if (job !== mine) return; const n = Math.round(p * 100); button.style.setProperty('--q-fx-part', p); part.textContent = `${n} %`; track?.setAttribute('aria-valuenow', n); };
    async function run() {
      if (job) return;
      s.stop(timer); const mine = job = new AbortController(); report(mine, 0); show('busy'); say(root, button.dataset.begin ?? '');
      let end = 'done'; try { await start(p => report(mine, p), mine.signal); } catch { end = 'fail'; } if (mine.signal.aborted) end = 'rest';     // also when start() ignores the signal
      if (job !== mine) return;
      job = null; if (end !== 'done') button.style.setProperty('--q-fx-part', 0);
      if (stop.contains(document.activeElement)) button.focus({preventScroll: true});
      show(end); say(root, end === 'rest' ? button.dataset.end ?? '' : shown(swap)); if (end === 'done') timer = s.after(ms('--q-fx-note'), () => show('rest'));
    }
    s.on(button, 'click', run); s.on(stop, 'click', () => job?.abort());
    s.also(() => { const j = job; job = null; j?.abort(); button.style.setProperty('--q-fx-part', 0); show('rest'); });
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
      const show = state => { job.state = row.dataset.state = state; face(swap, state); const again = $(row, 'again'); if (again === document.activeElement) $(row, 'drop').focus({preventScroll: true}); again.hidden = state !== 'fail'; count(); };
      set(0); show('busy');
      try { await send(job.file, set, mine.signal); if (!mine.signal.aborted) show('done'); } catch { if (!mine.signal.aborted) show('fail'); }
      if (!s.ended && !mine.signal.aborted) say(root, `${job.file.name}: ${shown(swap)}`);
    }
    function add(files) {
      [...files].forEach((file, i) => {
        const row = model.content.firstElementChild.cloneNode(true), job = {file}; $(row, 'name').textContent = file.name;
        for (const b of [$(row, 'drop'), $(row, 'again')]) b.setAttribute('aria-label', `${b.title || b.textContent.trim()} ${file.name}`);
        jobs.set(row, job); list.append(row); rise(row, 'q-fx-rise', Math.min(i, 5) * ms('--q-stagger-step'));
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
    s.also(() => { jobs.forEach((j, row) => { j.abort?.abort(); if (j.state === 'busy') { jobs.delete(row); row.remove(); } }); zone.classList.remove('is-over'); count(); });
    count(); return {add, over: on => zone.classList.toggle('is-over', on), destroy: s.destroy};
  }
  qfx.uploads = uploads;

  /* [M08] a waiting bar becomes a progress bar */
  function job(root) {
    const s = scope(), track = $(root, 'track'), bar = $(root, 'bar'), swap = $(root, 'swap'), number = meter(root), first = root.dataset.state; let timer;
    const show = state => { root.dataset.state = state; face(swap, state); say(root, shown(swap)); };
    function wait() { s.stop(timer); bar.style.transform = ''; bar.classList.remove('is-meeting'); bar.classList.add('q-fx-pace'); track.removeAttribute('aria-valuenow'); show('wait'); }
    function set(p) {
      if (root.dataset.state !== 'busy') {
        const at = getComputedStyle(bar).transform; bar.style.transition = 'none'; bar.style.transform = at; bar.classList.remove('q-fx-pace');
        bar.offsetWidth; bar.style.transition = ''; bar.classList.add('is-meeting'); number(p); show('busy'); bar.style.transform = '';
        timer = s.after(ms('--q-duration-disclosure'), () => bar.classList.remove('is-meeting'));
      } else number(p);
    }
    function end(state) { s.stop(timer); bar.style.transform = ''; bar.classList.remove('is-meeting', 'q-fx-pace'); show(state); }
    rest(s, root); reset(s, swap);
    s.also(() => { bar.style.transform = ''; bar.classList.remove('is-meeting', 'q-fx-pace'); if (first) root.dataset.state = first; else delete root.dataset.state; });
    return {wait, set, end, destroy: s.destroy};
  }
  qfx.job = job;
  /* [end] */
})();

/* lists and tables. Load after 0-core.js. */
(() => {
  const {$, $$, face, fault, flash, ms, patient, reset, say, scope, shown, still, travel} = qfx;

  /* [M10 M13] one undo bar with a clock. It stops while the pointer or the keyboard focus is on it */
  function undoBar(s, bar, onend) {
    const line = $(bar, 'clock'); let left = 0, since = 0, timer, run;
    const go = () => { if (!left || since) return; since = performance.now(); run?.play(); timer = s.after(left, () => { const held = bar.contains(document.activeElement); close(); onend(held); }); };
    const wait = () => { if (!since) return; left -= performance.now() - since; since = 0; s.stop(timer); run?.pause(); };
    function close() { s.stop(timer); run?.cancel(); run = null; left = since = 0; bar.classList.remove('is-open'); }
    function open() {
      close(); left = ms('--q-fx-undo'); bar.classList.add('is-open');
      if (line && !still()) { run = line.animate({transform: ['scaleX(1)', 'scaleX(0)']}, {duration: left, fill: 'forwards'}); run.pause(); }
      if (!bar.matches(':hover')) go();
    }
    s.on(bar, 'pointerenter', wait); s.on(bar, 'pointerleave', () => { if (!bar.querySelector(':focus-visible')) go(); });
    s.on(bar, 'focusin', () => { if (bar.querySelector(':focus-visible')) wait(); }); s.on(bar, 'focusout', () => { if (!bar.matches(':hover')) go(); });
    s.also(close);
    return {open, close};
  }
  qfx.undoBar = undoBar;

  /* [M10] remove rows, one undo for all of them. The delete is final only when the clock ends: destroy() before that puts the rows back */
  /** label(rows) names what is gone, back(rows) what is there again; both are announced. commit(rows) may return a promise:
      when it fails the rows come back, and fail(rows) or the text of the part "error" is shown and announced. */
  function removable(root, {label, back: again = () => '', commit = () => {}, fail = () => ''}) {
    const s = scope(), list = $(root, 'list'), bar = $(root, 'undo'), text = $(root, 'label'); const gone = new Set(), sent = new Set();     // sent: commit() still runs
    const live = () => [...list.children].filter(r => !gone.has(r) && !sent.has(r));
    const show = rows => { for (const r of rows) { gone.delete(r); sent.delete(r); r.inert = false; r.classList.remove('is-gone'); } };
    const undo = undoBar(s, bar, async held => {
      const rows = [...gone]; gone.clear(); rows.forEach(r => sent.add(r)); if (held) (live()[0]?.querySelector('[data-remove]') ?? list).focus({preventScroll: true});
      let ok = true; try { await commit(rows); } catch { ok = false; } if (s.ended) return;
      if (ok) return rows.forEach(r => { sent.delete(r); r.remove(); });
      show(rows); for (const r of rows) flash(s, r); say(root, fault(root, true, fail(rows)) || again(rows));
      if (document.activeElement === list) rows[0].querySelector('[data-remove]').focus({preventScroll: true});     // focus waited on the list
    });
    function remove(row) {
      if (gone.has(row) || sent.has(row)) return; fault(root, false);
      const rows = live(), i = rows.indexOf(row), next = rows[i + 1] ?? rows[i - 1], focus = row.contains(document.activeElement);
      gone.add(row); text.textContent = label([...gone]); undo.open(); say(root, text.textContent);     // open first: a hidden button takes no focus
      if (focus) (next ? next.querySelector('[data-remove]') : $(root, 'back')).focus({preventScroll: true});
      row.classList.add('is-gone'); row.inert = true;
    }
    s.on(list, 'click', e => { const b = e.target.closest('[data-remove]'); if (b) remove(b.closest('.q-fx-leave')); });
    function back() { const rows = [...gone]; undo.close(); show(rows); return rows; }
    s.on($(root, 'back'), 'click', () => {
      const rows = back(); if (!rows.length) return;
      for (const r of rows) flash(s, r); say(root, again(rows));
      rows[0].querySelector('[data-remove]').focus({preventScroll: true});
    });
    s.also(() => { back(); show([...sent]); fault(root, false); });
    return {remove, destroy: s.destroy};
  }
  qfx.removable = removable;

  /* [M11] order by hand: pointer on the grip, Space + arrows on the grip, or the up / down buttons */
  function sort(list, {place, onchange = () => {}, status} = {}) {
    const s = scope(); let drag, lift;
    const at = el => [...list.children].indexOf(el);
    const tell = el => { if (status) status.textContent = place(el, at(el) + 1, list.children.length); };
    /** The first item cannot go up, the last not down: its button says so. */
    function ends() { const n = list.children.length - 1; for (const el of list.children) for (const b of el.querySelectorAll('[data-move]')) b.setAttribute('aria-disabled', at(el) === (Number(b.dataset.move) < 0 ? 0 : n)); }
    function move(el, to) {
      const from = at(el); to = Math.max(0, Math.min(list.children.length - 1, to));
      const focus = el.contains(document.activeElement) ? document.activeElement : null;
      travel(list, () => { if (to !== from) list.insertBefore(el, list.children[to > from ? to + 1 : to] ?? null); });
      focus?.focus({preventScroll: true}); if (to !== from) { ends(); onchange(); tell(el); }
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
    s.also(() => { drag = lift = null; list.classList.remove('is-sorting'); for (const el of list.children) { el.style.transform = ''; el.classList.remove('is-held', 'is-lifted', 'is-still'); el.querySelector('.q-fx-sort-grip')?.setAttribute('aria-pressed', 'false'); } });
    ends(); return {move, destroy: s.destroy};
  }
  qfx.sort = sort;

  /* [M12] rows travel to their new place. More than 20 rows change at once */
  /** tell(button, up) returns the sentence that is announced, such as "Sorted by date, newest first". */
  function sortable(root, {key, tell = () => ''}) {
    const s = scope(), body = $(root, 'rows');
    function by(button) {
      const th = button.closest('th'), up = th.getAttribute('aria-sort') !== 'ascending';
      for (const h of root.querySelectorAll('th[aria-sort]')) h.setAttribute('aria-sort', 'none'); th.setAttribute('aria-sort', up ? 'ascending' : 'descending');
      const order = [...body.children].sort((a, b) => { const x = key(a, button.dataset.sort), y = key(b, button.dataset.sort); return (typeof x === 'number' ? x - y : x.localeCompare(y)) * (up ? 1 : -1); });
      const change = () => body.append(...order); order.length > 20 ? change() : travel(body, change); say(root, tell(button, up));
    }
    s.on(root, 'click', e => { const b = e.target.closest('[data-sort]'); if (b) by(b); });
    return {by, destroy: s.destroy};
  }
  qfx.sortable = sortable;

  /* [M13] actions for the chosen rows. act(rows) does the work, undo(rows) takes it back; both may return a promise.
     When act fails the rows stay chosen, when undo fails the bar stays; words.fail(n, 'act' | 'undo') or the part "error" says so */
  function bulk(root, {act, undo, words}) {
    const s = scope(), bar = $(root, 'bar'), all = $(root, 'all'), number = $(root, 'number'), swap = $(root, 'swap'); let last = [], tell, busy = false;
    const boxes = () => $$(root, 'pick').filter(b => !b.closest('tr').hidden), picked = () => boxes().filter(b => b.checked);
    const clock = undoBar(s, bar, held => { last = []; if (held) all.focus({preventScroll: true}); }); reset(s, swap);
    function sync() {
      const n = picked().length, total = boxes().length; all.checked = n > 0 && n === total; all.indeterminate = n > 0 && n < total;
      for (const b of boxes()) b.closest('tr').setAttribute('aria-selected', b.checked);
      if (n) { clock.close(); last = []; face(swap, 'pick'); number.textContent = n; bar.classList.add('is-open'); } else if (!last.length) bar.classList.remove('is-open');
      s.stop(tell); tell = s.after(400, () => { if (!last.length) say(root, words.picked(n)); });
    }
    s.on(root, 'change', e => { if (e.target === all) for (const b of boxes()) b.checked = all.checked; if (e.target.matches('[data-part="pick"], [data-part="all"]')) sync(); });
    /** The choice cannot change while act() runs: its rows are the ones that will be cleared. */
    let held = []; const lock = on => { busy = on; if (on) held = [all, ...$$(root, 'pick')].filter(b => !b.disabled); for (const b of held) b.disabled = on; for (const n of ['act', 'none']) on ? $(root, n).setAttribute('aria-disabled', 'true') : $(root, n).removeAttribute('aria-disabled'); };
    const failed = (n, what) => { s.stop(tell); say(root, fault(root, true, words.fail?.(n, what))); };
    s.on($(root, 'none'), 'click', () => { if (busy) return; for (const b of boxes()) b.checked = false; sync(); all.focus({preventScroll: true}); });
    s.on($(root, 'act'), 'click', async () => {
      if (busy) return; const rows = picked().map(b => b.closest('tr')); if (!rows.length) return; s.stop(tell); fault(root, false); lock(true);
      let ok = true; try { await act(rows); } catch { ok = false; } if (s.ended) return; lock(false);
      if (!ok) return failed(rows.length, 'act');
      last = rows; for (const r of rows) $(r, 'pick').checked = false; sync();
      s.stop(tell); $(root, 'result').textContent = words.done(rows.length); say(root, words.done(rows.length)); face(swap, 'done'); clock.open(); all.focus({preventScroll: true});
    });
    s.on($(root, 'back'), 'click', async () => {
      const rows = last; if (!rows.length) return; last = []; clock.close(); fault(root, false); all.focus({preventScroll: true});
      let ok = true; try { await undo(rows); } catch { ok = false; } if (s.ended) return;
      if (!ok) { failed(rows.length, 'undo'); if (!picked().length) { last = rows; face(swap, 'done'); clock.open(); } return; }
      rows.forEach(r => flash(s, r)); sync(); s.stop(tell); say(root, words.back?.(rows.length) ?? '');
    });
    s.also(() => { lock(false); fault(root, false); });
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
      const side = !row ? front : front === 'a' ? 'b' : 'a', target = swap.querySelector(`[data-face="${side}"]`); fill(target, next);     // first: when it throws, nothing has changed
      for (const r of rows()) r.setAttribute('aria-current', r === next); row = next; front = side; face(swap, front);
      panel.inert = false; place(); panel.classList.add('is-open'); if (modal()) $(root, 'close').focus({preventScroll: true});     // showModal() finds nothing to focus while the panel is hidden
      say(root, [...target.querySelectorAll('*')].filter(el => !el.children.length).map(el => el.textContent.trim()).filter(Boolean).join(', '));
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
    s.on($(root, 'close'), 'click', close); reset(s, swap);
    s.also(() => { row = null; panel.close(); panel.classList.remove('is-open'); for (const r of rows()) r.setAttribute('aria-current', 'false'); });
    return {open, close, destroy: s.destroy};
  }
  qfx.side = side;

  /* [M15] edit in place. Enter or leaving the field saves, Escape gives the old value back */
  function edit(root, {save}) {
    const s = scope(), view = $(root, 'view'), text = $(root, 'text'), input = $(root, 'input'), swap = $(root, 'swap'); let open = false, busy = false, timer;
    function show(on) { open = on; view.hidden = on; input.hidden = !on; }
    function begin() { s.stop(timer); face(swap, 'rest'); input.value = text.textContent; show(true); input.focus({preventScroll: true}); input.select(); }
    function end(focus) { show(false); if (focus) view.focus({preventScroll: true}); }
    const quit = focus => { face(swap, 'rest'); end(focus); };       // nothing saved, so no word about saving stays
    async function commit(focus) {
      if (!open || busy) return; const value = input.value.trim(); if (!value || value === text.textContent) return quit(focus);
      busy = true; input.readOnly = true; let ok = true; try { await patient(s, () => save(value), () => face(swap, 'busy')); } catch { ok = false; }
      if (s.ended) return; busy = false; input.readOnly = false; face(swap, ok ? 'done' : 'fail'); say(root, shown(swap));
      const here = [input, document.body].includes(document.activeElement); if (!ok) { if (here) input.focus(); return; }   // the user may have moved on
      text.textContent = value; end(here && (focus || document.activeElement === input)); flash(s, view); timer = s.after(ms('--q-fx-note'), () => face(swap, 'rest'));
    }
    s.on(view, 'click', begin); s.on(input, 'blur', () => commit(false));
    s.on(input, 'keydown', e => { if (e.isComposing) return; if (e.key === 'Enter') { e.preventDefault(); commit(true); } if (e.key === 'Escape' && !busy) { e.preventDefault(); quit(true); } });
    reset(s, swap); s.also(() => { input.readOnly = false; show(false); });
    return {begin, commit, input, destroy: s.destroy};
  }
  qfx.edit = edit;
  /* [end] */
})();

/* fields. Load after 0-core.js. */
(() => {
  const {$, $$, face, ms, reset, rise, say, scope, shown, still, travel} = qfx;

  /* [M16] a number steps. The new value is in the page at once, only its look slides one notch */
  function stepper(root, {onchange = () => {}} = {}) {
    const s = scope(), input = $(root, 'input'), show = $(root, 'show'), old = $(root, 'old'), notch = show.parentElement, less = $(root, 'less'), more = $(root, 'more'), min = Number(input.min), max = Number(input.max);
    let runs = [], now = null, timer, settle, tell, held = false; const halt = () => s.stop(timer);
    const quiet = () => { s.stop(settle); runs.forEach(r => r.cancel()); runs = []; notch.classList.remove('is-sliding'); };
    function set(next, slide = true) {
      const was = now, value = Math.max(min, Math.min(max, Math.round(next) || 0)); input.value = now = value;
      for (const [b, edge] of [[less, value <= min], [more, value >= max]]) b.setAttribute('aria-disabled', edge);
      face($(root, 'swap'), value <= min ? 'min' : value >= max ? 'max' : 'rest');
      if (value === was) return false;
      quiet();
      if (slide && !still()) { const d = value > was ? 10 : -10, time = {duration: ms('--q-duration-feedback'), easing: getComputedStyle(root).getPropertyValue('--q-ease-enter').trim()}; show.textContent = value; old.textContent = was;
        notch.classList.add('is-sliding'); settle = s.after(time.duration, quiet);
        runs = [show.animate([{opacity: 0, transform: `translateY(${d}px)`}, {opacity: 1, transform: 'none'}], time), old.animate([{opacity: 1, transform: 'none'}, {opacity: 0, transform: `translateY(${-d}px)`}], time)]; }
      if (was !== null) onchange(value); return true;
    }
    const voice = () => { s.stop(tell); tell = s.after(400, () => say(root, now > min && now < max ? `${now}` : `${now}. ${shown($(root, 'swap'))}`)); };
    const edge = () => { s.stop(tell); if (now <= min || now >= max) voice(); };       // the field says its own number, but not why it stops
    /** The buttons do not hold the number, so it is said once the presses stop, with the reason at a limit. */
    const by = d => { const moved = set((input.value === '' ? now : Number(input.value)) + d); voice(); return moved; };
    for (const [b, d] of [[less, -1], [more, 1]]) {
      s.on(b, 'pointerdown', e => { if (e.button) return; halt(); held = false; const again = wait => { timer = s.after(wait, () => { held = true; if (by(d)) again(80); }); }; again(400); });
      s.on(b, 'pointerup pointerleave pointercancel blur', halt); s.on(b, 'click', e => { const used = held && e.detail; held = false; if (!used) by(d); });
      s.on(b, 'contextmenu', e => { if (held) e.preventDefault(); });
    }
    s.on(input, 'keydown', e => { const d = {ArrowUp: 1, ArrowDown: -1, PageUp: 10, PageDown: -10}[e.key]; if (d) { e.preventDefault(); set((input.value === '' ? now : Number(input.value)) + d); edge(); } });
    s.on(input, 'input', quiet); s.on(input, 'change', () => { set(input.value === '' ? now : Number(input.value), false); edge(); });
    set(Number(input.value), false); s.also(quiet);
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
    check(); s.also(() => peek(false));                     // never left readable
    return {peek, check, input, destroy: s.destroy};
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
    s.also(() => { ghost.textContent = ''; input.removeAttribute('aria-invalid'); error.classList.remove('is-open'); go.disabled = false; });
    return {check, input, destroy: s.destroy};
  }
  qfx.counter = counter;

  /* [M19] chips. Enter or comma adds; Backspace marks the last chip, then removes it */
  function chips(root, {max = 5, valid = () => true}) {
    const s = scope(), list = $(root, 'list'), input = $(root, 'input'), model = root.querySelector('template'), note = $(root, 'note');
    const live = () => [...list.querySelectorAll('.q-fx-chip:not(.is-gone)')], x = chip => chip.querySelector('button');
    function full() {
      const on = live().length >= max; if (on && document.activeElement === input) x(live().at(-1)).focus({preventScroll: true});     // a disabled field would drop the focus
      if (on && !input.disabled) say(root, note.querySelector('[data-face="full"]').textContent.trim()); input.disabled = on; face(note, on ? 'full' : 'rest');
    }
    function add(value) {
      value = value.trim(); if (!value || live().length >= max) return false;
      const chip = model.content.firstElementChild.cloneNode(true); $(chip, 'text').textContent = value; x(chip).setAttribute('aria-label', `${x(chip).title} ${value}`);
      const bad = !valid(value, live().map(c => $(c, 'text').textContent)); chip.classList.toggle('is-bad', bad); $(chip, 'why').hidden = !bad;
      input.closest('li').before(chip); rise(chip, 'q-fx-rise--chip'); say(root, bad ? `${value} ${$(chip, 'why').textContent.trim()}` : value); full(); return true;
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
    s.on(input, 'input', e => {                              // a pasted list, and phone keyboards that send no key for the comma
      if (e.isComposing || !input.value.includes(',')) return; const parts = input.value.split(','), tail = parts.pop(); input.value = '';
      while (parts.length && (!parts[0].trim() || add(parts[0]))) parts.shift(); input.value = [...parts, tail].join(',').trim(); unmark();
    });
    s.on(input, 'blur', unmark);
    s.on(list, 'keydown', e => { const chip = e.target.closest('.q-fx-chip'); if (!chip) return; const all = live(), i = all.indexOf(chip);
      if (e.key === 'ArrowLeft' && i > 0) x(all[i - 1]).focus(); if (e.key === 'ArrowRight') (all[i + 1] ? x(all[i + 1]) : input).focus(); if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); remove(chip); } });
    s.on(list, 'click', e => { const chip = e.target.closest('.q-fx-chip'); if (chip && e.target.closest('button')) remove(chip); else if (e.target === list) input.focus(); });
    s.also(() => { unmark(); for (const c of list.querySelectorAll('.q-fx-chip.is-gone')) c.remove(); });
    full(); return {add, remove, live, destroy: s.destroy};
  }
  qfx.chips = chips;

  /* [M20] a summary of errors that leads to each field. check(field) returns '' or the message */
  function errors(root, {check, title}) {
    const s = scope(), form = $(root, 'form'), box = $(root, 'summary'), list = $(root, 'list'), head = $(root, 'title'); let sent = false; box.dataset.fx = ''; box.inert = true;
    const fields = () => [...form.querySelectorAll('[data-field]')];
    /** aria-describedby may name a hint as well: the error element is the part "why", else the last one. */
    const place = field => { const all = (field.getAttribute('aria-describedby') ?? '').split(/\s+/).map(id => id && document.getElementById(id)).filter(Boolean); return all.find(el => el.dataset.part === 'why') ?? all.at(-1); };
    function draw(field) { const why = check(field), out = place(field); field.setAttribute('aria-invalid', !!why); if (why && out) out.firstElementChild.textContent = why; out?.classList.toggle('is-open', !!why); return why; }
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
    s.also(() => { box.classList.remove('is-open'); box.inert = true; list.textContent = '';
      for (const f of fields()) { f.removeAttribute('aria-invalid'); place(f)?.classList.remove('is-open'); } });
    return {send, sum, destroy: s.destroy};
  }
  qfx.errors = errors;
  /* [end] */
})();

/* confirm a risky action. Load after 0-core.js. */
(() => {
  const {$, face, fault, ms, patient, reset, say, scope, shown, still, submit} = qfx;

  /* [M21] press and hold. A short press, a click by assistive technology, and any press under reduced motion call ask() instead.
     confirm() may return a promise: "done" shows only after it. When it fails the button is back at rest and the part "error" or data-fail says why */
  function hold(root, {confirm = () => {}, ask}) {
    const s = scope(), button = $(root, 'button'), swap = $(root, 'swap'); let timer, back, since = 0, done = false;
    async function finish() {
      if (done) return; since = 0; done = true; s.stop(timer); s.stop(back); fault(root, false);
      button.classList.remove('is-holding'); button.setAttribute('aria-disabled', 'true'); button.setAttribute('aria-busy', 'true'); face(swap, 'rest');
      let ok = true; try { await patient(s, confirm, () => { if (swap.querySelector('[data-face="busy"]')) face(swap, 'busy'); }); } catch { ok = false; }
      if (s.ended) return; button.removeAttribute('aria-busy');
      if (ok) { face(swap, 'done'); say(root, shown(swap)); } else { done = false; button.removeAttribute('aria-disabled'); face(swap, 'rest'); say(root, fault(root, true, button.dataset.fail)); }
      return ok;
    }
    function press() { if (done || since || still()) return; fault(root, false); since = performance.now(); s.stop(back); button.classList.add('is-holding'); face(swap, 'holding'); timer = s.after(ms('--q-fx-hold'), finish); }
    function release(cancel) { if (!since) return; const time = performance.now() - since; since = 0; s.stop(timer); button.classList.remove('is-holding');
      if (time < 250 && cancel !== true) { face(swap, 'rest'); return ask(); } face(swap, 'hint'); say(root, shown(swap)); back = s.after(ms('--q-fx-note'), () => face(swap, 'rest')); }
    s.on(button, 'pointerdown', e => { if (!e.button) press(); }); s.on(button, 'pointerup', release); s.on(button, 'pointerleave pointercancel blur', () => release(true));
    s.on(button, 'keydown', e => { if (e.key === 'Escape') return release(true); if (still() || (e.key !== ' ' && e.key !== 'Enter')) return; e.preventDefault(); if (!e.repeat) press(); });
    s.on(button, 'keyup', e => { if (!still() && (e.key === ' ' || e.key === 'Enter')) { e.preventDefault(); release(); } });
    s.on(button, 'contextmenu', e => { if (since) e.preventDefault(); }); s.on(button, 'click', e => { if (!done && (!e.detail || still())) ask(); });
    reset(s, swap); s.also(() => { button.classList.remove('is-holding'); button.removeAttribute('aria-disabled'); button.removeAttribute('aria-busy'); fault(root, false); });
    return {press, release, finish, destroy: s.destroy};
  }
  qfx.hold = hold;

  /* [M22] type the name to delete */
  function typed(root, {name, work, done = () => {}}) {
    const s = scope(), dialog = $(root, 'dialog'), input = $(root, 'input'), go = $(root, 'button'), cancel = $(root, 'cancel'); let busy = false;
    const lock = on => { busy = on; input.readOnly = on; cancel.setAttribute('aria-disabled', on); };
    const send = submit($(root, 'send'), {work: () => { lock(true); return work(); }, onend: end => { lock(false); if (end === 'fail') return; dialog.close(); send.rest(); done(); }});
    const check = () => { go.disabled = input.value.trim() !== name; };
    const open = () => { input.value = ''; send.rest(); check(); dialog.showModal(); input.focus(); };
    s.on($(root, 'open'), 'click', open); s.on(cancel, 'click', () => { if (!busy) dialog.close(); }); s.on(input, 'input', check);
    s.on(dialog, 'cancel', e => { if (busy) e.preventDefault(); });            // a delete that runs cannot be called off
    s.on(input, 'keydown', e => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); if (!go.disabled) go.click(); } });
    s.also(() => { send.destroy(); lock(false); if (dialog.open) dialog.close(); });
    return {open, check, input, destroy: s.destroy};
  }
  qfx.typed = typed;
  /* [end] */
})();

/* saved, unsaved, loading. Load after 0-core.js. */
(() => {
  const {$, $$, face, flash, ms, patient, reset, rest, say, scope, shown, submit} = qfx;

  /* [M23] saved by itself. The host calls touch() on every input, run(work) for each save, offline(true / false) */
  function autosave(root) {
    const s = scope(), swap = $(root, 'swap'), first = root.dataset.state; let turn = 0, off = false, last;
    const show = name => { if (root.dataset.state === name) return; root.dataset.state = name; face(swap, name); };
    async function run(work, sign = 'busy') {
      last = work; const mine = ++turn; if (off) { if (root.dataset.state !== 'off') { show('off'); say(root, shown(swap)); } return; } let ok = true;
      try { await patient(s, work, () => { if (mine === turn) show(sign); }); } catch { ok = false; }
      if (mine !== turn || s.ended) return;              // newer text is already being saved
      if (ok) { last = null; for (const t of $$(root, 'time')) t.textContent = new Date().toLocaleTimeString([], {hour: '2-digit', minute: '2-digit', hour12: false}); }
      show(ok ? 'done' : 'fail'); say(root, shown(swap));
    }
    function offline(on) { off = on; if (on) { turn++; if (last) { show('off'); say(root, shown(swap)); } } else if (last) run(last, 'sync'); }
    rest(s, root); reset(s, swap); s.also(() => { turn++; if (first) root.dataset.state = first; else delete root.dataset.state; });
    return {run, offline, touch() { turn++; }, destroy: s.destroy};   // touch: a save still running no longer counts as the last one
  }
  qfx.autosave = autosave;

  /* [M24] unsaved changes */
  function unsaved(root, {save}) {
    const s = scope(), form = $(root, 'form'), bar = $(root, 'bar'), number = $(root, 'number'), label = $(root, 'label'); let leave, asking, taken;
    const tick = f => f.type === 'checkbox' || f.type === 'radio', value = f => tick(f) ? f.checked : f.type === 'select-multiple' ? [...f.options].map(o => Number(o.selected)).join('') : f.value, fields = () => [...form.elements].filter(f => f.name), all = () => new Map(fields().map(f => [f, value(f)])); let first = all();
    const changed = () => fields().filter(f => value(f) !== first.get(f)), count = () => new Set(changed().map(f => f.type === 'radio' ? f.name : f)).size;     // one group of radio buttons is one change
    const put = (f, v) => { if (tick(f)) f.checked = v; else if (f.type === 'select-multiple') [...f.options].forEach((o, i) => { o.selected = v[i] === '1'; }); else f.value = v; };
    const send = submit(bar, {voice: root, work: () => { taken = all(); return save(); }, onend: end => { if (end === 'fail') return; first = taken; if (changed().length) return sync();
      leave = s.after(ms('--q-fx-note') * .75, () => { if (bar.contains(document.activeElement)) fields()[0].focus({preventScroll: true}); sync(); }); }});
    function sync() {
      s.stop(leave); const n = count(), was = bar.classList.contains('is-open'); if (n) number.textContent = n; send.rest();
      bar.classList.toggle('is-open', n > 0); bar.inert = !n; if (n && !was && label) say(root, label.textContent.trim());
    }
    s.on(form, 'input change', sync); s.on(form, 'submit', e => e.preventDefault());
    s.on($(root, 'reset'), 'click', () => { const old = changed(); for (const f of old) put(f, first.get(f));
      for (const line of new Set(old.map(f => f.closest('[data-line]')))) if (line) flash(s, line); (old.find(f => f.type !== 'radio' || f.checked) ?? old[0])?.focus({preventScroll: true}); sync(); });
    /** The host calls this when the user tries to leave: true = free to go. */
    function tryLeave() { if (!changed().length) return true; bar.classList.add('is-asking'); $(bar, 'button').focus({preventScroll: true}); s.stop(asking); asking = s.after(ms('--q-fx-note') * .75, () => bar.classList.remove('is-asking')); return false; }
    s.also(() => { send.destroy(); bar.classList.remove('is-open', 'is-asking'); bar.inert = true; }); sync(); return {sync, tryLeave, destroy: s.destroy};
  }
  qfx.unsaved = unsaved;

  /* [M25] failed to load, tries again by itself. waits = seconds before each new try */
  function retry(root, {load, waits = [8, 16, 30], word}) {
    const s = scope(), swap = $(root, 'swap'), clock = $(root, 'clock'); let n = 0, timer, busy = false;
    function count(left) { clock.textContent = word(left); if (left > 0) timer = s.after(1000, () => left > 1 ? count(left - 1) : run()); }
    async function run() {
      if (busy) return; busy = true; s.stop(timer); clock.textContent = word(-1); let ok = true; try { await load(); } catch { ok = false; } if (s.ended) return; busy = false;
      if (ok) { const here = swap.contains(document.activeElement); n = 0; face(swap, 'data'); if (here) { swap.tabIndex = -1; swap.focus({preventScroll: true}); } return say(root, word('back')); } const was = swap.querySelector('[data-face="fail"]').classList.contains('is-on'); face(swap, 'fail'); if (!was) say(root, word('lost')); count(waits[n++] ?? 0);
    }
    s.on($(root, 'now'), 'click', run); s.also(() => { clock.textContent = ''; }); return {run, destroy: s.destroy};
  }
  qfx.retry = retry;

  /* [M26] the skeleton gives way to the content in one step */
  function skeleton(root, {load, fill}) {
    const s = scope(), swap = $(root, 'swap'); let turn = 0; reset(s, swap); s.also(() => { turn++; root.removeAttribute('aria-busy'); });
    /** true = the content is shown; false = load() or fill() failed and the face "fail" is shown. */
    async function run() {
      const mine = ++turn; root.setAttribute('aria-busy', 'true'); face(swap, 'none'); let data, ok = true;
      try { data = await patient(s, load, () => { if (mine === turn) face(swap, 'bones'); }); } catch { ok = false; }
      if (mine !== turn || s.ended) return;
      if (ok) try { await fill(data); } catch (e) { ok = false; console.error(e); } if (mine !== turn || s.ended) return;
      root.removeAttribute('aria-busy'); face(swap, ok ? 'data' : 'fail'); if (!ok) say(root, shown(swap)); return ok;
    }
    return {run, destroy: s.destroy};
  }
  qfx.skeleton = skeleton;
  /* [end] */
})();

/* an AI assistant at work. Load after 0-core.js. */
(() => {
  const {$, $$, face, fold, ms, reset, rest, rise, say, scope, shown} = qfx;

  /* [M27] steps of a long task. steps = [{name, work(signal) → short result}] */
  function trail(root, {steps, word}) {
    const s = scope(), list = $(root, 'list'), head = $(root, 'swap'), stop = $(root, 'stop'), model = root.querySelector('template'), folder = fold(root); let ctl;
    const rows = steps.map(step => { const li = model.content.firstElementChild.cloneNode(true); $(li, 'name').textContent = step.name; list.append(li); return li; });
    const mark = (li, state, note = '') => { li.dataset.state = state; face(li.querySelector('.q-fx-swap'), state); const out = $(li, 'note'); if (out.textContent !== note) { out.textContent = note; if (note) rise(out, 'q-fx-word'); } };
    async function run() {
      const before = ctl, mine = ctl = new AbortController(), t0 = performance.now(); before?.abort(); folder.set(true); rows.forEach(r => mark(r, 'todo')); face(head, 'busy'); stop.classList.add('is-open'); let end = 'done';
      for (const [i, step] of steps.entries()) {
        mark(rows[i], 'busy'); say(root, step.name);
        try { mark(rows[i], 'done', await step.work(mine.signal)); } catch (e) { if (s.ended || ctl !== mine) return; end = mine.signal.aborted ? 'stop' : 'fail'; mark(rows[i], 'fail', mine.signal.aborted ? word.stopped : e?.message); rows.slice(i + 1).forEach(r => mark(r, 'todo', word.skipped)); break; }
        if (s.ended || ctl !== mine) return;
        if (mine.signal.aborted && i < steps.length - 1) { end = 'stop'; rows.slice(i + 1).forEach(r => mark(r, 'todo', word.skipped)); break; }     // the step did not listen to the signal
      }
      if (stop.contains(document.activeElement)) $(root, 'button').focus({preventScroll: true});
      $(root, 'sum').textContent = word.sum(steps.length, Math.round((performance.now() - t0) / 1000)); stop.classList.remove('is-open'); face(head, end); say(root, shown(head)); if (end === 'done') folder.set(false);
    }
    s.on(stop, 'click', () => ctl?.abort()); reset(s, head); s.also(() => { ctl?.abort(); folder.destroy(); rows.forEach(li => li.remove()); stop.classList.remove('is-open'); }); rest(s, root); return {run, destroy: s.destroy};
  }
  qfx.trail = trail;

  /* [M28] thinking */
  function thought(root) {
    const s = scope(), swap = $(root, 'swap'), text = $(root, 'text'); let touched = false; const folder = fold(root, {onchange: () => { touched = true; }}); rest(s, root); s.also(folder.destroy); reset(s, swap);
    return { start() { touched = false; text.textContent = ''; face(swap, 'busy'); }, add(t) { const w = document.createElement('span'); w.textContent = t; text.append(w); rise(w, 'q-fx-word'); },
      end(label) { $(root, 'sum').textContent = label; face(swap, 'done'); say(root, label); if (!touched) folder.set(false); }, set: folder.set, destroy: s.destroy };
  }
  qfx.thought = thought;

  /* [M29] an answer that arrives in pieces. ask(add, signal) returns a promise */
  function stream(root, {ask}) {
    const s = scope(), box = $(root, 'box'), text = $(root, 'text'), button = $(root, 'button'), swap = $(root, 'swap'), jump = $(root, 'jump'), caret = $(root, 'caret'), why = $(root, 'error'); let ctl, follow = true, last = 0;
    const leave = () => { follow = false; if (ctl) jump.classList.add('is-open'); };
    const end = () => box.scrollHeight - box.scrollTop - box.clientHeight < 8, down = () => { box.scrollTop = box.scrollHeight; };
    async function run() {
      const mine = ctl = new AbortController(); text.textContent = ''; follow = true; caret.hidden = false; why?.classList.remove('is-open'); let failed = false; box.setAttribute('aria-busy', 'true'); face(swap, 'stop'); jump.classList.remove('is-open');
      const add = t => { if (ctl !== mine || mine.signal.aborted) return; const w = document.createElement('span'); w.textContent = t; text.append(w); rise(w, 'q-fx-word'); if (follow) down(); else jump.classList.add('is-open'); };
      try { await ask(add, mine.signal); } catch { failed = !mine.signal.aborted; } if (s.ended || ctl !== mine) return;
      ctl = null; caret.hidden = true; text.textContent = text.textContent; box.removeAttribute('aria-busy'); face(swap, 'again'); why?.classList.toggle('is-open', failed);
      say(root, failed && why ? `${text.textContent} ${why.textContent.trim()}` : text.textContent);
    }
    const halt = () => ctl?.abort();
    s.on(button, 'click', () => ctl ? halt() : run()); s.on(root, 'keydown', e => { if (e.key === 'Escape' && ctl) { e.preventDefault(); halt(); } });
    s.on(box, 'wheel', e => { if (e.deltaY < 0 && box.scrollTop > 0) leave(); }, {passive: true});     // at once: the next piece must not pull the text back
    s.on(box, 'scroll', () => { const up = box.scrollTop < last; last = box.scrollTop; if (end()) { follow = true; jump.classList.remove('is-open'); } else if (up) leave(); });
    s.on(jump, 'click', () => { follow = true; down(); jump.classList.remove('is-open'); box.focus({preventScroll: true}); }); rest(s, root); reset(s, swap);
    s.also(() => { halt(); ctl = null; caret.hidden = true; box.removeAttribute('aria-busy'); jump.classList.remove('is-open'); }); return {run, halt, destroy: s.destroy};
  }
  qfx.stream = stream;

  /* [M30] the assistant asks before it runs something. One question at a time */
  function approvals(root, {asks, run}) {
    const s = scope(), list = $(root, 'list'), model = root.querySelector('template'); let i = 0, turn = 0;
    function next(before = '') {                           // the last result and the next question are one announcement
      const ask = asks[i++]; if (!ask) return say(root, before); const card = model.content.firstElementChild.cloneNode(true), swap = $(card, 'swap'), body = $(card, 'body'); body.dataset.fx = ''; body.classList.add('is-open');
      for (const c of $$(card, 'command')) c.textContent = ask.command; list.append(card); rise(card, 'q-fx-rise'); say(root, `${before ? before + '. ' : ''}${shown(swap)} ${ask.command}`);
      const mine = turn, answer = async yes => { const focus = card.contains(document.activeElement); body.inert = true; body.classList.remove('is-open'); face(swap, yes ? 'busy' : 'no'); if (focus) list.focus({preventScroll: true});
        if (yes) { let note, end = 'done'; try { note = await run(ask); } catch (e) { note = e?.message; end = 'fail'; } if (s.ended || mine !== turn) return; if (note) $(card, end === 'done' ? 'result' : 'why').textContent = note; face(swap, end); } s.after(ms('--q-duration-control'), () => { if (mine === turn) next(shown(swap)); }); };
      s.on($(card, 'yes'), 'click', () => answer(true)); s.on($(card, 'no'), 'click', () => answer(false));
    }
    rest(s, root); s.also(() => { list.textContent = ''; }); return {start() { turn++; list.textContent = ''; i = 0; next(); }, destroy: s.destroy};
  }
  qfx.approvals = approvals;
  /* [end] */
})();
