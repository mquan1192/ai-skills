#!/usr/bin/env node
// render_png.js - PNG files and the preview sheet of the Q Kit icon, taken from the SVG files of make_icon.py.
//
// Usage: node tools/brand/render_png.js [--out <dir>] [--preview <png>] [--compare <svg-or-png> ...]
//
// Maintainer only, not part of check.py or of any plugin: needs Node and Playwright (Chromium).
// Run python -I -B tools/brand/make_icon.py --write first. Transparent background (omitBackground).
//
//   favicon-16.png, favicon-32.png   from qkit-favicon.svg (small badge: ring, box, tail only)
//   favicon-48.png                   from qkit-app.svg
//   apple-touch-icon.png (180)       from qkit-app.svg
//   qkit-badge-512.png               from qkit-badge.svg
//   qkit-icon-preview.png            preview sheet: each icon at 256, 64, 32, 16 px on a dark and a light
//                                    background; --compare adds reference icons (an old icon, a sister icon) as columns
'use strict';
const fs = require('fs');
const path = require('path');
const { chromium } = require('playwright');

const ROOT = path.resolve(__dirname, '..', '..');
const args = process.argv.slice(2);
function opt(name, dflt) {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : dflt;
}
const OUT = path.resolve(opt('--out', path.join(ROOT, 'docs', 'img', 'brand')));
const PREVIEW = path.resolve(opt('--preview', path.join(OUT, 'qkit-icon-preview.png')));
const compare = [];
args.forEach((a, i) => { if (a === '--compare' && args[i + 1]) compare.push(path.resolve(args[i + 1])); });

const PNGS = [
  ['favicon-16.png', 'qkit-favicon.svg', 16],
  ['favicon-32.png', 'qkit-favicon.svg', 32],
  ['favicon-48.png', 'qkit-app.svg', 48],
  ['apple-touch-icon.png', 'qkit-app.svg', 180],
  ['qkit-badge-512.png', 'qkit-badge.svg', 512],
];

function dataUrl(file) {
  const ext = path.extname(file).toLowerCase();
  const mime = ext === '.svg' ? 'image/svg+xml' : 'image/png';
  return 'data:' + mime + ';base64,' + fs.readFileSync(file).toString('base64');
}

async function shot(page, src, size, dest) {
  await page.setViewportSize({ width: size, height: size });
  await page.setContent('<html><body style="margin:0;background:transparent">' +
    '<img src="' + src + '" width="' + size + '" height="' + size + '" style="display:block"></body></html>');
  await page.waitForFunction(() => Array.from(document.images).every((i) => i.complete));
  const buf = await page.screenshot({ omitBackground: true, clip: { x: 0, y: 0, width: size, height: size } });
  if (!clean(buf)) throw new Error(path.basename(dest) + ': bytes look like a path to the privacy scan');
  fs.writeFileSync(dest, buf);
}

// The privacy scan (tools/scan_terms.py) reads binary files too: compressed bytes can match a path pattern or a
// short private word by chance. Such a PNG is taken again with one more pixel of margin (preview only). The private
// words come from the same list as the scan ($AI_SKILLS_TERMS, one per line), when it is set.
const LOOKS_LIKE_PATH = /(?<![a-z0-9])[a-z]:\\|(?<![\w.])\/(?:users|home)\//i;
const TERMS = (() => {
  const file = process.env.AI_SKILLS_TERMS;
  if (!file || !fs.existsSync(file)) return [];
  return fs.readFileSync(file, 'utf8').split(/\r?\n/).map((t) => t.trim().toLowerCase())
    .filter((t) => t && !t.startsWith('#'));
})();
function clean(buf) {
  const text = buf.toString('latin1');
  const lower = text.toLowerCase();
  return !LOOKS_LIKE_PATH.test(text) && !TERMS.some((t) => lower.includes(t));
}

function sheet(columns, pad) {
  const sizes = [256, 64, 32, 16];
  const cell = (c, s) => {
    // small sizes use the PNG made for that size when there is one, as a browser tab would
    const src = (c.at && c.at[s]) || c.src;
    return '<td><img src="' + src + '" width="' + s + '" height="' + s + '"></td>';
  };
  const block = (bg, fg, label) => '<table style="background:' + bg + ';color:' + fg + '"><tr><th>' + label +
    '</th>' + columns.map((c) => '<th>' + c.name + '</th>').join('') + '</tr>' +
    sizes.map((s) => '<tr><th>' + s + ' px</th>' + columns.map((c) => cell(c, s)).join('') + '</tr>').join('') +
    '</table>';
  return '<html><head><style>body{margin:0;padding:' + (pad || 0) + 'px;font:14px system-ui,sans-serif;display:flex}' +
    'table{border-collapse:collapse;padding:12px}th{padding:6px 10px;font-weight:600;text-align:center}' +
    'td{padding:8px 14px;text-align:center;vertical-align:middle}img{image-rendering:auto}</style></head><body>' +
    block('#14101f', '#e8e3f5', 'dark') + block('#f4f2ee', '#2a2633', 'light') + '</body></html>';
}

(async () => {
  for (const [, svg] of PNGS) {
    if (!fs.existsSync(path.join(OUT, svg))) {
      console.error('[FAIL] ' + svg + ' is missing: run python -I -B tools/brand/make_icon.py --write');
      process.exit(1);
    }
  }
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ deviceScaleFactor: 1 });
    for (const [png, svg, size] of PNGS) {
      await shot(page, dataUrl(path.join(OUT, svg)), size, path.join(OUT, png));
      console.log('[OK] ' + png + ' (' + size + ' px)');
    }
    const favicon = { 16: dataUrl(path.join(OUT, 'favicon-16.png')), 32: dataUrl(path.join(OUT, 'favicon-32.png')) };
    const columns = compare.map((f) => ({ name: path.basename(f, path.extname(f)), src: dataUrl(f) }));
    columns.push({ name: 'Q Kit badge', src: dataUrl(path.join(OUT, 'qkit-badge.svg')),
      at: { 16: dataUrl(path.join(OUT, 'qkit-badge-small.svg')) } });
    columns.push({ name: 'Q Kit app / favicon', src: dataUrl(path.join(OUT, 'qkit-app.svg')), at: favicon });
    const view = await browser.newPage({ deviceScaleFactor: 1, viewport: { width: 400, height: 300 } });
    let buf = null;
    for (let pad = 0; pad < 16 && !(buf && clean(buf)); pad++) {
      await view.setContent(sheet(columns, pad));
      await view.waitForFunction(() => Array.from(document.images).every((i) => i.complete));
      buf = await view.screenshot({ fullPage: true });
    }
    if (!clean(buf)) throw new Error('preview bytes still look like a path; change the sheet and run again');
    fs.writeFileSync(PREVIEW, buf);
    console.log('[OK] ' + path.relative(ROOT, PREVIEW));
  } finally {
    await browser.close();
  }
})().catch((e) => { console.error('[FAIL] ' + e.message); process.exit(1); });
