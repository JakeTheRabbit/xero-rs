// Shared Xero Local Rust SPA core utilities, router, cache, modals & JAX assistant

window.XeroApp = {
  route: 'dashboard',
  routeParam: null,
  cache: {
    contacts: [],
    accounts: [],
    taxRates: [],
    items: [],
    currencies: [],
    org: null,
  },
};

async function api(path, opts = {}) {
  const headers = opts.body instanceof FormData ? {} : { 'Content-Type': 'application/json' };
  const res = await fetch(path, {
    method: opts.method || 'GET',
    headers: { ...headers, ...(opts.headers || {}) },
    body: opts.body instanceof FormData ? opts.body : opts.body ? JSON.stringify(opts.body) : undefined,
  });
  const text = await res.text();
  let data;
  try { data = JSON.parse(text); } catch { data = text; }
  if (!res.ok) {
    const msg = (data && data.error) ? data.error : `HTTP ${res.status}`;
    toast(msg, 'err');
    throw new Error(msg);
  }
  return data;
}

function money(n, curr = '') {
  const num = Number(n || 0);
  const abs = Math.abs(num).toLocaleString('en-NZ', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  const sign = num < 0 ? '-' : '';
  return `${curr ? curr + ' ' : ''}${sign}$${abs}`;
}

function esc(s) {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function todayISO(offsetDays = 0) {
  const d = new Date(Date.now() + offsetDays * 86400000);
  return d.toISOString().slice(0, 10);
}

function badge(status, isOverdue = false) {
  const s = isOverdue ? 'OVERDUE' : String(status || '').toUpperCase();
  const cls = 'badge-' + s.toLowerCase().replace(/[^a-z]/g, '');
  return `<span class="badge ${cls}">${esc(s)}</span>`;
}

function toast(msg, kind = 'ok') {
  const c = document.getElementById('toast-container');
  const el = document.createElement('div');
  el.className = `xui-toast ${kind}`;
  el.textContent = msg;
  c.appendChild(el);
  setTimeout(() => el.remove(), 3800);
}

function openModal(title, bodyHtml, footerHtml = '') {
  document.getElementById('modal-box').innerHTML = `
    <div class="xui-modal-header">
      <strong>${title}</strong>
      <button class="xui-btn-ghost" onclick="closeModal()">✕</button>
    </div>
    <div class="xui-modal-body">${bodyHtml}</div>
    ${footerHtml ? `<div class="xui-modal-footer">${footerHtml}</div>` : ''}
  `;
  document.getElementById('modal-backdrop').classList.remove('hidden');
}

function closeModal() {
  document.getElementById('modal-backdrop').classList.add('hidden');
}

async function refreshCache() {
  const [org, contacts, accounts, taxRates, items, currencies] = await Promise.all([
    api('/api/organisation'),
    api('/api/contacts'),
    api('/api/accounts'),
    api('/api/tax-rates'),
    api('/api/items'),
    api('/api/currencies'),
  ]);
  XeroApp.cache = { org, contacts, accounts, taxRates, items, currencies };
  const lbl = document.getElementById('org-name-label');
  if (lbl && org) lbl.textContent = org.name;
}

async function navigate(route, param = null) {
  XeroApp.route = route;
  XeroApp.routeParam = param;
  document.querySelectorAll('.xui-nav-item').forEach(el => el.classList.remove('active'));
  const navMap = {
    dashboard: 'dashboard',
    invoices: 'business', bills: 'business', quotes: 'business', 'purchase-orders': 'business',
    repeating: 'business', 'credit-notes': 'business', expenses: 'business', items: 'business', analytics: 'business',
    banking: 'accounting', reconcile: 'accounting', 'bank-rules': 'accounting', reports: 'accounting',
    gst: 'accounting', accounts: 'accounting', 'manual-journals': 'accounting', 'fixed-assets': 'accounting',
    budgets: 'accounting', history: 'accounting',
    projects: 'projects', payroll: 'payroll', contacts: 'contacts',
  };
  const navKey = navMap[route];
  if (navKey) {
    const btn = document.querySelector(`.xui-nav-item[data-nav="${navKey}"]`);
    if (btn) btn.classList.add('active');
  }

  const root = document.getElementById('app-root');
  root.innerHTML = `<div class="xui-loading">Loading...</div>`;
  try {
    switch (route) {
      case 'dashboard': return await renderDashboard(root);
      case 'invoices': return await renderInvoices(root, 'ACCREC');
      case 'bills': return await renderInvoices(root, 'ACCPAY');
      case 'quotes': return await renderQuotes(root);
      case 'purchase-orders': return await renderPurchaseOrders(root);
      case 'repeating': return await renderRepeatingInvoices(root);
      case 'credit-notes': return await renderCreditNotes(root);
      case 'expenses': return await renderExpenses(root);
      case 'items': return await renderItems(root);
      case 'contacts': return await renderContacts(root);
      case 'banking': return await renderBanking(root);
      case 'reconcile': return await renderReconcile(root, param || '090');
      case 'bank-rules': return await renderBankRules(root);
      case 'accounts': return await renderChartOfAccounts(root);
      case 'manual-journals': return await renderManualJournals(root);
      case 'reports': return await renderReports(root, param || 'profit-and-loss');
      case 'gst': return await renderGstReturn(root);
      case 'analytics': return await renderAnalytics(root);
      case 'budgets': return await renderBudgets(root);
      case 'fixed-assets': return await renderFixedAssets(root);
      case 'projects': return await renderProjects(root);
      case 'payroll': return await renderPayroll(root);
      case 'files': return await renderFiles(root);
      case 'history': return await renderHistory(root);
      case 'settings': return await renderSettings(root);
      default: return await renderDashboard(root);
    }
  } catch (err) {
    root.innerHTML = `<div class="xui-card"><div class="xui-card-body text-red">Error: ${esc(err.message)}</div></div>`;
  }
}

// ==================== GLOBAL SEARCH ====================

function openSearchModal() {
  openModal('Global Search', `
    <div class="field">
      <input id="global-search-input" type="text" placeholder="Search contacts, invoices, bills, accounts..." oninput="runGlobalSearch(this.value)" autofocus />
    </div>
    <div id="global-search-results" style="margin-top:12px;">
      <div class="muted small">Type at least 2 characters to search across your entire Xero ledger.</div>
    </div>
  `);
  setTimeout(() => document.getElementById('global-search-input')?.focus(), 50);
}

async function runGlobalSearch(q) {
  const box = document.getElementById('global-search-results');
  if (!q || q.trim().length < 2) {
    box.innerHTML = `<div class="muted small">Type at least 2 characters...</div>`;
    return;
  }
  const r = await api(`/api/search?q=${encodeURIComponent(q)}`);
  let html = '';
  if (r.contacts.length) {
    html += `<div class="xui-dd-group">Contacts</div>` + r.contacts.map(c =>
      `<div style="padding:6px 0;border-bottom:1px solid #eee;display:flex;justify-content:space-between;">
        <span><strong>${esc(c.name)}</strong> <span class="muted small">${esc(c.email)}</span></span>
        <button class="xui-btn xui-btn-sm" onclick="closeModal();navigate('contacts')">Open</button>
      </div>`
    ).join('');
  }
  if (r.invoices.length) {
    html += `<div class="xui-dd-group" style="margin-top:10px;">Invoices &amp; Bills</div>` + r.invoices.map(i =>
      `<div style="padding:6px 0;border-bottom:1px solid #eee;display:flex;justify-content:space-between;align-items:center;">
        <span><strong>${esc(i.number)}</strong> — ${esc(i.contact)} (${money(i.total)}) ${badge(i.status)}</span>
        <button class="xui-btn xui-btn-sm" onclick="closeModal();navigate('${i.type === 'ACCREC' ? 'invoices' : 'bills'}')">View</button>
      </div>`
    ).join('');
  }
  if (r.accounts.length) {
    html += `<div class="xui-dd-group" style="margin-top:10px;">Accounts</div>` + r.accounts.map(a =>
      `<div style="padding:6px 0;border-bottom:1px solid #eee;display:flex;justify-content:space-between;">
        <span><strong>${esc(a.code)}</strong> ${esc(a.name)} <span class="muted small">(${esc(a.type)})</span></span>
        <button class="xui-btn xui-btn-sm" onclick="closeModal();navigate('accounts')">Chart</button>
      </div>`
    ).join('');
  }
  box.innerHTML = html || `<div class="muted">No results found for "${esc(q)}".</div>`;
}

// ==================== JAX AI ASSISTANT ====================

function toggleJaxDrawer() {
  document.getElementById('jax-drawer').classList.toggle('hidden');
}

async function askJax(text) {
  document.getElementById('jax-input').value = text;
  await submitJax();
}

async function submitJax() {
  const input = document.getElementById('jax-input');
  const prompt = input.value.trim();
  if (!prompt) return;
  input.value = '';
  const box = document.getElementById('jax-messages');
  box.innerHTML += `<div class="jax-msg user">${esc(prompt)}</div>`;
  const res = await api('/api/jax/query', { method: 'POST', body: { prompt } });
  box.innerHTML += `
    <div class="jax-msg bot">
      <div>${esc(res.answer)}</div>
      <div style="margin-top:6px;">
        <button class="xui-btn xui-btn-sm" onclick="navigate('${esc(res.suggested_route)}')">Open ${esc(res.suggested_route)} →</button>
      </div>
    </div>`;
  box.scrollTop = box.scrollHeight;
}

// ==================== SHARED QUICK-CREATE MODALS ====================

function contactOptionsHtml(filter = null) {
  return XeroApp.cache.contacts
    .filter(c => !filter || (filter === 'customer' ? c.is_customer : c.is_supplier))
    .map(c => `<option value="${c.id}">${esc(c.name)}</option>`)
    .join('');
}

function accountOptionsHtml(defaultCode = '200', onlyBank = false) {
  return XeroApp.cache.accounts
    .filter(a => !onlyBank || a.account_type === 'BANK')
    .map(a => `<option value="${a.code}" ${a.code === defaultCode ? 'selected' : ''}>${esc(a.code)} - ${esc(a.name)}</option>`)
    .join('');
}

function taxOptionsHtml(defaultTax = 'OUTPUT2') {
  return XeroApp.cache.taxRates
    .map(t => `<option value="${t.tax_type}" ${t.tax_type === defaultTax ? 'selected' : ''}>${esc(t.name)} (${Math.round(t.rate * 100)}%)</option>`)
    .join('');
}

function openInvoiceModal(invType = 'ACCREC') {
  const isSale = invType === 'ACCREC';
  const defAcc = isSale ? '200' : '429';
  const defTax = isSale ? 'OUTPUT2' : 'INPUT2';
  const itemOpts = `<option value="">(None)</option>` + XeroApp.cache.items.map(i => `<option value="${esc(i.code)}">${esc(i.code)} - ${esc(i.name)}</option>`).join('');

  openModal(isSale ? 'New Sales Invoice' : 'New Purchase Bill', `
    <div class="form-grid-3">
      <div class="field"><label>${isSale ? 'Customer' : 'Supplier'}</label><select id="inv-contact">${contactOptionsHtml()}</select></div>
      <div class="field"><label>Date</label><input id="inv-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Due Date</label><input id="inv-due" type="date" value="${todayISO(20)}" /></div>
    </div>
    <div class="form-grid-3">
      <div class="field"><label>Reference</label><input id="inv-ref" placeholder="PO / Project ref" /></div>
      <div class="field"><label>Amounts are</label>
        <select id="inv-lat"><option value="Exclusive">Tax Exclusive</option><option value="Inclusive">Tax Inclusive</option><option value="NoTax">No Tax</option></select>
      </div>
      <div class="field"><label>Currency</label>
        <select id="inv-curr">${XeroApp.cache.currencies.map(c => `<option value="${c.code}">${c.code}</option>`).join('')}</select>
      </div>
    </div>
    <div style="margin:10px 0 6px;display:flex;justify-content:space-between;align-items:center;">
      <strong>Line Items</strong>
      <button class="xui-btn xui-btn-sm" onclick="addInvLineRow('${defAcc}','${defTax}')">+ Add Line</button>
    </div>
    <table class="xui-table" id="inv-lines-table">
      <thead><tr><th>Item</th><th>Description</th><th style="width:65px">Qty</th><th style="width:95px">Unit Price</th><th>Account</th><th>Tax</th><th></th></tr></thead>
      <tbody id="inv-lines-body"></tbody>
    </table>
    <template id="inv-item-opts">${itemOpts}</template>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn" onclick="submitInvoice('${invType}','DRAFT')">Save as Draft</button>
    <button class="xui-btn xui-btn-green" onclick="submitInvoice('${invType}','AUTHORISED')">Approve &amp; Post</button>
  `);
  addInvLineRow(defAcc, defTax);
}

function addInvLineRow(defAcc, defTax) {
  const tbody = document.getElementById('inv-lines-body');
  const itemOpts = document.getElementById('inv-item-opts').innerHTML;
  const tr = document.createElement('tr');
  tr.innerHTML = `
    <td><select class="l-item" onchange="fillItemLine(this)">${itemOpts}</select></td>
    <td><input class="l-desc" placeholder="Description" /></td>
    <td><input class="l-qty" type="number" step="0.01" value="1" /></td>
    <td><input class="l-price" type="number" step="0.01" value="0" /></td>
    <td><select class="l-acc">${accountOptionsHtml(defAcc)}</select></td>
    <td><select class="l-tax">${taxOptionsHtml(defTax)}</select></td>
    <td><button class="xui-btn-ghost" onclick="this.closest('tr').remove()">✕</button></td>
  `;
  tbody.appendChild(tr);
}

function fillItemLine(sel) {
  const item = XeroApp.cache.items.find(i => i.code === sel.value);
  if (!item) return;
  const tr = sel.closest('tr');
  tr.querySelector('.l-desc').value = item.name;
  tr.querySelector('.l-price').value = item.sale_price;
  tr.querySelector('.l-acc').value = item.sale_account_code;
}

async function submitInvoice(invType, status) {
  const rows = [...document.querySelectorAll('#inv-lines-body tr')];
  const lines = rows.map(tr => ({
    item_code: tr.querySelector('.l-item').value,
    description: tr.querySelector('.l-desc').value || 'Line item',
    quantity: parseFloat(tr.querySelector('.l-qty').value) || 1,
    unit_amount: parseFloat(tr.querySelector('.l-price').value) || 0,
    discount_rate: 0,
    account_code: tr.querySelector('.l-acc').value,
    tax_type: tr.querySelector('.l-tax').value,
  }));
  await api('/api/invoices', {
    method: 'POST',
    body: {
      invoice_type: invType,
      contact_id: document.getElementById('inv-contact').value,
      date: document.getElementById('inv-date').value,
      due_date: document.getElementById('inv-due').value,
      reference: document.getElementById('inv-ref').value,
      line_amount_types: document.getElementById('inv-lat').value,
      currency_code: document.getElementById('inv-curr').value,
      status,
      lines,
    },
  });
  closeModal();
  toast(`${invType === 'ACCREC' ? 'Invoice' : 'Bill'} saved (${status})`);
  navigate(invType === 'ACCREC' ? 'invoices' : 'bills');
}

function openContactModal() {
  openModal('New Contact', `
    <div class="form-grid">
      <div class="field"><label>Contact / Organisation Name *</label><input id="c-name" /></div>
      <div class="field"><label>Email</label><input id="c-email" type="email" /></div>
      <div class="field"><label>First Name</label><input id="c-fn" /></div>
      <div class="field"><label>Last Name</label><input id="c-ln" /></div>
      <div class="field"><label>Phone</label><input id="c-phone" /></div>
      <div class="field"><label>City</label><input id="c-city" value="Wellington" /></div>
      <div class="field"><label><input id="c-cust" type="checkbox" checked style="width:auto" /> Customer</label></div>
      <div class="field"><label><input id="c-supp" type="checkbox" style="width:auto" /> Supplier</label></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitContact()">Save Contact</button>
  `);
}

async function submitContact() {
  await api('/api/contacts', {
    method: 'POST',
    body: {
      name: document.getElementById('c-name').value,
      first_name: document.getElementById('c-fn').value,
      last_name: document.getElementById('c-ln').value,
      email: document.getElementById('c-email').value,
      phone: document.getElementById('c-phone').value,
      city: document.getElementById('c-city').value,
      is_customer: document.getElementById('c-cust').checked,
      is_supplier: document.getElementById('c-supp').checked,
    },
  });
  await refreshCache();
  closeModal();
  toast('Contact created');
  navigate('contacts');
}

function openQuoteModal() {
  openModal('New Quote', `
    <div class="form-grid">
      <div class="field"><label>Customer</label><select id="q-contact">${contactOptionsHtml()}</select></div>
      <div class="field"><label>Title</label><input id="q-title" placeholder="Proposal title" /></div>
      <div class="field"><label>Date</label><input id="q-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Expiry Date</label><input id="q-exp" type="date" value="${todayISO(30)}" /></div>
      <div class="field"><label>Description</label><input id="q-desc" placeholder="Scope of work" /></div>
      <div class="field"><label>Amount (Excl. GST)</label><input id="q-amt" type="number" step="0.01" value="1500" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitQuote()">Create Quote</button>
  `);
}

async function submitQuote() {
  await api('/api/quotes', {
    method: 'POST',
    body: {
      contact_id: document.getElementById('q-contact').value,
      title: document.getElementById('q-title').value,
      date: document.getElementById('q-date').value,
      expiry_date: document.getElementById('q-exp').value,
      status: 'SENT',
      lines: [{
        description: document.getElementById('q-desc').value || 'Quoted services',
        quantity: 1,
        unit_amount: parseFloat(document.getElementById('q-amt').value) || 0,
        account_code: '200',
        tax_type: 'OUTPUT2',
      }],
    },
  });
  closeModal();
  toast('Quote created');
  navigate('quotes');
}

function openPOModal() {
  openModal('New Purchase Order', `
    <div class="form-grid">
      <div class="field"><label>Supplier</label><select id="po-contact">${contactOptionsHtml()}</select></div>
      <div class="field"><label>Reference</label><input id="po-ref" placeholder="Order reference" /></div>
      <div class="field"><label>Date</label><input id="po-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Delivery Date</label><input id="po-del" type="date" value="${todayISO(7)}" /></div>
      <div class="field"><label>Item / Description</label><input id="po-desc" placeholder="Goods ordered" /></div>
      <div class="field"><label>Amount (Excl. GST)</label><input id="po-amt" type="number" step="0.01" value="800" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitPO()">Create Purchase Order</button>
  `);
}

async function submitPO() {
  await api('/api/purchase-orders', {
    method: 'POST',
    body: {
      contact_id: document.getElementById('po-contact').value,
      reference: document.getElementById('po-ref').value,
      date: document.getElementById('po-date').value,
      delivery_date: document.getElementById('po-del').value,
      status: 'AUTHORISED',
      lines: [{
        description: document.getElementById('po-desc').value || 'Order item',
        quantity: 1,
        unit_amount: parseFloat(document.getElementById('po-amt').value) || 0,
        account_code: '300',
        tax_type: 'INPUT2',
      }],
    },
  });
  closeModal();
  toast('Purchase Order created');
  navigate('purchase-orders');
}

function openBankTxnModal(txnType = 'SPEND') {
  openModal(txnType === 'RECEIVE' ? 'Receive Money' : 'Spend Money', `
    <div class="form-grid">
      <div class="field"><label>Bank Account</label><select id="bt-bank">${accountOptionsHtml('090', true)}</select></div>
      <div class="field"><label>Contact</label><select id="bt-contact">${contactOptionsHtml()}</select></div>
      <div class="field"><label>Date</label><input id="bt-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Reference</label><input id="bt-ref" /></div>
      <div class="field"><label>Account</label><select id="bt-acc">${accountOptionsHtml(txnType === 'RECEIVE' ? '200' : '429')}</select></div>
      <div class="field"><label>Tax Rate</label><select id="bt-tax">${taxOptionsHtml(txnType === 'RECEIVE' ? 'OUTPUT2' : 'INPUT2')}</select></div>
      <div class="field"><label>Description</label><input id="bt-desc" placeholder="What was this for?" /></div>
      <div class="field"><label>Amount (Incl. GST)</label><input id="bt-amt" type="number" step="0.01" value="115" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-green" onclick="submitBankTxn('${txnType}')">Save Transaction</button>
  `);
}

async function submitBankTxn(txnType) {
  await api('/api/bank-transactions', {
    method: 'POST',
    body: {
      transaction_type: txnType,
      bank_account_code: document.getElementById('bt-bank').value,
      contact_id: document.getElementById('bt-contact').value,
      date: document.getElementById('bt-date').value,
      reference: document.getElementById('bt-ref').value,
      line_amount_types: 'Inclusive',
      lines: [{
        description: document.getElementById('bt-desc').value || txnType,
        quantity: 1,
        unit_amount: parseFloat(document.getElementById('bt-amt').value) || 0,
        account_code: document.getElementById('bt-acc').value,
        tax_type: document.getElementById('bt-tax').value,
      }],
    },
  });
  closeModal();
  toast('Bank transaction posted to GL');
  navigate('banking');
}

function openTransferModal() {
  openModal('Transfer Money Between Bank Accounts', `
    <div class="form-grid">
      <div class="field"><label>From Bank Account</label><select id="tr-from">${accountOptionsHtml('090', true)}</select></div>
      <div class="field"><label>To Bank Account</label><select id="tr-to">${accountOptionsHtml('091', true)}</select></div>
      <div class="field"><label>Date</label><input id="tr-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Amount</label><input id="tr-amt" type="number" step="0.01" value="1000" /></div>
      <div class="field"><label>Reference</label><input id="tr-ref" value="Internal Transfer" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitTransfer()">Transfer</button>
  `);
}

async function submitTransfer() {
  await api('/api/bank-transfers', {
    method: 'POST',
    body: {
      from_bank_account_code: document.getElementById('tr-from').value,
      to_bank_account_code: document.getElementById('tr-to').value,
      date: document.getElementById('tr-date').value,
      amount: parseFloat(document.getElementById('tr-amt').value) || 0,
      reference: document.getElementById('tr-ref').value,
    },
  });
  closeModal();
  toast('Bank transfer posted');
  navigate('banking');
}

function openManualJournalModal() {
  openModal('New Manual Journal', `
    <div class="form-grid">
      <div class="field"><label>Narration *</label><input id="mj-narr" placeholder="e.g. Monthly accrual adjustment" /></div>
      <div class="field"><label>Date</label><input id="mj-date" type="date" value="${todayISO(0)}" /></div>
    </div>
    <table class="xui-table">
      <thead><tr><th>Account</th><th>Description</th><th>Debit</th><th>Credit</th></tr></thead>
      <tbody id="mj-body">
        <tr>
          <td><select class="mj-acc">${accountOptionsHtml('429')}</select></td>
          <td><input class="mj-desc" value="Adjustment debit" /></td>
          <td><input class="mj-dr" type="number" step="0.01" value="500" /></td>
          <td><input class="mj-cr" type="number" step="0.01" value="0" /></td>
        </tr>
        <tr>
          <td><select class="mj-acc">${accountOptionsHtml('800')}</select></td>
          <td><input class="mj-desc" value="Adjustment credit" /></td>
          <td><input class="mj-dr" type="number" step="0.01" value="0" /></td>
          <td><input class="mj-cr" type="number" step="0.01" value="500" /></td>
        </tr>
      </tbody>
    </table>
    <div style="margin-top:8px;">
      <button class="xui-btn xui-btn-sm" onclick="addMjRow()">+ Add Line</button>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-green" onclick="submitManualJournal()">Post Manual Journal</button>
  `);
}

function addMjRow() {
  const tr = document.createElement('tr');
  tr.innerHTML = `
    <td><select class="mj-acc">${accountOptionsHtml('429')}</select></td>
    <td><input class="mj-desc" /></td>
    <td><input class="mj-dr" type="number" step="0.01" value="0" /></td>
    <td><input class="mj-cr" type="number" step="0.01" value="0" /></td>
  `;
  document.getElementById('mj-body').appendChild(tr);
}

async function submitManualJournal() {
  const lines = [...document.querySelectorAll('#mj-body tr')].map(tr => ({
    account_code: tr.querySelector('.mj-acc').value,
    description: tr.querySelector('.mj-desc').value,
    debit: parseFloat(tr.querySelector('.mj-dr').value) || 0,
    credit: parseFloat(tr.querySelector('.mj-cr').value) || 0,
    tax_type: 'NONE',
  }));
  await api('/api/manual-journals', {
    method: 'POST',
    body: {
      narration: document.getElementById('mj-narr').value || 'Manual Journal',
      date: document.getElementById('mj-date').value,
      status: 'POSTED',
      lines,
    },
  });
  closeModal();
  toast('Manual journal posted to General Ledger');
  navigate('manual-journals');
}

function openExpenseModal() {
  openModal('New Expense Claim', `
    <div class="form-grid">
      <div class="field"><label>Claimant</label><input id="ex-claimant" value="Aroha Patel" /></div>
      <div class="field"><label>Date</label><input id="ex-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Description</label><input id="ex-desc" placeholder="Travel / Meals / Supplies" /></div>
      <div class="field"><label>Total (Incl. GST)</label><input id="ex-tot" type="number" step="0.01" value="125.00" /></div>
      <div class="field"><label>Expense Account</label><select id="ex-acc">${accountOptionsHtml('493')}</select></div>
      <div class="field"><label>Tax Rate</label><select id="ex-tax">${taxOptionsHtml('INPUT2')}</select></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitExpense()">Submit Claim</button>
  `);
}

async function submitExpense() {
  await api('/api/expense-claims', {
    method: 'POST',
    body: {
      claimant_name: document.getElementById('ex-claimant').value,
      date: document.getElementById('ex-date').value,
      description: document.getElementById('ex-desc').value || 'Expense',
      total: parseFloat(document.getElementById('ex-tot').value) || 0,
      account_code: document.getElementById('ex-acc').value,
      tax_type: document.getElementById('ex-tax').value,
    },
  });
  closeModal();
  toast('Expense claim submitted');
  navigate('expenses');
}

// Keyboard shortcut Ctrl+K for global search
window.addEventListener('keydown', e => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    openSearchModal();
  }
});

// Boot application
window.addEventListener('DOMContentLoaded', async () => {
  await refreshCache();
  await navigate('dashboard');
});
