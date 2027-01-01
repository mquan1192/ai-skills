/* Local sample data only. Replace with existing host behavior when integrating. */
(() => {
  const $ = selector => document.querySelector(selector);
  const shell = $('#shell'), toggle = $('#sidebar-toggle');
  toggle.addEventListener('click', () => {
    const compact = shell.classList.toggle('is-compact');
    toggle.setAttribute('aria-expanded', String(!compact));
    // The visible words are the accessible name: no aria-label that could say something else (WCAG 2.5.3).
    toggle.querySelector('.nav-label').textContent = compact ? 'Expand navigation' : 'Collapse navigation';
  });
  const drawer = $('#nav-dialog'), drawerOpen = $('#drawer-open');
  drawerOpen.addEventListener('click', () => { drawer.showModal(); drawerOpen.setAttribute('aria-expanded', 'true'); });
  $('#drawer-close').addEventListener('click', () => drawer.close());
  drawer.addEventListener('close', () => drawerOpen.setAttribute('aria-expanded', 'false'));
  drawer.querySelectorAll('a').forEach(link => link.addEventListener('click', () => {
    drawer.close();
    const target = document.querySelector(link.getAttribute('href'));
    if (target) { target.setAttribute('tabindex', '-1'); target.focus(); }
  }));
  matchMedia('(min-width:768px)').addEventListener('change', event => { if (event.matches && drawer.open) drawer.close(); });
  // Keep Tab within the modal DOM scope, including the browser-chrome boundary.
  document.querySelectorAll('dialog').forEach(dialog => dialog.addEventListener('keydown', event => {
    if (event.key !== 'Tab') return;
    const stops = [...dialog.querySelectorAll('button:not([disabled]),a[href],input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex="0"]')]
      .filter(element => element.getClientRects().length > 0);
    const first = stops[0], last = stops.at(-1);
    if (!first) { event.preventDefault(); dialog.focus(); return; }
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
  }));
  const modal = $('#report-dialog');
  $('#report-open').addEventListener('click', () => { $('#report-body').textContent = 'A local preview of the current workspace. No data is sent.'; modal.showModal(); });
  $('#report-close').addEventListener('click', () => modal.close());
  $('#report-cancel').addEventListener('click', () => modal.close());
  $('#report-form').addEventListener('submit', event => {
    event.preventDefault(); modal.close();
    const toast = $('#toast'); toast.textContent = `${$('#report-format').value} preview applied locally.`; toast.hidden = false;
    // Persistent local status; no timed action disappears before it can be read.
  });
  const projects = [
    {id:'P-104',name:'Atlas workspace',owner:'Alex Morgan',status:'In progress',budget:18400},
    {id:'P-105',name:'Harbor identity',owner:'Mina Park',status:'In review',budget:12600},
    {id:'P-106',name:'Field research',owner:'Jordan Lee',status:'Planned',budget:8200},
    {id:'P-107',name:'Studio website',owner:'Sam Rivera',status:'In progress',budget:14800},
    {id:'P-108',name:'Annual report',owner:'Mina Park',status:'Planned',budget:9600},
    {id:'P-109',name:'Service blueprint',owner:'Alex Morgan',status:'In progress',budget:11300},
    {id:'P-110',name:'Icon library',owner:'Jordan Lee',status:'In review',budget:6400}
  ];
  let ascending = null;
  const currency = new Intl.NumberFormat('en-US', {style:'currency', currency:'USD', maximumFractionDigits:0});
  function renderProjects() {
    const query = $('#project-search').value.toLocaleLowerCase(); const status = $('#status-filter').value;
    const items = projects.filter(p => `${p.name} ${p.owner}`.toLocaleLowerCase().includes(query) && (status === 'all' || p.status === status));
    if (ascending !== null) items.sort((a,b) => ascending ? a.budget-b.budget : b.budget-a.budget);
    const body = $('#project-rows'); body.replaceChildren();
    for (const project of items) {
      const row = document.createElement('tr');
      const name = row.insertCell(); name.className = 'project-name'; name.textContent = project.name;
      const id = document.createElement('small'); id.textContent = project.id; name.append(id);
      const state = document.createElement('span'); state.className = 'badge '+(project.status==='In review'?'warning':'neutral'); state.textContent = project.status; row.insertCell().append(state);
      row.insertCell().textContent = project.owner;
      row.insertCell().textContent = currency.format(project.budget);
      const action = document.createElement('button'); action.textContent = 'Details'; action.setAttribute('aria-label', `Details for ${project.name}`);
      action.addEventListener('click', () => { $('#report-body').textContent = `${project.name} · ${project.owner} · ${project.status} · ${currency.format(project.budget)}. This is sample data.`; modal.showModal(); });
      row.insertCell().append(action); body.append(row);
    }
    if (!items.length) { const row = body.insertRow(); const cell = row.insertCell(); cell.colSpan=5; cell.textContent='No matching projects. Try another search or status.'; }
    $('#result-count').textContent=`${items.length} of ${projects.length} projects shown`;
  }
  $('#project-search').addEventListener('input', renderProjects); $('#status-filter').addEventListener('change', renderProjects);
  $('#sort-budget').addEventListener('click', () => { ascending = ascending === null ? true : !ascending; $('#budget-header').setAttribute('aria-sort', ascending?'ascending':'descending'); renderProjects(); });
  renderProjects();
  // Tell the reader when columns are out of sight: a line above the table and a shadow beside the fixed action column.
  const scroller = $('#projects-scroll');
  const showHint = () => { $('#projects-hint').hidden = scroller.scrollWidth - scroller.clientWidth <= 1; };
  new ResizeObserver(showHint).observe(scroller);
  // The last scrolling column is in full view, left of the action column (a little over 80 px): nothing more to scroll to.
  new IntersectionObserver(([entry]) => scroller.classList.toggle('has-more', entry.intersectionRatio < .99),
    {root:scroller, rootMargin:'0px -80px 0px 0px', threshold:[0, .99]}).observe($('#budget-header'));
  // One value per point of the line. The 30-day range adds up 5 days per point, so its unit differs: the chart names it.
  const series = {
    7: {unit:'USD per day', dates:['Nov 24','Nov 25','Nov 26','Nov 27','Nov 28','Nov 29','Nov 30'],
      current:[5100,6100,5800,7500,6900,8200,8660], previous:[4700,5200,5600,6100,6400,7300,7636]},
    30: {unit:'USD per 5 days', dates:['Nov 1–5','Nov 6–10','Nov 11–15','Nov 16–20','Nov 21–25','Nov 26–30'],
      current:[26900,27604,28700,27000,32536,37060], previous:[24800,25400,26900,27100,26600,29164]}
  };
  const compact = new Intl.NumberFormat('en-US', {style:'currency', currency:'USD', notation:'compact', maximumFractionDigits:1});
  const label = (parent, text, at) => { const el = document.createElement('span'); el.textContent = text; el.style.setProperty('--at', at); parent.append(el); return el; };
  /** The smallest round step with which three steps above zero reach the highest value: always four labels. */
  function tickStep(highest) {
    const least = highest / 3, power = 10 ** Math.floor(Math.log10(least));
    return [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10].find(n => n * power >= least) * power;
  }
  function range(days) {
    document.querySelectorAll('[data-range]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.range===String(days))));
    const {unit, dates, current, previous} = series[days];
    const total = values => values.reduce((a,b) => a+b, 0), sum = total(current), last = current.length - 1;
    const summary = `Revenue is ${currency.format(sum)} over the last ${days} days, up ${((sum / total(previous) - 1) * 100).toFixed(1)}% compared with the previous ${days} days.`;
    $('#chart-summary').textContent = summary;
    $('#revenue').textContent=currency.format(sum); $('#revenue-label').textContent=`Revenue, last ${days} days`;
    const step = tickStep(Math.max(...current, ...previous)), top = step * 3;
    const line = values => 'M' + values.map((v,i) => `${+(i / last * 100).toFixed(2)} ${+(100 - v / top * 100).toFixed(2)}`).join('L');
    $('#chart-line').setAttribute('d', line(current)); $('#chart-baseline').setAttribute('d', line(previous));
    $('#chart-ticks').replaceChildren(); $('#chart-dates').replaceChildren();
    for (let n = 0; n <= 3; n++) label($('#chart-ticks'), compact.format(step * n), n / 3);
    dates.forEach((date,i) => { if (i > 0 && i < last) label($('#chart-dates'), date, i / last).className = 'is-inner'; else label($('#chart-dates'), date, i / last); });
    $('#chart-unit').textContent = unit;
    const value = $('#chart-value'); value.textContent = currency.format(current[last]); value.style.setProperty('--at', current[last] / top);
    $('#svg-title').textContent = `Revenue trend, ${unit}`;
    $('#svg-desc').textContent = `${currency.format(current[0])} on ${dates[0]}, ${currency.format(current[last])} on ${dates[last]}. Every value is in the data table below.`;
    $('#chart-caption').textContent = `Revenue, ${unit}`;
    $('#chart-data').replaceChildren();
    current.forEach((v,i) => { const row=$('#chart-data').insertRow(); const h=document.createElement('th');h.scope='row';h.textContent=dates[i];row.append(h);row.insertCell().textContent=currency.format(v);row.insertCell().textContent=currency.format(previous[i]); });
  }
  document.querySelectorAll('[data-range]').forEach(button => button.addEventListener('click', () => range(Number(button.dataset.range)))); range(7);
})();
