/* Optional refraction for liquid-glass.css (skill q-design:liquid-glass, path A). Original code, no package, no network.
   Not affiliated with Apple. Without this file the glass is frosted; nothing else changes.
   For each .lg it draws a displacement map of the element's own size (a rounded box whose edge pushes the picture
   inwards), puts it in an inline SVG filter and sets --lg-filter. Only Chromium applies an SVG filter in
   backdrop-filter; other engines keep the frosted look. Stops for reduced transparency, more contrast, forced
   colours and <html data-lg-solid>. Call LiquidGlass.start() after the elements exist; stop() undoes everything. */
(function (root) {
  "use strict";
  var NS = "http://www.w3.org/2000/svg";
  var QUERIES = ["(prefers-reduced-transparency: reduce)", "(prefers-contrast: more)", "(forced-colors: active)"];
  var MAX_SURFACES = 3, MAX_SIDE = 1200;
  var state = null, serial = 0;

  function chromium() {
    var data = root.navigator && root.navigator.userAgentData;
    return !!(data && data.brands && data.brands.some(function (b) { return b.brand === "Chromium"; })) &&
      !!(root.CSS && root.CSS.supports("backdrop-filter", "url(#a) blur(1px)"));
  }
  function allowed() {
    return !document.documentElement.hasAttribute("data-lg-solid") &&
      !QUERIES.some(function (q) { return root.matchMedia(q).matches; });
  }
  /* red = shift in x, green = shift in y, 128 = none; the shift grows over the last "edge" px before the border */
  function map(w, h, radius, edge) {
    var canvas = document.createElement("canvas");
    canvas.width = w; canvas.height = h;
    var ctx = canvas.getContext("2d");
    if (!ctx) return null;
    var image = ctx.createImageData(w, h), px = image.data;
    var r = Math.min(radius, w / 2, h / 2);
    for (var y = 0; y < h; y++) {
      for (var x = 0; x < w; x++) {
        var dx = x + 0.5 - w / 2, dy = y + 0.5 - h / 2;
        var qx = Math.abs(dx) - (w / 2 - r), qy = Math.abs(dy) - (h / 2 - r);
        var ox = Math.max(qx, 0), oy = Math.max(qy, 0), len = Math.hypot(ox, oy);
        var inside = r - len - Math.min(Math.max(qx, qy), 0);          /* distance to the border, px */
        var t = Math.max(0, Math.min(1, 1 - inside / edge)), push = t * t * t;
        var nx = len ? ox / len : (qx > qy ? 1 : 0), ny = len ? oy / len : (qx > qy ? 0 : 1);
        var i = (y * w + x) * 4;
        px[i] = 128 - Math.sign(dx) * nx * push * 127;
        px[i + 1] = 128 - Math.sign(dy) * ny * push * 127;
        px[i + 2] = 128; px[i + 3] = 255;
      }
    }
    ctx.putImageData(image, 0, 0);
    return canvas.toDataURL();
  }
  function node(name, attributes, parent) {
    var el = document.createElementNS(NS, name);
    Object.keys(attributes).forEach(function (k) { el.setAttribute(k, attributes[k]); });
    parent.appendChild(el);
    return el;
  }
  function clear(el) { el.style.removeProperty("--lg-filter"); el.removeAttribute("data-lg"); }
  function draw(item) {
    var w = Math.round(item.el.offsetWidth), h = Math.round(item.el.offsetHeight);
    if (!w || !h || w > MAX_SIDE || h > MAX_SIDE) { clear(item.el); return; }
    if (item.w === w && item.h === h && item.el.hasAttribute("data-lg")) return;
    var radius = parseFloat(root.getComputedStyle(item.el).borderTopLeftRadius) || 0;
    if (/%/.test(root.getComputedStyle(item.el).borderTopLeftRadius)) radius = Math.min(w, h) / 2;
    var url = map(w, h, radius, Math.max(10, Math.min(w, h) * 0.35));
    if (!url) { clear(item.el); return; }
    item.w = w; item.h = h;
    item.filter.textContent = "";
    item.filter.setAttribute("width", w); item.filter.setAttribute("height", h);   /* px: "100%" of a 0 x 0 svg is 0 */
    node("feImage", { href: url, x: 0, y: 0, width: w, height: h, result: "map", preserveAspectRatio: "none" }, item.filter);
    node("feDisplacementMap", { "in": "SourceGraphic", in2: "map", scale: state.scale, xChannelSelector: "R", yChannelSelector: "G" }, item.filter);
    item.el.style.setProperty("--lg-filter", "url(#" + item.filter.id + ") blur(" + state.blur + "px) saturate(1.6)");
    item.el.setAttribute("data-lg", "refract");
  }
  function refresh() {
    if (!state) return;
    var on = allowed();
    state.items.forEach(function (item) { if (on) draw(item); else clear(item.el); });
  }
  function start(options) {
    stop();
    if (!chromium()) return false;
    var o = options || {};
    var found = Array.prototype.slice.call(document.querySelectorAll(o.selector || ".lg"), 0, MAX_SURFACES)
      .filter(function (el) { return el.querySelector(":scope > .lg__lens"); });
    if (!found.length) return false;
    var svg = document.createElementNS(NS, "svg");
    svg.setAttribute("width", "0"); svg.setAttribute("height", "0"); svg.setAttribute("aria-hidden", "true");
    svg.style.position = "absolute";
    state = { svg: svg, scale: o.scale || 70, blur: o.blur === undefined ? 3 : o.blur, items: [], queries: [] };
    found.forEach(function (el) {
      serial += 1;
      state.items.push({ el: el, w: 0, h: 0, filter: node("filter", {
        id: "lg-refract-" + serial, filterUnits: "userSpaceOnUse", primitiveUnits: "userSpaceOnUse",
        x: 0, y: 0, width: 1, height: 1, "color-interpolation-filters": "sRGB" }, svg) });
    });
    document.body.appendChild(svg);
    state.resize = new ResizeObserver(refresh);
    found.forEach(function (el) { state.resize.observe(el); });
    state.attribute = new MutationObserver(refresh);
    state.attribute.observe(document.documentElement, { attributes: true, attributeFilter: ["data-lg-solid"] });
    QUERIES.forEach(function (q) { var m = root.matchMedia(q); m.addEventListener("change", refresh); state.queries.push(m); });
    refresh();
    return true;
  }
  function stop() {
    if (!state) return;
    state.resize.disconnect(); state.attribute.disconnect();
    state.queries.forEach(function (m) { m.removeEventListener("change", refresh); });
    state.items.forEach(function (item) { clear(item.el); });
    state.svg.remove();
    state = null;
  }
  root.LiquidGlass = { start: start, stop: stop, refresh: refresh };
})(window);
