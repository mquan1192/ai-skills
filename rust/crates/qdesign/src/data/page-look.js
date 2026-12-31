// What a reader meets on a web page: contrast of the shown text, controls without a name, the way of the Tab key, text at
// 150 %. Read by render_check.rs together with deck-look.js (`look`); runs in the measured copy of the page only.
var skipOnPage = 'script,style,title,desc,template,noscript,option,[aria-hidden="true"],[inert],:disabled,[aria-disabled="true"],label:has(:disabled)';
var CAP = 40;
/** So many texts of one look are measured at three points a line; the others of that look in the middle. */
var ALIKE = 20;

// ---------------------------------------------------------------------------------------------- open shadow roots
/** The element above a node as the page is painted: of a slotted one its slot, of the top of a shadow root its host. */
function upOf(n) { return n.assignedSlot || n.parentElement || (n.getRootNode() || {}).host || null; }
/** What an element holds as the page is painted: a shadow root stands in for the children, a slot shows what it was given. */
function within(e) {
  if (e.shadowRoot) { return e.shadowRoot.childNodes; }
  var given = e.tagName === 'SLOT' ? e.assignedNodes({ flatten: true }) : [];
  return given.length ? given : e.childNodes;
}
/** Every element below `root`, open shadow roots included, in the order of the Tab key. */
function everything(root) {
  var out = [];
  (function go(e) { [].forEach.call(within(e), function (k) { if (k.nodeType === 1) { out.push(k); go(k); } }); })(root);
  return out;
}
function textsOf(root) {
  var out = [];
  (function go(e) { [].forEach.call(within(e), function (k) { if (k.nodeType === 3) { out.push(k); } else if (k.nodeType === 1) { go(k); } }); })(root);
  return out;
}
function closestUp(e, what) {
  for (var got; e; e = e.getRootNode().host) { got = e.closest(what); if (got) { return got; } }
  return null;
}
function holds(e, inner) {
  if (e.contains(inner)) { return true; }
  for (; inner; inner = upOf(inner)) { if (inner === e) { return true; } }
  return false;
}
/** document.elementsFromPoint names the host only; its shadow root says what lies there and between which others. */
function stackAt(x, y) {
  var out = document.elementsFromPoint(x, y).slice(), asked = [];
  for (var i = 0; i < out.length; i++) {
    var root = out[i].shadowRoot;
    if (!root || asked.indexOf(root) >= 0) { continue; }
    asked.push(root);
    var at = i - 1;
    root.elementsFromPoint(x, y).forEach(function (k) {
      var old = out.indexOf(k);
      if (old >= 0) { at = Math.max(at, old); } else { out.splice(++at, 0, k); }
    });
    i = -1;
  }
  return withRows(out, x, y);
}

function tagName(e) {
  var n = e.tagName.toLowerCase(), c = e.getAttribute('class');
  return e.id ? n + '#' + e.id : c && c.trim() ? n + '.' + c.trim().split(/\s+/)[0] : n;
}
/** Where the element of a text stands in a stack. A slot, or an element with display:contents, has no box: the next one above has it. */
function placeIn(stack, e) {
  for (var at; e; e = upOf(e)) {
    at = stack.indexOf(e);
    if (at >= 0 || getComputedStyle(e).display !== 'contents') { return at; }
  }
  return -1;
}
/** The element, and the nearest one above it that has a name of its own. */
function where(e) {
  var up = upOf(e);
  while (up && !up.id && !up.getAttribute('class') && !up.shadowRoot && !/^(HEADER|NAV|MAIN|FOOTER|FORM|DIALOG|ASIDE)$/.test(up.tagName)) { up = upOf(up); }
  return tagName(e) + (up && up.tagName !== 'BODY' && up.tagName !== 'HTML' ? ' in ' + tagName(up) : '');
}
function shown(e) {
  // the content of a closed <details> has a size, too
  return getComputedStyle(e).visibility === 'visible' && (!e.checkVisibility || e.checkVisibility()) && [].some.call(e.getClientRects(), function (r) { return r.width > 0 || r.height > 0; });
}
function pinned(e) {
  for (; e; e = upOf(e)) { if (/fixed|sticky/.test(getComputedStyle(e).position)) { return true; } }
  return false;
}

