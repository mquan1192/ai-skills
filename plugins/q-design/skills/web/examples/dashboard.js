/* Local sample data only. Replace with existing host behavior when integrating. */
(() => {
  const $ = selector => document.querySelector(selector);
  const shell = $('#shell'), toggle = $('#sidebar-toggle');
  toggle.addEventListener('click', () => {
    const compact = shell.classList.toggle('is-compact');
    toggle.setAttribute('aria-expanded', String(!compact));
    toggle.setAttribute('aria-label', compact ? 'Expand sidebar' : 'Collapse sidebar');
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
      row.insertCell().textContent = project.owner;
      const state = document.createElement('span'); state.className = 'badge '+(project.status==='In review'?'warning':'neutral'); state.textContent = project.status; row.insertCell().append(state);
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
  const series = {7:[5100,6100,5800,7500,6900,8200,8660],30:[19100,22100,21800,27500,24900,30200,34200]};
  function range(days) {
    document.querySelectorAll('[data-range]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.range===String(days))));
    const values = series[days]; const sum = values.reduce((a,b) => a+b,0);
    $('#chart-summary').textContent=`Revenue is ${currency.format(sum)} over the last ${days} days, up 12.4% compared with the previous ${days} days.`;
    $('#revenue').textContent=currency.format(sum); $('#revenue-label').textContent=`Revenue, last ${days} days`;
    $('#chart-line').setAttribute('d',days===7?'M10 175L120 150L230 160L340 90L450 110L560 50L690 30':'M10 180L120 155L230 157L340 100L450 125L560 68L690 20');
    $('#chart-data').replaceChildren();
    values.forEach((v,i) => { const row=$('#chart-data').insertRow(); const h=document.createElement('th');h.scope='row';h.textContent=String(i+1);row.append(h);row.insertCell().textContent=currency.format(v);row.insertCell().textContent=currency.format(Math.round(v/1.124)); });
  }
  document.querySelectorAll('[data-range]').forEach(button => button.addEventListener('click', () => range(Number(button.dataset.range)))); range(7);
})();
