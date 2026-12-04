// Fixed Assets, Projects, NZ Payroll, Files Library, History, Settings & Xero API Explorer

// ==================== FIXED ASSETS ====================

async function renderFixedAssets(root) {
  const list = await api('/api/fixed-assets');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Fixed Assets</h1>
      <div class="xui-actions">
        <button class="xui-btn xui-btn-primary" onclick="openAssetModal()">+ New Asset</button>
        <button class="xui-btn xui-btn-green" onclick="runDepNow()">Run Monthly Depreciation</button>
      </div>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Number</th><th>Asset Name</th><th>Type</th><th>Method / Rate</th><th class="num">Purchase Price</th><th class="num">Accum. Dep</th><th class="num">Book Value</th><th>Status</th><th>Action</th></tr></thead>
      <tbody>
        ${list.map(a => `
          <tr>
            <td><strong>${esc(a.asset_number)}</strong></td>
            <td>${esc(a.name)}<div class="muted small">Purchased ${esc(a.purchase_date)}</div></td>
            <td>${esc(a.asset_type)}</td>
            <td class="small">${esc(a.depreciation_method)} (${a.depreciation_rate}%)</td>
            <td class="num">${money(a.purchase_price)}</td>
            <td class="num">${money(a.accumulated_depreciation)}</td>
            <td class="num"><strong>${money(a.book_value)}</strong></td>
            <td>${badge(a.status)}</td>
            <td>${a.status === 'DRAFT' ? `<button class="xui-btn xui-btn-sm xui-btn-green" onclick="regAsset('${a.id}')">Register</button>` : '—'}</td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

function openAssetModal() {
  openModal('New Fixed Asset', `
    <div class="form-grid">
      <div class="field"><label>Asset Name *</label><input id="fa-name" placeholder="e.g. Electric Delivery Van" /></div>
      <div class="field"><label>Asset Type</label><input id="fa-type" value="Computer Equipment" /></div>
      <div class="field"><label>Purchase Date</label><input id="fa-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Purchase Price</label><input id="fa-price" type="number" step="0.01" value="4500" /></div>
      <div class="field"><label>Depreciation Method</label><select id="fa-meth"><option value="STRAIGHT_LINE">Straight Line</option><option value="DIMINISHING_VALUE">Diminishing Value</option></select></div>
      <div class="field"><label>Annual Rate (%)</label><input id="fa-rate" type="number" value="25" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitAsset()">Save &amp; Register</button>
  `);
}

async function submitAsset() {
  await api('/api/fixed-assets', {
    method: 'POST',
    body: {
      name: document.getElementById('fa-name').value,
      asset_type: document.getElementById('fa-type').value,
      purchase_date: document.getElementById('fa-date').value,
      purchase_price: parseFloat(document.getElementById('fa-price').value) || 0,
      depreciation_method: document.getElementById('fa-meth').value,
      depreciation_rate: parseFloat(document.getElementById('fa-rate').value) || 20,
      status: 'REGISTERED',
    },
  });
  closeModal();
  toast('Fixed asset registered');
  navigate('fixed-assets');
}

async function regAsset(id) { await api(`/api/fixed-assets/${id}/register`, { method: 'POST' }); toast('Asset registered'); navigate('fixed-assets'); }
async function runDepNow() {
  const res = await api('/api/fixed-assets/run-depreciation', { method: 'POST', body: { to_date: todayISO(0), months: 1 } });
  toast(`Depreciated ${res.depreciated_assets} assets (${money(res.total_depreciation)} posted to GL)`);
  navigate('fixed-assets');
}

// ==================== PROJECTS ====================

async function renderProjects(root) {
  const list = await api('/api/projects');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Projects</h1>
      <button class="xui-btn xui-btn-primary" onclick="openProjectModal()">+ New Project</button>
    </div>
    <div class="xui-grid-2">
      ${list.map(p => `
        <div class="xui-card">
          <div class="xui-card-header">
            <div>
              <div class="xui-card-title">${esc(p.name)}</div>
              <div class="muted small">${esc(p.contact_name)} • Deadline ${esc(p.deadline || '—')}</div>
            </div>
            ${badge(p.status)}
          </div>
          <div class="xui-card-body">
            <div class="xui-grid-3" style="margin-bottom:12px;">
              <div><div class="muted small">Estimate</div><strong>${money(p.estimate_amount)}</strong></div>
              <div><div class="muted small">Time &amp; Expenses</div><strong>${money(p.total_time_amount + p.total_expense_amount)}</strong><div class="small muted">${(p.total_time_minutes / 60).toFixed(1)} hrs</div></div>
              <div><div class="muted small">Invoiced</div><strong class="text-green">${money(p.total_invoiced)}</strong></div>
            </div>
            <div style="display:flex;gap:8px;flex-wrap:wrap;">
              <button class="xui-btn xui-btn-sm xui-btn-primary" onclick="openProjectDetail('${p.id}','${esc(p.name)}')">Tasks &amp; Time</button>
              <button class="xui-btn xui-btn-sm xui-btn-green" onclick="invoiceProjectNow('${p.id}')">Invoice Unbilled Work</button>
            </div>
          </div>
        </div>
      `).join('')}
    </div>
  `;
}

function openProjectModal() {
  openModal('New Project', `
    <div class="form-grid">
      <div class="field"><label>Project Name *</label><input id="pr-name" placeholder="e.g. Cloud Migration" /></div>
      <div class="field"><label>Customer</label><select id="pr-contact">${contactOptionsHtml()}</select></div>
      <div class="field"><label>Estimate (NZD)</label><input id="pr-est" type="number" value="12000" /></div>
      <div class="field"><label>Deadline</label><input id="pr-dl" type="date" value="${todayISO(45)}" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitProject()">Create Project</button>
  `);
}

async function submitProject() {
  await api('/api/projects', {
    method: 'POST',
    body: {
      name: document.getElementById('pr-name').value,
      contact_id: document.getElementById('pr-contact').value,
      estimate_amount: parseFloat(document.getElementById('pr-est').value) || 0,
      deadline: document.getElementById('pr-dl').value,
    },
  });
  closeModal();
  toast('Project created');
  navigate('projects');
}

async function openProjectDetail(projectId, pname) {
  const d = await api(`/api/projects/${projectId}`);
  const taskOpts = d.tasks.map(t => `<option value="${t.id}">${esc(t.name)} (${money(t.rate)}/hr)</option>`).join('');
  openModal(`Project: ${pname}`, `
    <div class="xui-grid-2" style="margin-bottom:14px;">
      <div class="kpi-box">
        <strong>Log Time Entry</strong>
        <div class="field" style="margin-top:6px;"><label>Task</label><select id="pt-task">${taskOpts}</select></div>
        <div class="form-grid">
          <div class="field"><label>Minutes</label><input id="pt-mins" type="number" value="120" /></div>
          <div class="field"><label>Date</label><input id="pt-date" type="date" value="${todayISO(0)}" /></div>
        </div>
        <div class="field"><label>Notes</label><input id="pt-desc" placeholder="Work completed" /></div>
        <button class="xui-btn xui-btn-primary xui-btn-sm" style="margin-top:8px;" onclick="submitProjectTime('${projectId}','${esc(pname)}')">+ Add Time</button>
      </div>
      <div class="kpi-box">
        <strong>Add Project Expense</strong>
        <div class="field" style="margin-top:6px;"><label>Description</label><input id="pe-desc" placeholder="Software license / Travel" /></div>
        <div class="form-grid">
          <div class="field"><label>Cost</label><input id="pe-cost" type="number" value="100" /></div>
          <div class="field"><label>Charge Client</label><input id="pe-chg" type="number" value="120" /></div>
        </div>
        <button class="xui-btn xui-btn-sm" style="margin-top:8px;" onclick="submitProjectExp('${projectId}','${esc(pname)}')">+ Add Expense</button>
      </div>
    </div>
    <h4>Logged Time Entries (${d.time_entries.length})</h4>
    <table class="xui-table">
      <thead><tr><th>Date</th><th>Task</th><th>User</th><th>Description</th><th class="num">Hours</th><th>Status</th></tr></thead>
      <tbody>
        ${d.time_entries.map(t => `<tr><td>${esc(t.date)}</td><td>${esc(t.task_name)}</td><td>${esc(t.user_name)}</td><td>${esc(t.description)}</td><td class="num">${(t.duration_minutes / 60).toFixed(2)}</td><td>${badge(t.status)}</td></tr>`).join('')}
      </tbody>
    </table>
  `, `<button class="xui-btn" onclick="closeModal()">Close</button>`);
}

async function submitProjectTime(projectId, pname) {
  await api(`/api/projects/${projectId}/time`, {
    method: 'POST',
    body: {
      task_id: document.getElementById('pt-task').value,
      duration_minutes: parseInt(document.getElementById('pt-mins').value, 10) || 60,
      date: document.getElementById('pt-date').value,
      description: document.getElementById('pt-desc').value,
    },
  });
  toast('Time entry logged');
  openProjectDetail(projectId, pname);
}

async function submitProjectExp(projectId, pname) {
  await api(`/api/projects/${projectId}/expenses`, {
    method: 'POST',
    body: {
      description: document.getElementById('pe-desc').value || 'Expense',
      date: todayISO(0),
      cost_amount: parseFloat(document.getElementById('pe-cost').value) || 0,
      charge_amount: parseFloat(document.getElementById('pe-chg').value) || 0,
    },
  });
  toast('Project expense added');
  openProjectDetail(projectId, pname);
}

async function invoiceProjectNow(projectId) {
  const inv = await api(`/api/projects/${projectId}/invoice`, { method: 'POST' });
  toast(`Created Draft Invoice ${inv.invoice_number} from project time & expenses`);
  navigate('invoices');
}

// ==================== NZ PAYROLL ====================

async function renderPayroll(root) {
  const [emps, runs, leaves] = await Promise.all([
    api('/api/payroll/employees'),
    api('/api/payroll/pay-runs'),
    api('/api/payroll/leave'),
  ]);

  root.innerHTML = `
    <div class="xui-page-header">
      <div>
        <h1 class="xui-page-title">Payroll (New Zealand — PAYE, ACC &amp; KiwiSaver)</h1>
        <div class="muted small">2025/2026 NZ IRD Progressive Brackets • Auto-posts Balanced GL Journals</div>
      </div>
      <div class="xui-actions">
        <button class="xui-btn xui-btn-primary" onclick="openPayRunModal()">+ Add Pay Run</button>
        <button class="xui-btn" onclick="openEmployeeModal()">+ Add Employee</button>
      </div>
    </div>

    <div class="xui-card">
      <div class="xui-card-header"><h3 class="xui-card-title">Pay Runs</h3></div>
      <div class="xui-table-wrap"><table class="xui-table">
        <thead><tr><th>Period</th><th>Payment Date</th><th class="num">Gross</th><th class="num">PAYE + ACC</th><th class="num">KiwiSaver (Emp/Er)</th><th class="num">Net Pay</th><th>Status</th><th>Actions</th></tr></thead>
        <tbody>
          ${runs.map((r, idx) => `
            <tr>
              <td><strong>${esc(r.period_start)} → ${esc(r.period_end)}</strong><div class="muted small">${esc(r.pay_frequency)}</div></td>
              <td>${esc(r.payment_date)}</td>
              <td class="num">${money(r.total_gross)}</td>
              <td class="num">${money(r.total_paye)}</td>
              <td class="num">${money(r.total_kiwisaver_emp)} / ${money(r.total_kiwisaver_er)}</td>
              <td class="num"><strong>${money(r.total_net)}</strong></td>
              <td>${badge(r.status)}</td>
              <td>
                <button class="xui-btn xui-btn-sm" onclick="viewPayslips(${idx})">Payslips</button>
                ${r.status === 'DRAFT' ? `<button class="xui-btn xui-btn-sm xui-btn-green" onclick="postPayRunNow('${r.id}')">Post Pay Run</button>` : ''}
              </td>
            </tr>
          `).join('')}
        </tbody>
      </table></div>
    </div>

    <div class="xui-grid-2">
      <div class="xui-card">
        <div class="xui-card-header"><h3 class="xui-card-title">Employees (${emps.length})</h3></div>
        <div class="xui-table-wrap"><table class="xui-table">
          <thead><tr><th>Employee</th><th>Tax Code</th><th class="num">Salary / Yr</th><th class="num">KS %</th><th class="num">Annual Leave</th></tr></thead>
          <tbody>
            ${emps.map(e => `<tr><td><strong>${esc(e.first_name)} ${esc(e.last_name)}</strong><div class="muted small">${esc(e.job_title)} • IRD ${esc(e.ird_number)}</div></td><td>${badge(e.tax_code)}</td><td class="num">${money(e.salary_annual)}</td><td class="num">${e.kiwisaver_employee_rate}%</td><td class="num">${e.annual_leave_balance_hours}h</td></tr>`).join('')}
          </tbody>
        </table></div>
      </div>

      <div class="xui-card">
        <div class="xui-card-header"><h3 class="xui-card-title">Leave Requests</h3></div>
        <div class="xui-table-wrap"><table class="xui-table">
          <thead><tr><th>Employee</th><th>Type</th><th>Dates</th><th class="num">Hrs</th><th>Status</th><th>Action</th></tr></thead>
          <tbody>
            ${leaves.map(l => `
              <tr>
                <td><strong>${esc(l.employee_name)}</strong></td>
                <td>${esc(l.leave_type)}</td>
                <td class="small">${esc(l.start_date)} → ${esc(l.end_date)}</td>
                <td class="num">${l.hours}</td>
                <td>${badge(l.status)}</td>
                <td>${l.status === 'PENDING' ? `<button class="xui-btn xui-btn-sm xui-btn-green" onclick="approveLeave('${l.id}')">Approve</button>` : '—'}</td>
              </tr>
            `).join('')}
          </tbody>
        </table></div>
      </div>
    </div>
  `;
  window._lastPayRuns = runs;
}

function viewPayslips(idx) {
  const r = window._lastPayRuns[idx];
  openModal(`Payslips — ${r.period_start} to ${r.period_end}`, `
    <table class="xui-table">
      <thead><tr><th>Employee</th><th class="num">Hours</th><th class="num">Gross</th><th class="num">PAYE</th><th class="num">ACC</th><th class="num">KS Emp</th><th class="num">KS Er</th><th class="num">Net Pay</th></tr></thead>
      <tbody>
        ${r.payslips.map(p => `<tr><td><strong>${esc(p.employee_name)}</strong></td><td class="num">${p.ordinary_hours}</td><td class="num">${money(p.gross_earnings)}</td><td class="num">${money(p.paye_tax)}</td><td class="num">${money(p.acc_levy)}</td><td class="num">${money(p.kiwisaver_employee)}</td><td class="num">${money(p.kiwisaver_employer)}</td><td class="num"><strong>${money(p.net_pay)}</strong></td></tr>`).join('')}
      </tbody>
    </table>
  `, `<button class="xui-btn" onclick="window.print()">🖨 Print Payslips</button><button class="xui-btn xui-btn-primary" onclick="closeModal()">Close</button>`);
}

function openPayRunModal() {
  openModal('Create Draft Pay Run', `
    <div class="form-grid">
      <div class="field"><label>Pay Frequency</label><select id="pr-freq"><option value="FORTNIGHTLY">Fortnightly</option><option value="WEEKLY">Weekly</option><option value="MONTHLY">Monthly</option></select></div>
      <div class="field"><label>Payment Date</label><input id="pr-pdate" type="date" value="${todayISO(2)}" /></div>
      <div class="field"><label>Period Start</label><input id="pr-start" type="date" value="${todayISO(-13)}" /></div>
      <div class="field"><label>Period End</label><input id="pr-end" type="date" value="${todayISO(0)}" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitPayRun()">Calculate Draft Pay Run</button>
  `);
}

async function submitPayRun() {
  await api('/api/payroll/pay-runs', {
    method: 'POST',
    body: {
      pay_frequency: document.getElementById('pr-freq').value,
      period_start: document.getElementById('pr-start').value,
      period_end: document.getElementById('pr-end').value,
      payment_date: document.getElementById('pr-pdate').value,
    },
  });
  closeModal();
  toast('Draft pay run calculated');
  navigate('payroll');
}

async function postPayRunNow(id) {
  await api(`/api/payroll/pay-runs/${id}/post`, { method: 'POST' });
  toast('Pay run posted to General Ledger & leave accrued!');
  navigate('payroll');
}

function openEmployeeModal() {
  openModal('Add NZ Employee', `
    <div class="form-grid">
      <div class="field"><label>First Name *</label><input id="em-fn" /></div>
      <div class="field"><label>Last Name *</label><input id="em-ln" /></div>
      <div class="field"><label>Email</label><input id="em-email" /></div>
      <div class="field"><label>Job Title</label><input id="em-title" /></div>
      <div class="field"><label>Annual Salary (NZD)</label><input id="em-sal" type="number" value="85000" /></div>
      <div class="field"><label>IRD Tax Code</label><select id="em-tc"><option value="M">M (Primary)</option><option value="S">S (Secondary 17.5%)</option><option value="SH">SH (Secondary 30%)</option></select></div>
      <div class="field"><label>KiwiSaver Employee %</label><select id="em-ks"><option value="3">3%</option><option value="4">4%</option><option value="6">6%</option><option value="8">8%</option><option value="0">0%</option></select></div>
      <div class="field"><label>Start Date</label><input id="em-sd" type="date" value="${todayISO(0)}" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitEmployee()">Save Employee</button>
  `);
}

async function submitEmployee() {
  await api('/api/payroll/employees', {
    method: 'POST',
    body: {
      first_name: document.getElementById('em-fn').value,
      last_name: document.getElementById('em-ln').value,
      email: document.getElementById('em-email').value,
      job_title: document.getElementById('em-title').value,
      salary_annual: parseFloat(document.getElementById('em-sal').value) || 0,
      tax_code: document.getElementById('em-tc').value,
      kiwisaver_employee_rate: parseFloat(document.getElementById('em-ks').value) || 3,
      start_date: document.getElementById('em-sd').value,
    },
  });
  closeModal();
  toast('Employee added');
  navigate('payroll');
}

async function approveLeave(id) {
  await api(`/api/payroll/leave/${id}/status`, { method: 'PUT', body: { status: 'APPROVED' } });
  toast('Leave approved & balance updated');
  navigate('payroll');
}

// ==================== FILES LIBRARY ====================

async function renderFiles(root) {
  const data = await api('/api/files');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Files Library</h1>
      <div class="xui-actions">
        <input type="file" id="file-upload-input" style="display:none" onchange="doFileUpload(this)" />
        <button class="xui-btn xui-btn-primary" onclick="document.getElementById('file-upload-input').click()">⬆ Upload File</button>
      </div>
    </div>
    <div class="xui-grid-3" style="margin-bottom:16px;">
      ${data.folders.map(f => `<div class="kpi-box"><div class="kpi-label">📁 Folder</div><div class="kpi-val" style="font-size:17px;">${esc(f.name)}</div><div class="small muted">${f.file_count} file(s)</div></div>`).join('')}
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>File Name</th><th>Type</th><th class="num">Size</th><th>Uploaded</th><th>Action</th></tr></thead>
      <tbody>
        ${data.files.length === 0 ? '<tr><td colspan="5" class="muted" style="text-align:center;padding:24px;">No files uploaded yet. Click "Upload File" to store receipts or contracts locally.</td></tr>' : data.files.map(f => `
          <tr>
            <td><strong>${esc(f.name)}</strong></td>
            <td class="small muted">${esc(f.mime_type)}</td>
            <td class="num">${(f.size_bytes / 1024).toFixed(1)} KB</td>
            <td class="small">${esc(f.created_at.slice(0, 19).replace('T', ' '))}</td>
            <td><a class="xui-btn xui-btn-sm" href="/api/files/${f.id}/content" target="_blank">Download</a></td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

async function doFileUpload(input) {
  if (!input.files || !input.files[0]) return;
  const fd = new FormData();
  fd.append('file', input.files[0]);
  await api('/api/files', { method: 'POST', body: fd });
  toast('File stored locally in Files Library');
  navigate('files');
}

// ==================== HISTORY & SETTINGS ====================

async function renderHistory(root) {
  const list = await api('/api/history');
  root.innerHTML = `
    <div class="xui-page-header"><h1 class="xui-page-title">History &amp; Activity Audit Trail</h1></div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Timestamp</th><th>Entity</th><th>Action</th><th>Details</th><th>User</th></tr></thead>
      <tbody>
        ${list.map(h => `<tr><td class="small muted">${esc(h.created_at.slice(0, 19).replace('T', ' '))}</td><td>${badge(h.entity_type)}</td><td><strong>${esc(h.action)}</strong></td><td>${esc(h.details)}</td><td>${esc(h.user_name)}</td></tr>`).join('')}
      </tbody>
    </table></div></div>
  `;
}

async function renderSettings(root) {
  const [org, currencies, tracking, webhooks] = await Promise.all([
    api('/api/organisation'),
    api('/api/currencies'),
    api('/api/tracking-categories'),
    api('/api/webhooks'),
  ]);

  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Organisation Settings, Multi-Currency &amp; Xero API</h1>
      <button class="xui-btn xui-btn-danger" onclick="resetDemoNow()">↻ Reset Demo Company (NZ)</button>
    </div>

    <div class="xui-grid-2">
      <div class="xui-card">
        <div class="xui-card-header"><h3 class="xui-card-title">Organisation Details &amp; Lock Date</h3></div>
        <div class="xui-card-body">
          <div class="form-grid">
            <div class="field"><label>Display Name</label><input id="org-name" value="${esc(org.name)}" /></div>
            <div class="field"><label>Legal Name</label><input id="org-legal" value="${esc(org.legal_name)}" /></div>
            <div class="field"><label>GST / IRD Number</label><input id="org-tax" value="${esc(org.tax_number)}" /></div>
            <div class="field"><label>Base Currency</label><input id="org-curr" value="${esc(org.base_currency)}" /></div>
            <div class="field"><label>Lock Date (prevents edits on/before)</label><input id="org-lock" type="date" value="${esc(org.lock_date || '')}" /></div>
            <div class="field"><label>Email</label><input id="org-email" value="${esc(org.email)}" /></div>
          </div>
          <button class="xui-btn xui-btn-primary" onclick="saveOrgSettings()">Save Organisation Settings</button>
        </div>
      </div>

      <div class="xui-card">
        <div class="xui-card-header"><h3 class="xui-card-title">Multi-Currency Exchange Rates (Base: ${esc(org.base_currency)})</h3></div>
        <div class="xui-table-wrap"><table class="xui-table">
          <thead><tr><th>Code</th><th>Currency</th><th class="num">Rate (1 ${esc(org.base_currency)} =)</th></tr></thead>
          <tbody>
            ${currencies.map(c => `<tr><td><strong>${esc(c.code)}</strong></td><td>${esc(c.description)}</td><td class="num">${c.rate_to_base}</td></tr>`).join('')}
          </tbody>
        </table></div>
      </div>
    </div>

    <div class="xui-grid-2">
      <div class="xui-card">
        <div class="xui-card-header"><h3 class="xui-card-title">Tracking Categories</h3></div>
        <div class="xui-card-body">
          ${tracking.map(tc => `
            <div style="margin-bottom:10px;">
              <strong>${esc(tc.name)}</strong>: ${tc.options.map(o => `<span class="badge badge-authorised">${esc(o.name)}</span>`).join(' ')}
            </div>
          `).join('')}
        </div>
      </div>

      <div class="xui-card">
        <div class="xui-card-header"><h3 class="xui-card-title">Xero OpenAPI v2.0 Endpoints &amp; Webhooks</h3></div>
        <div class="xui-card-body">
          <div class="small muted" style="margin-bottom:8px;">Canonical Xero-compatible REST endpoints hosted locally:</div>
          <div style="display:flex;flex-wrap:wrap;gap:6px;margin-bottom:10px;">
            ${['/api.xro/2.0/Organisation', '/api.xro/2.0/Accounts', '/api.xro/2.0/Contacts', '/api.xro/2.0/Invoices', '/api.xro/2.0/Items', '/api.xro/2.0/Reports/ProfitAndLoss', '/api.xro/2.0/Reports/BalanceSheet', '/api.xro/2.0/Reports/TrialBalance', '/assets.xro/1.0/Assets', '/projects.xro/2.0/Projects', '/payroll.xro/2.0/Employees'].map(u => `<a class="xui-btn xui-btn-sm" href="${u}" target="_blank">${u}</a>`).join('')}
          </div>
          <div class="small">Recorded webhook events: <strong>${webhooks.events.length}</strong></div>
        </div>
      </div>
    </div>
  `;
}

async function saveOrgSettings() {
  await api('/api/organisation', {
    method: 'PUT',
    body: {
      name: document.getElementById('org-name').value,
      legal_name: document.getElementById('org-legal').value,
      tax_number: document.getElementById('org-tax').value,
      base_currency: document.getElementById('org-curr').value,
      lock_date: document.getElementById('org-lock').value,
      email: document.getElementById('org-email').value,
    },
  });
  await refreshCache();
  toast('Organisation settings saved');
}

async function resetDemoNow() {
  if (!confirm('Reset Demo Company (NZ) back to its fresh seeded state?')) return;
  await api('/api/demo/reset', { method: 'POST' });
  await refreshCache();
  toast('Demo Company (NZ) reset!');
  navigate('dashboard');
}
