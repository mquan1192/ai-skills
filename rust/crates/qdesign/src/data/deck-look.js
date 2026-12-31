// What a viewer sees of one slide: real text size, contrast, text under a block, text over text, how full it is.
// Read by deck_pdf.rs; runs in the measured copy of the deck only. Returns plain numbers and short texts.
// render_check.rs measures a web page with it: `page` holds its settings, with the helpers of page-look.js. Then every
// text is brought into the window, a gradient or a picture is weighed by its extremes, and `page.runs` gives the texts back.
function linesTouch(a, b) {
  return a.rects.some(function (p) {
    return b.rects.some(function (q) {
      // the box of a line is taller than its letters
      var w = Math.min(p.right, q.right) - Math.max(p.left, q.left), pt = p.top + p.height * 0.25, pb = p.bottom - p.height * 0.25,
        qt = q.top + q.height * 0.25, qb = q.bottom - q.height * 0.25;
      return w > 3 && Math.min(pb, qb) - Math.max(pt, qt) > 1;
    });
  });
}
function covers(b, x, y) { return x >= b.left && x <= b.right && y >= b.top && y <= b.bottom; }
// The elements at a point, the top one first, with what the browser leaves out: it never names rows, row groups and
// columns, although they are painted behind their cells, and it names the table at its caption, where the table paints
// nothing. page-look.js uses it too.
function withRows(stack, x, y) {
  var all = [], bare = [];
  function add(e) { if (all.indexOf(e) < 0 && getComputedStyle(e).visibility === 'visible') { all.push(e); } }
  stack.forEach(function (e) {
    var kind = getComputedStyle(e).display, b = e.getBoundingClientRect(), up = e.parentElement;
    if (bare.indexOf(e) < 0) { all.push(e); }
    if (kind === 'table-caption' && covers(b, x, y)) { bare.push(up); }
    if (kind !== 'table-cell' || !covers(b, x, y)) { return; }
    for (; up; up = up.parentElement) {
      var part = getComputedStyle(up).display;
      if (/^table-(row|(row|header|footer)-group)$/.test(part)) { add(up); } else if (part !== 'contents') { break; }
    }
    // a cell over several columns has the colour of the first one
    var start = up && getComputedStyle(up).direction === 'rtl' ? b.right - 1 : b.left + 1, groups = [];
    [].slice.call(up ? up.children : []).forEach(function (g) {
      var d = getComputedStyle(g).display;
      if (d !== 'table-column' && d !== 'table-column-group') { return; }
      [].slice.call(g.children).concat(g).forEach(function (c) { if (covers(c.getBoundingClientRect(), start, y)) { groups.push(c); } });
    });
    groups.forEach(add);
  });
  return all;
}
function look(slide, page) {
  var pen = document.createElement('canvas').getContext('2d', { willReadFrequently: true }), seen = {};
  // any CSS colour as [r, g, b, alpha 0..1]
  function colour(s) {
    if (!seen[s]) {
      pen.clearRect(0, 0, 1, 1); pen.fillStyle = '#000'; pen.fillStyle = s; pen.fillRect(0, 0, 1, 1);
      var d = pen.getImageData(0, 0, 1, 1).data; seen[s] = [d[0], d[1], d[2], d[3] / 255];
    }
    return seen[s];
  }
  function over(top, low) { return [0, 1, 2].map(function (i) { return top[i] * top[3] + low[i] * (1 - top[3]); }).concat([1]); }
  function light(c) {
    var v = c.slice(0, 3).map(function (x) { x /= 255; return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4); });
    return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
  }
  function ratio(a, b) { var x = light(a), y = light(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); }
  function name(e) {
    var n = e.tagName.toLowerCase(), c = e.getAttribute('class');
    return e.id ? n + '#' + e.id : c && c.trim() ? n + '.' + c.trim().split(/\s+/)[0] : n;
  }
  function cut(t) { t = t.trim().replace(/\s+/g, ' '); return t.length > 30 ? t.slice(0, 29) + '…' : t; }
  var svgNs = 'http://www.w3.org/2000/svg', shapes = /^(rect|circle|ellipse|path|polygon)$/, pictures = /^(IMG|VIDEO|CANVAS|PICTURE)$/;
  // the paint of one element: a colour with alpha, 'picture' when it cannot be read, null when there is none
  function paint(e) {
    var s = getComputedStyle(e), c;
    if (e.namespaceURI === svgNs && e.tagName !== 'svg') {
      if (e.tagName === 'image') { return 'picture'; }
      if (!shapes.test(e.tagName) || s.fill === 'none') { return null; }
      if (s.fill.indexOf('url') === 0) { return 'picture'; }
      c = colour(s.fill).slice(); c[3] *= s.fillOpacity * s.opacity;
    } else {
      if (pictures.test(e.tagName) || s.backgroundImage !== 'none') { return 'picture'; }
      c = colour(s.backgroundColor).slice(); c[3] *= s.opacity;
    }
    return c[3] > 0.02 ? c : null;
  }
  // zoom of CSS is in no computed size (the matrix of an SVG has it); older browsers have no currentCSSZoom
  function zoom(e) {
    if (e.currentCSSZoom) { return e.currentCSSZoom; }
    for (var z = 1; e; e = e.parentElement) { z *= parseFloat(getComputedStyle(e).zoom) || 1; }
    return z;
  }
  function placed(e) { var s = getComputedStyle(e); return s.position !== 'static' || s.transform !== 'none' || s.opacity < 1; }
  // every ::before / ::after with a place of its own: elementsFromPoint names its host. `top` = it is painted over the flow
  var pseudos = [];
  (page ? [] : [slide].concat([].slice.call(slide.querySelectorAll('*')))).forEach(function (h) {
    ['::before', '::after'].forEach(function (which) {
      var s = getComputedStyle(h, which), cb = h;
      if (s.content === 'none' || s.content === 'normal' || s.display === 'none' || s.visibility !== 'visible' || !/^(absolute|fixed)$/.test(s.position)) { return; }
      var fill = colour(s.backgroundColor).slice(), image = s.backgroundImage !== 'none'; fill[3] *= s.opacity;
      if (!image && fill[3] <= 0.02) { return; }
      while (cb !== slide && getComputedStyle(cb).position === 'static') { cb = cb.parentElement; }
      var b = cb.getBoundingClientRect(), k = cb.offsetWidth ? b.width / cb.offsetWidth : 0, c = getComputedStyle(cb);
      if (!k) { return; }
      if (s.transform !== 'none') { pseudos.push({ h: h, fill: image ? 'picture' : fill, l: b.left, t: b.top, r: b.right, b: b.bottom }); return; }
      var x = b.left + (parseFloat(c.borderLeftWidth) + parseFloat(s.left) + parseFloat(s.marginLeft)) * k,
        y = b.top + (parseFloat(c.borderTopWidth) + parseFloat(s.top) + parseFloat(s.marginTop)) * k, edge = s.boxSizing === 'border-box' ? 0 : 1;
      var w = parseFloat(s.width) + edge * (parseFloat(s.paddingLeft) + parseFloat(s.paddingRight)),
        t = parseFloat(s.height) + edge * (parseFloat(s.paddingTop) + parseFloat(s.paddingBottom));
      if (w > 0 && t > 0) { pseudos.push({ h: h, name: name(h) + which, fill: image ? 'picture' : fill, top: !(s.zIndex < 0) && fill[3] > 0.6, l: x, t: y, r: x + w * k, b: y + t * k }); }
    });
  });
  // the pseudo-element over this point of `e`; a text that is placed itself may stand above it and is left alone
  function pseudo(e, x, y) {
    return pseudos.find(function (p) {
      if (!p.top || x < p.l || x > p.r || y < p.t || y > p.b) { return false; }
      for (var u = e; u && !u.contains(p.h); u = u.parentElement) { if (placed(u)) { return false; } }
      for (var v = p.h; v && v !== u; v = v.parentElement) { if (getComputedStyle(v).zIndex < 0) { return false; } }
      return true;
    });
  }
  // on a slide, what lets the pointer through is painted all the same (page-look.js sees to that on a page, where it is often a closed dialog); a picture in it is often a veil or a grain, so only its colour counts
  var veils = [].filter.call(slide.querySelectorAll('*'), function (e) { return getComputedStyle(e).pointerEvents === 'none'; });
  var solid = document.createElement('style');
  solid.textContent = '*{pointer-events:auto!important}';
  if (!page) { document.head.appendChild(solid); }
  var skip = page ? skipOnPage : '.notes,script,style,title,desc,template,[aria-hidden="true"]';
  var runs = [], nodes = page ? textsOf(slide) : [], walk = document.createTreeWalker(slide, NodeFilter.SHOW_TEXT), node, n;
  while (!page && (node = walk.nextNode())) { nodes.push(node); }
  for (n = 0; n < nodes.length; n++) {
    node = nodes[n];
    var e = page ? upOf(node) : node.parentElement;
    if (!e || !node.data.trim() || (page ? closestUp(e, skip) : e.closest(skip))) { continue; }
    var s = getComputedStyle(e), range = document.createRange(), scale = 1, alpha = 1, turned = false, up;
    range.selectNodeContents(node);
    var rects = [].filter.call(range.getClientRects(), function (r) { return r.width > 1 && r.height > 1; });
    if (!rects.length || s.visibility !== 'visible') { continue; }
    if (e.namespaceURI === svgNs && e.getScreenCTM()) {
      var m = e.getScreenCTM(); scale = Math.sqrt(m.a * m.a + m.b * m.b); turned = Math.abs(m.b) > 0.01;
    } else {
      scale *= zoom(e);
    }
    for (up = e; up && up !== slide.parentElement; up = page ? upOf(up) : up.parentElement) {
      var u = getComputedStyle(up); alpha *= u.opacity;
      if (up.namespaceURI !== svgNs && u.transform !== 'none') {
        var t = new DOMMatrix(u.transform); scale *= Math.sqrt(t.a * t.a + t.b * t.b); turned = turned || Math.abs(t.b) > 0.01;
      }
    }
    if (alpha < 0.02 && !page) { continue; }
    runs.push({ e: e, s: s, node: node, svg: e.namespaceURI === svgNs, t: cut(node.data), full: node.data.trim(), rects: rects, px: parseFloat(s.fontSize) * scale,
      alpha: alpha, turned: turned, small: !!e.closest('sup,sub,rt') });
  }
  if (page) { fieldRuns(slide, skip, cut).forEach(function (r) { runs.push(r); }); }
  var out = { tiny: 0, px: 0, tinyText: '', contrast: [], cover: [], over: [], fill: 0 }, area = 0;
  runs.forEach(function (r) {
    if (!r.small && r.px < 14.5) {
      out.tiny++;
      if (!out.px || r.px < out.px) { out.px = Math.round(r.px * 10) / 10; out.tinyText = r.t; }
    }
    var points = 0, hidden = 0, by = '', worst = null;
    if (page) { onPage(r, page, { colour: colour, paint: paint, over: over, light: light, ratio: ratio, name: name }, out); return; }
    r.rects.slice(0, 4).forEach(function (b) {
      [0.15, 0.5, 0.85].forEach(function (f) {
        var x = b.left + b.width * f, y = b.top + b.height / 2, stack = withRows(document.elementsFromPoint(x, y), x, y), at = stack.indexOf(r.e);
        if (at < 0) { return; }
        points++;
        var above = stack.slice(0, at).find(function (o) {
          var p = o.contains(r.e) || r.e.contains(o) ? null : paint(o);
          return p === 'picture' ? veils.indexOf(o) < 0 : p && p[3] > 0.6;
        });
        var after = above ? null : pseudo(r.e, x, y);
        if (above || after) { hidden++; by = above ? name(above) : after.name; return; }
        var fore = colour(r.svg ? (r.s.fill.indexOf('url') === 0 ? 'transparent' : r.s.fill) : r.s.color).slice(), layers = [], known = true;
        if (r.s.webkitTextFillColor && !r.svg) { fore = colour(r.s.webkitTextFillColor).slice(); }
        if (fore[3] < 0.02) { return; }
        fore[3] *= r.alpha;
        for (var i = r.svg ? at + 1 : at; i < stack.length; i++) {
          var p = stack[i].tagName === 'use' ? 'picture' : paint(stack[i]);
          if (p === 'picture') { known = false; break; }
          if (p) { layers.push(p); if (p[3] > 0.98) { break; } }
        }
        if (!known) { return; }
        var back = layers.reduceRight(function (low, top) { return over(top, low); }, [255, 255, 255, 1]);
        if (r.svg && r.s.paintOrder.indexOf('stroke') === 0 && r.s.stroke !== 'none' && r.s.stroke.indexOf('url') !== 0) { back = colour(r.s.stroke); }
        var c = ratio(over(fore, back), back), large = r.px >= 24 || (r.px >= 18.6 && r.s.fontWeight >= 700), need = large ? 3 : 4.5;
        // a ::before / ::after may be what lies behind this text: low only when it is low on that colour too
        var spared = pseudos.some(function (p) {
          if (x < p.l || x > p.r || y < p.t || y > p.b) { return false; }
          var low = p.fill === 'picture' ? null : over(p.fill, back);
          return !low || ratio(over(fore, low), low) >= need - 0.05;
        });
        if (c < need - 0.05 && !spared && (!worst || c < worst.r)) { worst = { t: r.t, r: Math.floor(c * 100) / 100, need: need }; }
      });
    });
    if (hidden) { out.cover.push({ t: r.t, by: by, part: hidden / points }); } else if (worst) { out.contrast.push(worst); }
    if (!r.e.closest('h1,h2')) { r.rects.forEach(function (b) { area += b.width * b.height; }); }
  });
  solid.remove();
  if (page) { page.runs = runs; return out; }
  for (var i = 0; i < runs.length; i++) {
    for (var k = i + 1; k < runs.length; k++) {
      var a = runs[i], b = runs[k];
      if (a.turned || b.turned || a.full === b.full) { continue; }
      if (linesTouch(a, b)) { out.over.push({ a: a.t, b: b.t }); }
    }
  }
  slide.querySelectorAll('svg,img,canvas,video,table').forEach(function (v) {
    var b = v.getBoundingClientRect(); if (!v.parentElement.closest('svg')) { area += b.width * b.height; }
  });
  var box = slide.getBoundingClientRect();
  out.fill = Math.round(area / (box.width * box.height) * 1000) / 1000;
  out.counts = [out.contrast.length, out.cover.length, out.over.length];
  out.contrast.sort(function (x, y) { return x.r - y.r; });
  out.cover.sort(function (x, y) { return y.part - x.part; });
  ['contrast', 'cover', 'over'].forEach(function (key) { out[key] = out[key].slice(0, 3); });
  return out;
}