// ---------------------------------------------------------------------------------------------- contrast
/** What stands in a field: its value, or the grey words of the placeholder. */
function fieldRuns(root, skip, cut) {
  var runs = [];
  everything(root).forEach(function (e) {
    if (e.tagName !== 'INPUT' && e.tagName !== 'TEXTAREA') { return; }
    var t = e.type === 'password' ? '' : e.value || e.placeholder || '';
    if (!t.trim() || closestUp(e, skip) || /^(checkbox|radio|range|color|file|image|hidden)$/.test(e.type) || !shown(e)) { return; }
    var s = getComputedStyle(e), words = e.value ? s : getComputedStyle(e, '::placeholder'), own = e.value ? 1 : Number(words.opacity);
    runs.push({ e: e, s: words, svg: false, t: cut(t), full: t, rects: [e.getBoundingClientRect()], px: parseFloat(words.fontSize), own: own, field: true });
  });
  return runs;
}
function linesOf(node) {
  var range = document.createRange(); range.selectNodeContents(node);
  return [].filter.call(range.getClientRects(), function (b) { return b.width > 1 && b.height > 1; });
}
/** The lines of a text, after it was brought into the window. */
function bring(r) {
  function lines() { return r.field ? [r.e.getBoundingClientRect()] : linesOf(r.node); }
  function outside(b) { var y = b[0] ? b[0].top + b[0].height / 2 : 0; return y < 0 || y > innerHeight - 1; }
  var got = lines();
  if (outside(got)) {
    r.e.scrollIntoView({ behavior: 'instant', block: 'center', inline: 'nearest' }); got = lines();
    if (outside(got) && got[0]) { window.scrollBy({ top: got[0].top - innerHeight / 2, behavior: 'instant' }); got = lines(); }
  }
  return got;
}
var EXTREMES = [[255, 255, 255, 1], [0, 0, 0, 1]];
/** The layers of a background-image, the upper one first: the colours of a gradient, or white and black for a picture. */
function imageLayers(s, colour) {
  var depth = 0, parts = [''], places = s.backgroundSize.split(',');
  s.backgroundImage.split('').forEach(function (c) {
    if (c === ',' && !depth) { parts.push(''); return; }
    depth += c === '(' ? 1 : c === ')' ? -1 : 0; parts[parts.length - 1] += c;
  });
  return parts.map(function (part, i) {
    var found = /gradient\(/.test(part) && part.match(/(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\([^()]*\)/g);
    if (!found) { return { any: EXTREMES, why: 'a picture' }; }
    var size = (places[i % places.length] || '').trim(), all = found.map(colour);
    // a strip or a pattern leaves the ground below it visible
    return /^(auto|cover|100% 100%|100%|auto auto)$/.test(size) ? { any: all, why: 'a gradient' } : { maybe: all, why: 'a gradient' };
  });
}
/** Boxes that ::before or ::after draws at a point: a sure one lies behind the text and covers the point. */
function drawn(e, r, x, y, colour) {
  var got = [], own = getComputedStyle(e).position !== 'static', b = e.getBoundingClientRect(), lifted = false, up;
  for (up = r.e; up && up !== e; up = upOf(up)) { lifted = lifted || getComputedStyle(up).position !== 'static'; }
  ['::before', '::after'].forEach(function (which) {
    var s = getComputedStyle(e, which);
    if (s.content === 'none' || s.content === 'normal' || s.display === 'none' || s.opacity < 0.02 || !/absolute|fixed/.test(s.position)) { return; }
    var w = parseFloat(s.width), h = parseFloat(s.height), m = new DOMMatrix(s.transform === 'none' ? '' : s.transform), known = own && !m.b && !m.c;
    if (w * m.a < 9 || h * m.d < 9) { return; }
    if (known) {
      var from = s.transformOrigin.split(' ').map(parseFloat), left = b.left + parseFloat(s.left) + from[0] * (1 - m.a) + m.e, top = b.top + parseFloat(s.top) + from[1] * (1 - m.d) + m.f;
      if (x < left || x > left + w * m.a || y < top || y > top + h * m.d) { return; }
    }
    var c = colour(s.backgroundColor).slice(), behind = known && s.opacity > 0.98 && (s.zIndex < 0 || lifted);
    if (s.backgroundImage !== 'none') {
      imageLayers(s, colour).forEach(function (l) { got.push(behind ? l : { maybe: l.any || l.maybe, why: 'a box drawn by CSS' }); });
    }
    c[3] *= s.opacity;
    if (c[3] > 0.02) { got.push(behind ? { one: c } : { maybe: [c], why: 'a box drawn by CSS' }); }
  });
  return got;
}
/** The colour below everything: of <html>, else of <body>, else what the browser paints in this colour scheme. */
function canvasColour(colour) {
  var d = document.documentElement, probe = document.createElement('i');
  probe.style.cssText = 'position:absolute;background:Canvas'; d.appendChild(probe);
  var back = colour(getComputedStyle(probe).backgroundColor); d.removeChild(probe);
  [document.body, d].forEach(function (e) {
    var c = e && colour(getComputedStyle(e).backgroundColor);
    if (c && c[3] > 0.98) { back = c; }
  });
  return back;
}
/** How much of an element shows: an ornament or a closed dialog is often a child of something transparent. */
function opacityOf(e) {
  for (var a = 1; e; e = upOf(e)) { a *= getComputedStyle(e).opacity; }
  return a;
}
/** Contrast of one text at up to 12 points. `sure` is lost on a gradient, a picture or a box of ::before. */
function onPage(r, page, c, out) {
  // first into the window: what appears on scrolling is transparent before
  var bad = null, unsure = null, blend = false, up, rects = bring(r);
  r.alpha = r.own || 1;
  for (up = r.e; up; up = upOf(up)) {
    var u = getComputedStyle(up);
    r.alpha *= u.opacity;
    if (/fixed|sticky/.test(u.position)) { r.fixed = true; }
    if (u.mixBlendMode !== 'normal' || /invert|hue|bright|contrast|gray|sepia/.test(u.filter)) { blend = true; }
  }
  r.fixed = !!r.fixed;
  if (r.alpha < 0.02) { return; }
  // the browser looks through the whole page for every point: of many texts that look the same, one point is enough
  var looks = page.looks = page.looks || {}, look = page.still ? '' : where(r.e) + r.s.color, plain = (looks[look] || 0) >= ALIKE;
  rects.slice(0, 4).forEach(function (b) {
    (plain ? [0.5] : [0.5, 0.15, 0.85]).forEach(function (f) {
      if (page.still && r.seen) { return; }
      var x = b.left + b.width * f, y = b.top + b.height / 2, stack = stackAt(x, y), at = placeIn(stack, r.e);
      if (at < 0) { return; }
      if (stack.slice(0, at).some(function (o) {
        var p = c.paint(o); return p && (p === 'picture' || p[3] > 0.6) && !holds(o, r.e) && !holds(r.e, o) && opacityOf(o) > 0.6;
      })) { return; }
      r.seen = true;
      if (page.still) { return; }
      var paintOf = r.svg ? r.s.fill : r.s.webkitTextFillColor || r.s.color;
      if (paintOf.indexOf('url') === 0) { return; }
      var fore = c.colour(paintOf).slice(), layers = [], sure = !blend, why = blend ? 'a blend or a filter' : '', open = true;
      if (fore[3] < 0.02) { return; }
      fore[3] *= r.alpha;
      for (var i = r.svg ? at + 1 : at; i < stack.length && open; i++) {
        var o = stack[i];
        if (!holds(o, r.e) && opacityOf(o) < 0.02) { continue; }
        var p = c.paint(o), own = getComputedStyle(o), svg = o.namespaceURI === 'http://www.w3.org/2000/svg', add = svg ? [] : drawn(o, r, x, y, c.colour);
        if (/^(IMG|VIDEO|CANVAS|PICTURE|IFRAME|EMBED|OBJECT)$/.test(o.tagName) || (svg && (p === 'picture' || o.tagName === 'use'))) { add.push({ any: EXTREMES, why: 'a picture' }); }
        else if (p === 'picture') {
          // a gradient that fills the letters is no ground
          if (own.backgroundClip !== 'text') { add = add.concat(imageLayers(own, c.colour)); }
          p = c.colour(own.backgroundColor).slice(); if (p[3] > 0.02) { add.push({ one: p }); }
        } else if (p) { add.push({ one: p }); }
        add.forEach(function (l) {
          if (!open) { return; }
          layers.push(l);
          if (l.why) { sure = false; why = !why || l.why === 'a picture' ? l.why : why; }
          open = !!l.maybe || (l.any || [l.one]).some(function (q) { return q[3] < 0.98; });
        });
      }
      var backs = [page.canvas];
      layers.reverse().forEach(function (l) {
        var tops = l.one ? [l.one] : l.any || l.maybe, next = l.maybe ? backs.slice() : [];
        backs.forEach(function (low) { tops.forEach(function (t) { next.push(c.over(t, low)); }); });
        next.sort(function (m, n) { return c.light(m) - c.light(n); });
        backs = next.length > 2 ? [next[0], next[next.length - 1]] : next;
      });
      if (r.svg && r.s.paintOrder.indexOf('stroke') === 0 && r.s.stroke !== 'none' && r.s.stroke.indexOf('url') !== 0) { backs = [c.colour(r.s.stroke)]; }
      var need = r.px >= 24 || (r.px >= 18.6 && r.s.fontWeight >= 700) ? 3 : 4.5, tone = backs.map(function (k) { return c.light(k); });
      var worst = Math.min.apply(null, backs.map(function (k) { return c.ratio(c.over(fore, k), k); })), own2 = c.light(fore);
      if (backs.length > 1 && own2 > Math.min.apply(null, tone) && own2 < Math.max.apply(null, tone)) { worst = 1; }
      if (worst >= need - 0.05) { return; }
      var hit = { t: r.t, r: Math.floor(worst * 100) / 100, need: need, e: where(r.e), n: 1, why: why };
      if (sure) { if (!bad || hit.r < bad.r) { bad = hit; } } else if (!unsure || hit.r < unsure.r) { unsure = hit; }
    });
  });
  function keep(list, hit) {
    var same = list.find(function (k) { return k.e === hit.e && k.r === hit.r && k.why === hit.why; });
    if (same) { same.n++; } else if (list.length < CAP) { list.push(hit); }
  }
  out.unsure = out.unsure || [];
  if (!bad && !unsure) { looks[look] = (looks[look] || 0) + 1; }
  if (bad) { keep(out.contrast, bad); } else if (unsure) { keep(out.unsure, unsure); }
}

// ---------------------------------------------------------------------------------------------- names
/** The text of what aria-labelledby names. It may be hidden, and it stands in the same shadow root. */
function referred(e) {
  var root = e.getRootNode(), ids = (e.getAttribute('aria-labelledby') || '').split(/\s+/).filter(Boolean);
  var all = ids.map(function (id) { return root.getElementById ? root.getElementById(id) : null; }).concat([].slice.call(e.ariaLabelledByElements || []));
  return all.filter(Boolean).map(function (o) {
    var said = o.getAttribute('aria-label') || words(o, 0, true);
    return spoken(said) ? said : o.textContent;
  }).join(' ');
}
/** `named` = inside the text of a reference, which leads no further. */
function words(e, inside, named) {
  if (e.nodeType === 3) { return e.data; }
  if (e.nodeType !== 1 || /^(SCRIPT|STYLE|TEMPLATE)$/.test(e.tagName)) { return ''; }
  if (inside && e.getAttribute('aria-hidden') === 'true') { return ''; }
  var s = getComputedStyle(e);
  if (inside === 1 && (s.display === 'none' || s.visibility === 'hidden')) { return ''; }
  var label = (inside && !named && referred(e)) || (e.getAttribute('aria-label') || '').trim();
  if (label && inside) { return label; }
  if (e.tagName === 'IMG' || e.tagName === 'AREA') { return e.getAttribute('alt') || e.title || ''; }
  if (e.tagName === 'INPUT' && inside) { return e.value || ''; }
  if (e.tagName === 'svg' || e.namespaceURI === 'http://www.w3.org/2000/svg') {
    var t = e.querySelector('title'); return (t ? t.textContent : '') + [].map.call(e.querySelectorAll('text'), function (x) { return x.textContent; }).join(' ');
  }
  var made = ['::before', '::after'].map(function (which) {
    var m = /^"(.*)"$/.exec(getComputedStyle(e, which).content); return m ? m[1] : '';
  });
  var text = [].map.call(within(e), function (k) { return words(k, inside || 1, named); }).join(' ');
  // a component with a closed shadow root says to nobody what it holds
  if (!spoken(text) && e.tagName.indexOf('-') > 0 && !e.shadowRoot && e.matches(':defined') && shown(e)) { text = 'closed'; }
  return made[0] + text + made[1] + (inside ? e.title || '' : '');
}
/** Icon fonts put their pictures in the private range: a screen reader has nothing to say there. */
function spoken(t) { return !!String(t || '').replace(/[\s\u200b\u200c\u200d\u2060\ufeff\ue000-\uf8ff]/g, ''); }
function named(e) {
  if (spoken(referred(e)) || spoken(e.getAttribute('aria-label')) || spoken(e.title)) { return true; }
  if (e.labels && [].some.call(e.labels, function (l) { return spoken(words(l, 0)) || spoken(l.title); })) { return true; }
  if (e.tagName === 'INPUT') {
    if (/^(submit|reset)$/.test(e.type)) { return e.getAttribute('value') === null || spoken(e.value); }
    if (e.type === 'button') { return spoken(e.value); }
    if (e.type === 'image') { return spoken(e.alt); }
    return spoken(e.placeholder);
  }
  if (e.tagName === 'TEXTAREA') { return spoken(e.placeholder); }
  if (/^(textbox|searchbox|combobox|slider|spinbutton)$/.test(e.getAttribute('role')) || e.tagName === 'SELECT') { return false; }
  return spoken(words(e, 0));
}
var CONTROLS = 'button,a[href],area[href],input:not([type=hidden]),select,textarea,summary,' +
  ['button', 'link', 'checkbox', 'switch', 'radio', 'tab', 'menuitem', 'textbox', 'searchbox', 'combobox', 'slider', 'spinbutton'].map(function (r) { return '[role=' + r + ']'; }).join(',');
function nameless() {
  return everything(document.documentElement).filter(function (e) {
    return e.matches(CONTROLS) && !closestUp(e, '[aria-hidden="true"],[inert]') && !/^(none|presentation)$/.test(e.getAttribute('role')) && (e.tagName === 'AREA' || shown(e)) && !e.shadowRoot && !named(e);
  });
}

// ---------------------------------------------------------------------------------------------- keyboard
var GROUPS = '[role=tablist],[role=toolbar],[role=menu],[role=menubar],[role=radiogroup],[role=listbox],[role=tree],[role=grid],[role=treegrid]';
var NATIVE = 'a[href],area[href],button,input:not([type=hidden]),select,textarea,summary,iframe,audio[controls],video[controls],[contenteditable=""],[contenteditable=true]';
function focusable(e) { return e.tabIndex >= 0 && !e.disabled && shown(e) && !closestUp(e, '[inert]') && !(e.matches('fieldset:disabled *')); }
/** Everything that a focus style may change: on the element, near it, and on their ::before and ::after. */
function styleOf(e) {
  var near = [e], up = upOf(e), k;
  for (k = 0; k < 4 && up && up !== document.body; k++, up = upOf(up)) { near.push(up); }
  near = near.concat([].slice.call(e.children, 0, 6), [].slice.call(e.parentElement ? e.parentElement.children : [], 0, 12), [].slice.call(e.labels || []));
  return near.map(function (n) {
    return [null, '::before', '::after'].map(function (which) {
      var s = getComputedStyle(n, which);
      var ring = s.outlineStyle === 'none' || parseFloat(s.outlineWidth) === 0 ? '' : s.outlineStyle + s.outlineWidth + s.outlineColor;
      return [ring, s.boxShadow, s.borderTopColor, s.borderBottomColor, s.borderLeftColor, s.borderTopWidth, s.borderBottomWidth, s.backgroundColor, s.backgroundImage,
        s.backgroundSize, s.color, s.textDecorationLine, s.textDecorationColor, s.textDecorationThickness, s.opacity, s.transform, s.scale, s.translate, s.filter, s.visibility, s.display,
        s.fontWeight, s.stroke, s.fill, s.width, s.clipPath, s.content].join('|');
    }).join('/');
  }).join('\n');
}
/** The element with the focus, also inside a shadow root. */
function active() {
  for (var e = document.activeElement; e && e.shadowRoot && e.shadowRoot.activeElement;) { e = e.shadowRoot.activeElement; }
  return e;
}
function keyboard() {
  var out = { positive: [], out: [], order: [], faint: [], untested: 0, n: 0 };
  var every = everything(document.documentElement), all = every.filter(focusable);
  var first = all.filter(function (e) { return e.tabIndex > 0; }).sort(function (a, b) { return a.tabIndex - b.tabIndex; });
  first.forEach(function (e) { if (out.positive.length < CAP) { out.positive.push({ e: where(e), i: e.tabIndex }); } });
  // of a radio group and of a composite widget, Tab reaches one element only
  var stops = first.concat(all.filter(function (e) { return !(e.tabIndex > 0); })), groups = {};
  stops = stops.filter(function (e) {
    if (e.type !== 'radio' || !e.name) { return true; }
    if (groups[e.name]) { return false; } groups[e.name] = 1; return true;
  });
  out.n = stops.length;
  var rtl = getComputedStyle(document.documentElement).direction === 'rtl', last = null;
  stops.forEach(function (e) {
    var b = e.getBoundingClientRect();
    if (e.tabIndex > 0 || pinned(e) || b.width < 2 || b.height < 2 || getComputedStyle(e).opacity === '0') { return; }
    var p = { e: e, l: b.left, r: b.right, t: b.top, b: b.bottom };
    if (last && !holds(e, last.e) && !holds(last.e, e)) {
      var beside = Math.min(p.b, last.b) - Math.max(p.t, last.t) > 0.5 * Math.min(b.height, last.b - last.t);
      var column = Math.min(p.r, last.r) - Math.max(p.l, last.l) > 0.3 * Math.min(b.width, last.r - last.l);
      var back = rtl ? p.l >= last.r - 1 : p.r <= last.l + 1;
      if ((beside && back) || (!beside && column && p.b <= last.t + 1)) {
        if (out.order.length < CAP) { out.order.push({ a: where(last.e), b: where(e), way: beside ? 'beside' : 'above' }); }
      }
    }
    last = p;
  });
  // controls that Tab passes by
  var clicked = window.__rcClick || new Set();
  every.forEach(function (e) {
    if (out.out.length >= CAP || focusable(e) || !shown(e) || closestUp(e, '[aria-hidden="true"],[inert],:disabled,[aria-disabled="true"]') || closestUp(e, GROUPS)) { return; }
    var role = e.getAttribute('role'), acts = /^(button|link|checkbox|switch|textbox|combobox|slider)$/.test(role), why = '';
    if (closestUp(e, NATIVE) && !e.matches(NATIVE)) { return; }
    if (acts && !everything(e).some(function (o) { return o.matches(NATIVE); })) { why = 'role=' + role; }
    else if (e.matches(NATIVE) && e.tagName !== 'AREA' && e.tagName !== 'IFRAME') { why = role && !acts ? '' : 'tabindex=' + e.getAttribute('tabindex'); }
    else if ((clicked.has(e) || e.onclick) && getComputedStyle(e).cursor === 'pointer') {
      var held = everything(e).some(focusable) || e.closest('label') || [].some.call(document.querySelectorAll('[tabindex]'), function (o) { return o !== e && holds(o, e) && focusable(o); });
      why = held || role === 'option' || role === 'tab' || role === 'menuitem' ? '' : 'a click handler';
    }
    if (e.tabIndex < 0 && e.matches('summary')) { return; }
    if (why) { out.out.push({ e: where(e), why: why }); }
  });
  // one element of each look is enough
  var seen = {};
  stops.forEach(function (e) {
    var key = e.tagName + '.' + (e.getAttribute('class') || '') + '.' + (e.type || '') + (e.getAttribute('class') ? '' : where(e));
    if (seen[key] || Object.keys(seen).length > 80 || e.tagName === 'IFRAME') { return; }
    seen[key] = 1;
    var was = active(); if (was && was !== document.body) { was.blur(); }
    var before = styleOf(e); e.focus({ preventScroll: true });
    if (active() !== e || !e.matches(':focus-visible')) { out.untested++; return; }
    if (styleOf(e) === before && out.faint.length < CAP) { out.faint.push({ e: where(e) }); }
  });
  if (active()) { active().blur(); }
  return out;
}

// ---------------------------------------------------------------------------------------------- text at 150 %
/** Texts that a box cuts or cannot hold, texts over each other, and the width of the page. */
function crowd(runs) {
  window.scrollTo({ top: 0, left: 0, behavior: 'instant' });
  var page = { still: true }, cut = [], root = document.documentElement, every = everything(document.body);
  if (!runs) { look(document.body, page); runs = page.runs; }
  runs.forEach(function (r) {
    if (!r.seen || r.svg || r.field || r.turned) { return; }
    var rects = bring(r);
    if (!rects.length) { return; }
    var last = rects[rects.length - 1], first = rects[0], line = last.height, abs = false, right = 0;
    rects.forEach(function (q) { right = Math.max(right, q.right); });
    for (var up = r.e; up && up !== document.body && up !== root; up = upOf(up)) {
      var s = getComputedStyle(up), b = up.getBoundingClientRect();
      if (abs && s.position === 'static') { continue; }
      // a box that scrolls, or that cuts with dots, hides the rest on purpose
      if (/auto|scroll/.test(s.overflowX + s.overflowY) || s.webkitLineClamp !== 'none' || s.textOverflow === 'ellipsis') { return; }
      var inline = s.display === 'inline', hides = /hidden|clip/.test(s.overflowY), wide = /hidden|clip/.test(s.overflowX);
      var box = parseFloat(s.borderBottomWidth) > 0 || s.backgroundImage !== 'none' || !/, 0\)$|transparent/.test(s.backgroundColor);
      if (!inline && b.height > 3 && (hides || box) && last.bottom - b.bottom > 0.3 * line && first.top < b.bottom) {
        cut.push({ node: r.node, t: r.t, box: up, e: where(up), how: hides ? 'cut' : 'spill' }); return;
      }
      if (!inline && wide && right - b.right > 4 && first.left < b.right) { cut.push({ node: r.node, t: r.t, box: up, e: where(up), how: 'cut' }); return; }
      if (s.position === 'fixed') { return; }
      abs = abs || s.position === 'absolute';
    }
  });
  // a box that holds more than it shows does so on purpose: a preview, a carousel
  var tight = every.filter(function (e) {
    return (e.scrollHeight > e.clientHeight + 4 || e.scrollWidth > e.clientWidth + 4) && /hidden|clip/.test(getComputedStyle(e).overflow);
  });
  return { cut: cut, over: overlaps(runs), sw: root.scrollWidth, tight: tight };
}
/** Pairs of texts over each other. The lines are compared where they stood; then the browser says if both show there. */
function overlaps(runs) {
  var out = [], list = runs.filter(function (r) { return r.seen && !r.turned; }), lines = [], near = list.map(function () { return {}; });
  // from the top down, a line meets only those that begin before it ends
  list.forEach(function (r, i) { r.rects.forEach(function (q) { lines.push({ i: i, t: q.top, b: q.bottom, l: q.left, r: q.right }); }); });
  lines.sort(function (p, q) { return p.t - q.t; });
  lines.forEach(function (p, at) {
    for (var k = at + 1; k < lines.length && lines[k].t < p.b; k++) {
      var q = lines[k];
      if (q.i !== p.i && q.l < p.r && p.l < q.r) { near[Math.min(p.i, q.i)][Math.max(p.i, q.i)] = 1; }
    }
  });
  list.forEach(function (a, i) {
    Object.keys(near[i]).forEach(function (other) {
      var b = list[other];
      if (out.length >= CAP || a.fixed !== b.fixed || a.full === b.full || !linesTouch(a, b)) { return; }
      var now = { rects: bring(a) }, then = { rects: b.field ? [b.e.getBoundingClientRect()] : linesOf(b.node) };
      if (!linesTouch(now, then)) { return; }
      var both = now.rects.some(function (p) {
        return then.rects.some(function (q) {
          var l = Math.max(p.left, q.left), t = Math.max(p.top, q.top), w = Math.min(p.right, q.right) - l, h = Math.min(p.bottom, q.bottom) - t;
          if (w < 3 || h < 2) { return false; }
          var stack = stackAt(l + w / 2, t + h / 2);
          return placeIn(stack, a.e) >= 0 && placeIn(stack, b.e) >= 0;
        });
      });
      if (both) { out.push({ a: a.t, b: b.t }); }
    });
  });
  return out;
}
function enlarge(by) {
  var list = [];
  everything(document.body).forEach(function (e) {
    if (e.namespaceURI === 'http://www.w3.org/2000/svg' || /^(SCRIPT|STYLE|TEMPLATE|BR)$/.test(e.tagName)) { return; }
    var s = getComputedStyle(e); list.push({ e: e, f: parseFloat(s.fontSize), h: s.lineHeight });
  });
  list.forEach(function (i) { i.e.style.setProperty('font-size', i.f * by + 'px', 'important'); });
  // a line height in px grows with the text on a phone; one without a unit has grown already
  list.forEach(function (i) { i.fix = i.h !== 'normal' && getComputedStyle(i.e).lineHeight === i.h ? parseFloat(i.h) * by : 0; });
  list.forEach(function (i) { if (i.fix) { i.e.style.setProperty('line-height', i.fix + 'px', 'important'); } });
}
/** Only what is new against the page in its own size. */
function crowded(before) {
  var now = crowd(), w = innerWidth, had = {};
  before.over.forEach(function (o) { had[o.a + '|' + o.b] = 1; });
  window.scrollTo({ top: 0, left: 0, behavior: 'instant' });
  return {
    off: everything(document.body).filter(function (e) { var b = e.getBoundingClientRect(); return b.width > 0 && b.right > w + 1 && shown(e); }).slice(0, 40)
      .filter(function (e, i, all) { return !all.some(function (o) { return o !== e && holds(e, o); }); }).slice(0, 3).map(where),
    wide: now.sw > w + 1 && before.sw <= w + 1 ? now.sw : 0,
    cut: now.cut.filter(function (c) { return !before.cut.some(function (o) { return o.node === c.node; }) && before.tight.indexOf(c.box) < 0; })
      .slice(0, CAP).map(function (c) { return { t: c.t, e: c.e, how: c.how }; }),
    over: now.over.filter(function (o) { return !had[o.a + '|' + o.b]; }).slice(0, CAP)
  };
}

// ---------------------------------------------------------------------------------------------- the run
function toneOf() {
  var pen = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  function colour(s) { pen.clearRect(0, 0, 1, 1); pen.fillStyle = s; pen.fillRect(0, 0, 1, 1); var d = pen.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; }
  return canvasColour(colour);
}
function isDark(c) { return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] < 110; }
function contrastNow() {
  var page = { canvas: toneOf() }, got = look(document.body, page);
  return { runs: page.runs, theme: { dark: isDark(page.canvas), n: page.runs.length, contrast: got.contrast, unsure: got.unsure || [] } };
}
/** Is there anything to see: a word, a picture, a field, a box with a colour? What waits transparent for the reader counts. */
function blank() {
  var things = /^(IMG|SVG|CANVAS|VIDEO|AUDIO|IFRAME|FRAME|OBJECT|EMBED|INPUT|TEXTAREA|SELECT|BUTTON|HR|METER|PROGRESS)$/i;
  function drawn(s) { return s.backgroundImage !== 'none' || !/, 0\)$|transparent/.test(s.backgroundColor) || parseFloat(s.borderTopWidth) + parseFloat(s.borderBottomWidth) > 0; }
  if (!document.body) { return true; }
  if (document.body.tagName === 'FRAMESET' || [document.documentElement, document.body].some(function (e) { return getComputedStyle(e).backgroundImage !== 'none'; })) { return false; }
  return ![document.body].concat(everything(document.body)).some(function (e) {
    if (/^(SCRIPT|STYLE|TEMPLATE|NOSCRIPT)$/.test(e.tagName)) { return false; }
    // the text of a component without a box of its own, and of an element that is only its ::before
    var says = [].some.call(within(e), function (k) { return k.nodeType === 3 && k.data.trim() && linesOf(k).length; });
    if (says || (things.test(e.tagName) && shown(e))) { return true; }
    return shown(e) && ((e !== document.body && drawn(getComputedStyle(e))) || ['::before', '::after'].some(function (which) {
      var s = getComputedStyle(e, which); return s.content !== 'none' && s.content !== 'normal' && s.display !== 'none' && (s.content !== '""' || drawn(s));
    }));
  });
}
/** Put the page into its other theme by the attribute or the class that its CSS names; gives the way back. */
function flip(mark, dark) {
  var both = [document.documentElement, document.body], old = both.map(function (e) { return e.getAttribute(mark.name); });
  if (mark.name === 'class') {
    both.forEach(function (e) { e.classList.toggle(mark.dark, dark); if (dark) { e.classList.remove('light'); } });
  } else {
    var on = old[1] !== null && old[0] === null ? both[1] : both[0];
    on.setAttribute(mark.name, dark ? mark.dark : mark.dark.replace(/dark/i, 'light'));
  }
  return function () { both.forEach(function (e, i) { if (old[i] === null) { e.removeAttribute(mark.name); } else { e.setAttribute(mark.name, old[i]); } }); };
}
/** ask = {full, mark}. With `sync` everything happens in one go: Firefox takes its picture right after the load event. */
function deep(ask, sync, done) {
  var got = { themes: [] }, style = document.createElement('style'), y = 0, steps = 0;
  // the end of every movement, and what lies under an ornament that lets clicks through
  style.textContent = '*,*::before,*::after{transition:none!important;animation-duration:.001s!important;animation-delay:0s!important;' +
    'animation-iteration-count:1!important;scroll-behavior:auto!important;pointer-events:auto!important}';
  document.documentElement.appendChild(style);
  // a style of the page does not reach into a shadow root
  var sheet = null, runs = null;
  everything(document.documentElement).forEach(function (e) {
    if (!e.shadowRoot || !e.shadowRoot.adoptedStyleSheets) { return; }
    if (!sheet) { sheet = new CSSStyleSheet(); sheet.replaceSync(style.textContent); }
    e.shadowRoot.adoptedStyleSheets = [].slice.call(e.shadowRoot.adoptedStyleSheets).concat(sheet);
  });
  function later(f, ms) { if (sync) { f(); } else { setTimeout(f, ms); } }
  function safe(f) { return function () { try { f(); } catch (x) { got.bad = String(x); done(got); } }; }
  function finish() { style.remove(); done(got); }
  function measure() {
    var first = contrastNow(); runs = first.runs; got.themes.push(first.theme);
    got.names = nameless().slice(0, CAP).map(function (e) { var b = e.getBoundingClientRect(); return { e: where(e), w: Math.round(b.width), h: Math.round(b.height) }; });
    if (!ask.mark) { rest(); return; }
    var dark = got.themes[0].dark, back = flip(ask.mark, !dark);
    later(safe(function () {
      if (isDark(toneOf()) !== dark) { var other = contrastNow().theme; other.idle = !!ask.mark.idle; got.themes.push(other); }
      back(); later(safe(rest), 40);
    }), 60);
  }
  function rest() {
    if (!ask.full) { finish(); return; }
    if (!sync) { got.keys = keyboard(); }
    var before = crowd(runs); enlarge(1.5);
    later(safe(function () { got.big = crowded(before); finish(); }), 80);
  }
  // what appears on scrolling has to have appeared
  function walk() {
    if (y < document.documentElement.scrollHeight && steps++ < 25) { window.scrollTo(0, y); y += innerHeight * 0.8; setTimeout(walk, 20); } else { later(safe(measure), 60); }
  }
  if (sync) { safe(measure)(); } else { walk(); }
}
/** The result as black and white cells of 2 px: the one way out of a browser that only takes pictures. */
function dots(text) {
  var w = innerWidth, h = innerHeight, cols = Math.floor(w / 2), room = Math.floor((cols * Math.floor(h / 2)) / 8) - 4, v = JSON.parse(text), most = 20, bytes;
  function trim(list) { return list && list.slice(0, most); }
  for (bytes = new TextEncoder().encode(text); bytes.length > room && most > 0; most -= 4) {
    var d = v.deep || {};
    v.err = trim(v.err); (d.themes || []).forEach(function (t) { t.contrast = trim(t.contrast); t.unsure = trim(t.unsure); });
    d.names = trim(d.names); if (d.big) { d.big.cut = trim(d.big.cut); d.big.over = trim(d.big.over); }
    bytes = new TextEncoder().encode(JSON.stringify(v));
  }
  var c = document.createElement('canvas'), pen = c.getContext('2d'), n = bytes.length, head = [0x51, n >> 16, n >> 8 & 255, n & 255];
  c.width = w; c.height = h; pen.fillStyle = '#000'; pen.fillRect(0, 0, w, h); pen.fillStyle = '#fff';
  head.concat([].slice.call(bytes)).forEach(function (b, i) {
    for (var k = 0; k < 8; k++) { if (b >> (7 - k) & 1) { var at = i * 8 + k; pen.fillRect(at % cols * 2, Math.floor(at / cols) * 2, 2, 2); } }
  });
  document.documentElement.replaceChildren(c);
  document.documentElement.setAttribute('style', 'all:initial!important;display:block!important');
  c.setAttribute('style', 'all:initial!important;display:block!important;position:fixed!important;left:0!important;top:0!important;width:' + w + 'px!important;height:' + h + 'px!important');
}
