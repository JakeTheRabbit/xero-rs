// Core Xero Views: Dashboard, Invoices, Bills, Quotes, Purchase Orders, Repeating, Credit Notes, Expenses, Inventory, Contacts

async function renderDashboard(root) {
  const d = await api('/api/dashboard');
  const monthly = d.analytics.monthly_cashflow || [];
  const maxVal = Math.max(100, ...monthly.flatMap(m => [m.cash_in, m.cash_out]));

  const svgBars = monthly.map((m, idx) => {
    const x = 35 + idx * 82;
    const hIn = Math.round((m.cash_in / maxVal) * 110);
    const hOut = Math.round((m.cash_out / maxVal) * 110);
    return `
      <rect x="${x}" y="${130 - hIn}" width="24" height="${hIn}" rx="2" fill="#13b5ea"><title>In: ${money(m.cash_in)}</title></rect>
      <rect x="${x + 28}" y="${130 - hOut}" width="24" height="${hOut}" rx="2" fill="#94a3b8"><title>Out: ${money(m.cash_out)}</title></rect>
      <text x="${x + 26}" y="148" text-anchor="middle" font-size="11" fill="#5c6a75">${m.month.slice(5)}</text>
    `;
  }).join('');

  root.innerHTML = `
    <div class="xui-page-header">
      <div>
        <h1 class="xui-page-title">Hi there, here's what's happening</h1>
        <div class="muted small">Local Rust Double-Entry Engine • Balanced Ledger • Zero Cloud Dependencies</div>
      </div>
      <div class="xui-actions">
        <button class="xui-btn xui-btn-primary" onclick="openInvoiceModal('ACCREC')">+ New Invoice</button>
        <button class="xui-btn" onclick="openInvoiceModal('ACCPAY')">+ New Bill</button>
        <button class="xui-btn" onclick="navigate('reports')">Reports</button>
      </div>
    </div>

    <div class="xui-grid-2">
      <div>
        ${d.bank_accounts.map(b => `
          <div class="xui-card">
            <div class="xui-card-header">
              <div>
                <div class="xui-card-title">${esc(b.name)}</div>
                <div class="muted small">${esc(b.bank_account_number)} • Account ${esc(b.code)}</div>
              </div>
              <button class="xui-btn xui-btn-primary" onclick="navigate('reconcile','${esc(b.code)}')">
                ${b.unreconciled_count > 0 ? `Reconcile ${b.unreconciled_count} items` : 'Reconciled ✓'}
              </button>
            </div>
            <div class="xui-card-body">
              <div style="display:flex;justify-content:space-between;align-items:baseline;">
                <div>
                  <div class="muted small">Statement balance</div>
                  <div style="font-size:22px;font-weight:700;" class="num">${money(b.statement_balance)}</div>
                </div>
                <div style="text-align:right;">
                  <div class="muted small">Balance in Xero</div>
                  <div style="font-size:18px;font-weight:600;" class="num">${money(b.balance_in_xero)}</div>
                </div>
              </div>
            </div>
          </div>
        `).join('')}

        <div class="xui-card">
          <div class="xui-card-header">
            <h3 class="xui-card-title">Total cash in and out</h3>
            <button class="xui-btn xui-btn-sm" onclick="navigate('analytics')">Cash flow projection →</button>
          </div>
          <div class="xui-card-body">
            <svg viewBox="0 0 540 160" style="width:100%;height:160px;">
              <line x1="25" y1="130" x2="525" y2="130" stroke="#dfe3e8" />
              ${svgBars}
            </svg>
            <div style="display:flex;gap:16px;font-size:12px;color:#5c6a75;margin-top:4px;">
              <span><span style="display:inline-block;width:10px;height:10px;background:#13b5ea;border-radius:2px;"></span> Cash In</span>
              <span><span style="display:inline-block;width:10px;height:10px;background:#94a3b8;border-radius:2px;"></span> Cash Out</span>
            </div>
          </div>
        </div>
      </div>

      <div>
        <div class="xui-card">
          <div class="xui-card-header">
            <h3 class="xui-card-title">Invoices owed to you</h3>
            <button class="xui-btn xui-btn-sm" onclick="openInvoiceModal('ACCREC')">New sales invoice</button>
          </div>
          <div class="xui-card-body">
            <div class="xui-grid-3">
              <div class="kpi-box" style="cursor:pointer" onclick="navigate('invoices')">
                <div class="kpi-label">Draft (${d.invoices_owed.draft_count})</div>
                <div class="kpi-val">${money(d.invoices_owed.draft_total)}</div>
              </div>
              <div class="kpi-box" style="cursor:pointer" onclick="navigate('invoices')">
                <div class="kpi-label">Awaiting payment (${d.invoices_owed.awaiting_count})</div>
                <div class="kpi-val text-blue">${money(d.invoices_owed.awaiting_total)}</div>
              </div>
              <div class="kpi-box" style="cursor:pointer" onclick="navigate('invoices')">
                <div class="kpi-label">Overdue (${d.invoices_owed.overdue_count})</div>
                <div class="kpi-val text-red">${money(d.invoices_owed.overdue_total)}</div>
              </div>
            </div>
          </div>
        </div>

        <div class="xui-card">
          <div class="xui-card-header">
            <h3 class="xui-card-title">Bills you need to pay</h3>
            <button class="xui-btn xui-btn-sm" onclick="openInvoiceModal('ACCPAY')">New bill</button>
          </div>
          <div class="xui-card-body">
            <div class="xui-grid-3">
              <div class="kpi-box" style="cursor:pointer" onclick="navigate('bills')">
                <div class="kpi-label">Draft (${d.bills_to_pay.draft_count})</div>
                <div class="kpi-val">${money(d.bills_to_pay.draft_total)}</div>
              </div>
              <div class="kpi-box" style="cursor:pointer" onclick="navigate('bills')">
                <div class="kpi-label">Awaiting payment (${d.bills_to_pay.awaiting_count})</div>
                <div class="kpi-val">${money(d.bills_to_pay.awaiting_total)}</div>
              </div>
              <div class="kpi-box" style="cursor:pointer" onclick="navigate('bills')">
                <div class="kpi-label">Overdue (${d.bills_to_pay.overdue_count})</div>
                <div class="kpi-val text-red">${money(d.bills_to_pay.overdue_total)}</div>
              </div>
            </div>
          </div>
        </div>

        <div class="xui-card">
          <div class="xui-card-header">
            <h3 class="xui-card-title">Account watchlist</h3>
            <button class="xui-btn xui-btn-sm" onclick="navigate('accounts')">Chart of accounts</button>
          </div>
          <div class="xui-table-wrap">
            <table class="xui-table">
              <thead><tr><th>Account</th><th class="num">This month</th><th class="num">YTD</th></tr></thead>
              <tbody>
                ${d.watchlist.map(w => `
                  <tr>
                    <td><strong>${esc(w.name)}</strong> <span class="muted small">(${esc(w.code)})</span></td>
                    <td class="num">${money(w.this_month)}</td>
                    <td class="num"><strong>${money(w.ytd)}</strong></td>
                  </tr>
                `).join('')}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  `;
}

// ==================== INVOICES & BILLS ====================

async function renderInvoices(root, invType, statusFilter = 'ALL') {
  const isSale = invType === 'ACCREC';
  const list = await api(`/api/invoices?type=${invType}&status=${statusFilter}`);
  const today = todayISO(0);

  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">${isSale ? 'Invoices' : 'Bills to pay'}</h1>
      <div class="xui-actions">
        <button class="xui-btn xui-btn-primary" onclick="openInvoiceModal('${invType}')">+ New ${isSale ? 'Invoice' : 'Bill'}</button>
        <button class="xui-btn" onclick="openBatchPayModal('${invType}')">Batch Payment</button>
      </div>
    </div>

    <div class="xui-tabs">
      ${['ALL', 'DRAFT', 'AUTHORISED', 'OVERDUE', 'PAID', 'VOIDED'].map(st => `
        <button class="xui-tab ${statusFilter === st ? 'active' : ''}" onclick="renderInvoices(document.getElementById('app-root'),'${invType}','${st}')">${st === 'AUTHORISED' ? 'Awaiting Payment' : st}</button>
      `).join('')}
    </div>

    <div class="xui-card">
      <div class="xui-table-wrap">
        <table class="xui-table">
          <thead>
            <tr>
              <th>Number</th><th>Ref</th><th>${isSale ? 'To' : 'From'}</th><th>Date</th><th>Due Date</th>
              <th class="num">Paid</th><th class="num">Due</th><th class="num">Total</th><th>Status</th><th>Actions</th>
            </tr>
          </thead>
          <tbody>
            ${list.length === 0 ? `<tr><td colspan="10" class="muted" style="text-align:center;padding:28px;">No ${isSale ? 'invoices' : 'bills'} in this view.</td></tr>` : list.map(i => {
              const overdue = i.status === 'AUTHORISED' && i.due_date < today && i.amount_due > 0.005;
              return `
                <tr>
                  <td><a href="#" onclick="event.preventDefault();openInvoiceDetail('${i.id}')" style="color:var(--xero-blue);font-weight:700;text-decoration:none;">${esc(i.invoice_number)}</a></td>
                  <td class="muted">${esc(i.reference)}</td>
                  <td><strong>${esc(i.contact_name)}</strong></td>
                  <td>${esc(i.date)}</td>
                  <td class="${overdue ? 'text-red' : ''}">${esc(i.due_date)}</td>
                  <td class="num">${money(i.amount_paid)}</td>
                  <td class="num"><strong>${money(i.amount_due)}</strong></td>
                  <td class="num">${money(i.total)}</td>
                  <td>${badge(i.status, overdue)}</td>
                  <td>
                    <div style="display:flex;gap:4px;">
                      ${i.status === 'DRAFT' ? `<button class="xui-btn xui-btn-sm xui-btn-green" onclick="authoriseInv('${i.id}','${invType}')">Approve</button>` : ''}
                      ${i.status === 'AUTHORISED' ? `<button class="xui-btn xui-btn-sm xui-btn-primary" onclick="openPayModal('${i.id}','${esc(i.invoice_number)}',${i.amount_due},'${invType}')">Pay</button>` : ''}
                      ${(i.status === 'DRAFT' || (i.status === 'AUTHORISED' && i.amount_paid === 0)) ? `<button class="xui-btn xui-btn-sm xui-btn-danger" onclick="voidInv('${i.id}','${invType}')">Void</button>` : ''}
                    </div>
                  </td>
                </tr>`;
            }).join('')}
          </tbody>
        </table>
      </div>
    </div>
  `;
}

async function authoriseInv(id, invType) {
  await api(`/api/invoices/${id}/authorise`, { method: 'POST' });
  toast('Approved & posted double-entry journal to GL');
  navigate(invType === 'ACCREC' ? 'invoices' : 'bills');
}

async function voidInv(id, invType) {
  if (!confirm('Void this document and post a GL reversal?')) return;
  await api(`/api/invoices/${id}/void`, { method: 'POST' });
  toast('Voided with GL reversal');
  navigate(invType === 'ACCREC' ? 'invoices' : 'bills');
}

function openPayModal(invoiceId, invNum, amountDue, invType) {
  openModal(`Record Payment — ${invNum}`, `
    <div class="form-grid">
      <div class="field"><label>Amount Paid</label><input id="pay-amt" type="number" step="0.01" value="${amountDue}" /></div>
      <div class="field"><label>Date Paid</label><input id="pay-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Paid To / From Bank</label><select id="pay-bank">${accountOptionsHtml('090', true)}</select></div>
      <div class="field"><label>Reference</label><input id="pay-ref" value="${esc(invNum)}" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-green" onclick="submitPayment('${invoiceId}','${invType}')">Add Payment</button>
  `);
}

async function submitPayment(invoiceId, invType) {
  await api('/api/payments', {
    method: 'POST',
    body: {
      invoice_id: invoiceId,
      bank_account_code: document.getElementById('pay-bank').value,
      date: document.getElementById('pay-date').value,
      amount: parseFloat(document.getElementById('pay-amt').value) || 0,
      reference: document.getElementById('pay-ref').value,
    },
  });
  closeModal();
  toast('Payment recorded & posted to General Ledger');
  navigate(invType === 'ACCREC' ? 'invoices' : 'bills');
}

async function openBatchPayModal(invType) {
  const openList = await api(`/api/invoices?type=${invType}&status=AUTHORISED`);
  if (!openList.length) return toast('No open authorised documents for batch payment', 'err');
  openModal('Batch Payment', `
    <div class="form-grid-3">
      <div class="field"><label>Bank Account</label><select id="bp-bank">${accountOptionsHtml('090', true)}</select></div>
      <div class="field"><label>Payment Date</label><input id="bp-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Reference</label><input id="bp-ref" value="BATCH-${todayISO(0)}" /></div>
    </div>
    <table class="xui-table">
      <thead><tr><th>Select</th><th>Number</th><th>Contact</th><th class="num">Amount Due</th></tr></thead>
      <tbody>
        ${openList.map(i => `
          <tr>
            <td><input type="checkbox" class="bp-chk" data-id="${i.id}" data-amt="${i.amount_due}" checked /></td>
            <td>${esc(i.invoice_number)}</td>
            <td>${esc(i.contact_name)}</td>
            <td class="num">${money(i.amount_due)}</td>
          </tr>
        `).join('')}
      </tbody>
    </table>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-green" onclick="submitBatchPay('${invType}')">Process Batch Payment</button>
  `);
}

async function submitBatchPay(invType) {
  const items = [...document.querySelectorAll('.bp-chk:checked')].map(el => ({
    invoice_id: el.dataset.id,
    amount: parseFloat(el.dataset.amt),
  }));
  await api('/api/batch-payments', {
    method: 'POST',
    body: {
      bank_account_code: document.getElementById('bp-bank').value,
      date: document.getElementById('bp-date').value,
      reference: document.getElementById('bp-ref').value,
      batch_type: invType === 'ACCREC' ? 'RECBATCH' : 'PAYBATCH',
      items,
    },
  });
  closeModal();
  toast(`Batch payment processed for ${items.length} documents`);
  navigate(invType === 'ACCREC' ? 'invoices' : 'bills');
}

async function openInvoiceDetail(id) {
  const inv = await api(`/api/invoices/${id}`);
  openModal(`${inv.invoice_type === 'ACCREC' ? 'Tax Invoice' : 'Bill'} ${inv.invoice_number}`, `
    <div style="display:flex;justify-content:space-between;margin-bottom:14px;">
      <div>
        <div style="font-size:18px;font-weight:700;">${esc(inv.contact_name)}</div>
        <div class="muted small">Reference: ${esc(inv.reference || '—')} | Currency: ${esc(inv.currency_code)}</div>
      </div>
      <div style="text-align:right;">
        ${badge(inv.status)}
        <div class="small muted" style="margin-top:4px;">Date: ${esc(inv.date)} • Due: ${esc(inv.due_date)}</div>
      </div>
    </div>
    <table class="xui-table">
      <thead><tr><th>Item</th><th>Description</th><th class="num">Qty</th><th class="num">Unit Price</th><th>Account</th><th class="num">Tax</th><th class="num">Amount</th></tr></thead>
      <tbody>
        ${inv.lines.map(l => `
          <tr>
            <td>${esc(l.item_code)}</td>
            <td>${esc(l.description)}</td>
            <td class="num">${l.quantity}</td>
            <td class="num">${money(l.unit_amount)}</td>
            <td>${esc(l.account_code)}</td>
            <td class="num">${money(l.tax_amount)}</td>
            <td class="num">${money(l.line_amount)}</td>
          </tr>
        `).join('')}
      </tbody>
    </table>
    <div style="margin-top:14px;text-align:right;">
      <div>Subtotal: <strong>${money(inv.sub_total)}</strong></div>
      <div>Total GST: <strong>${money(inv.total_tax)}</strong></div>
      <div style="font-size:17px;margin-top:4px;">TOTAL: <strong>${money(inv.total, inv.currency_code)}</strong></div>
      <div class="muted small">Paid: ${money(inv.amount_paid)} • Credited: ${money(inv.amount_credited)} • Amount Due: ${money(inv.amount_due)}</div>
    </div>
  `, `
    <button class="xui-btn" onclick="window.print()">🖨 Print / PDF</button>
    <button class="xui-btn xui-btn-primary" onclick="closeModal()">Close</button>
  `);
}

// ==================== QUOTES, PURCHASE ORDERS, REPEATING, CREDIT NOTES, EXPENSES ====================

async function renderQuotes(root) {
  const list = await api('/api/quotes');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Quotes</h1>
      <button class="xui-btn xui-btn-primary" onclick="openQuoteModal()">+ New Quote</button>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Number</th><th>Customer</th><th>Title</th><th>Date</th><th>Expiry</th><th class="num">Total</th><th>Status</th><th>Actions</th></tr></thead>
      <tbody>
        ${list.map(q => `
          <tr>
            <td><strong>${esc(q.quote_number)}</strong></td>
            <td>${esc(q.contact_name)}</td>
            <td>${esc(q.title)}</td>
            <td>${esc(q.date)}</td>
            <td>${esc(q.expiry_date)}</td>
            <td class="num">${money(q.total)}</td>
            <td>${badge(q.status)}</td>
            <td>
              ${q.status !== 'INVOICED' ? `<button class="xui-btn xui-btn-sm xui-btn-green" onclick="convertQuote('${q.id}')">Convert to Invoice</button>` : '<span class="muted small">Invoiced</span>'}
            </td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

async function convertQuote(id) {
  const inv = await api(`/api/quotes/${id}/convert`, { method: 'POST' });
  toast(`Converted quote to Draft Invoice ${inv.invoice_number}`);
  navigate('invoices');
}

async function renderPurchaseOrders(root) {
  const list = await api('/api/purchase-orders');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Purchase Orders</h1>
      <button class="xui-btn xui-btn-primary" onclick="openPOModal()">+ New Purchase Order</button>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>PO Number</th><th>Supplier</th><th>Reference</th><th>Date</th><th>Delivery</th><th class="num">Total</th><th>Status</th><th>Actions</th></tr></thead>
      <tbody>
        ${list.map(p => `
          <tr>
            <td><strong>${esc(p.po_number)}</strong></td>
            <td>${esc(p.contact_name)}</td>
            <td>${esc(p.reference)}</td>
            <td>${esc(p.date)}</td>
            <td>${esc(p.delivery_date)}</td>
            <td class="num">${money(p.total)}</td>
            <td>${badge(p.status)}</td>
            <td>
              ${p.status !== 'BILLED' ? `<button class="xui-btn xui-btn-sm xui-btn-green" onclick="convertPO('${p.id}')">Copy to Bill</button>` : '<span class="muted small">Billed</span>'}
            </td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

async function convertPO(id) {
  const b = await api(`/api/purchase-orders/${id}/convert`, { method: 'POST' });
  toast(`Copied Purchase Order to Draft Bill ${b.invoice_number}`);
  navigate('bills');
}

async function renderRepeatingInvoices(root) {
  const list = await api('/api/repeating-invoices');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Repeating Invoices</h1>
      <button class="xui-btn xui-btn-primary" onclick="openRepeatingModal()">+ New Repeating Invoice</button>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Contact</th><th>Reference</th><th>Schedule</th><th>Next Date</th><th class="num">Total</th><th>Status</th><th>Action</th></tr></thead>
      <tbody>
        ${list.map(r => `
          <tr>
            <td><strong>${esc(r.contact_name)}</strong></td>
            <td>${esc(r.reference)}</td>
            <td>Every ${r.period_interval} ${esc(r.period_unit)}</td>
            <td>${esc(r.next_scheduled_date)}</td>
            <td class="num">${money(r.total)}</td>
            <td>${badge(r.status)}</td>
            <td><button class="xui-btn xui-btn-sm xui-btn-primary" onclick="genRepeating('${r.id}')">Generate Invoice Now</button></td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

function openRepeatingModal() {
  openModal('New Repeating Invoice', `
    <div class="form-grid">
      <div class="field"><label>Customer</label><select id="rp-contact">${contactOptionsHtml()}</select></div>
      <div class="field"><label>Reference</label><input id="rp-ref" value="Monthly Subscription" /></div>
      <div class="field"><label>Period</label><select id="rp-unit"><option value="MONTHLY">Monthly</option><option value="WEEKLY">Weekly</option></select></div>
      <div class="field"><label>Next Invoice Date</label><input id="rp-date" type="date" value="${todayISO(7)}" /></div>
      <div class="field"><label>Description</label><input id="rp-desc" value="Recurring Retainer" /></div>
      <div class="field"><label>Amount (Excl. GST)</label><input id="rp-amt" type="number" value="500" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitRepeating()">Save Template</button>
  `);
}

async function submitRepeating() {
  await api('/api/repeating-invoices', {
    method: 'POST',
    body: {
      contact_id: document.getElementById('rp-contact').value,
      reference: document.getElementById('rp-ref').value,
      period_unit: document.getElementById('rp-unit').value,
      next_scheduled_date: document.getElementById('rp-date').value,
      lines: [{ description: document.getElementById('rp-desc').value, quantity: 1, unit_amount: parseFloat(document.getElementById('rp-amt').value) || 0, account_code: '200', tax_type: 'OUTPUT2' }],
    },
  });
  closeModal();
  toast('Repeating invoice saved');
  navigate('repeating');
}

async function genRepeating(id) {
  const inv = await api(`/api/repeating-invoices/${id}/generate`, { method: 'POST' });
  toast(`Generated Authorised Invoice ${inv.invoice_number}`);
  navigate('invoices');
}

async function renderCreditNotes(root) {
  const list = await api('/api/credit-notes');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Credit Notes</h1>
      <button class="xui-btn xui-btn-primary" onclick="openCreditNoteModal()">+ New Credit Note</button>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Number</th><th>Type</th><th>Contact</th><th>Date</th><th class="num">Total</th><th class="num">Remaining</th><th>Status</th><th>Action</th></tr></thead>
      <tbody>
        ${list.map(c => `
          <tr>
            <td><strong>${esc(c.credit_note_number)}</strong></td>
            <td>${c.credit_note_type === 'ACCRECCREDIT' ? 'Customer Credit' : 'Supplier Credit'}</td>
            <td>${esc(c.contact_name)}</td>
            <td>${esc(c.date)}</td>
            <td class="num">${money(c.total)}</td>
            <td class="num"><strong>${money(c.remaining_credit)}</strong></td>
            <td>${badge(c.status)}</td>
            <td>${c.remaining_credit > 0 ? `<button class="xui-btn xui-btn-sm" onclick="openAllocateCreditModal('${c.id}',${c.remaining_credit})">Allocate</button>` : '—'}</td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

function openCreditNoteModal() {
  openModal('New Credit Note', `
    <div class="form-grid">
      <div class="field"><label>Type</label><select id="cn-type"><option value="ACCRECCREDIT">Sales Credit Note</option><option value="ACCPAYCREDIT">Supplier Credit Note</option></select></div>
      <div class="field"><label>Contact</label><select id="cn-contact">${contactOptionsHtml()}</select></div>
      <div class="field"><label>Date</label><input id="cn-date" type="date" value="${todayISO(0)}" /></div>
      <div class="field"><label>Reference</label><input id="cn-ref" value="Credit adjustment" /></div>
      <div class="field"><label>Description</label><input id="cn-desc" value="Credit note line" /></div>
      <div class="field"><label>Amount (Excl. GST)</label><input id="cn-amt" type="number" step="0.01" value="100" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-green" onclick="submitCreditNote()">Authorise Credit Note</button>
  `);
}

async function submitCreditNote() {
  const t = document.getElementById('cn-type').value;
  await api('/api/credit-notes', {
    method: 'POST',
    body: {
      credit_note_type: t,
      contact_id: document.getElementById('cn-contact').value,
      date: document.getElementById('cn-date').value,
      reference: document.getElementById('cn-ref').value,
      lines: [{
        description: document.getElementById('cn-desc').value,
        quantity: 1,
        unit_amount: parseFloat(document.getElementById('cn-amt').value) || 0,
        account_code: t === 'ACCRECCREDIT' ? '200' : '429',
        tax_type: t === 'ACCRECCREDIT' ? 'OUTPUT2' : 'INPUT2',
      }],
    },
  });
  closeModal();
  toast('Credit note posted to GL');
  navigate('credit-notes');
}

async function openAllocateCreditModal(cnId, rem) {
  const openInvs = await api('/api/invoices?status=AUTHORISED');
  openModal('Allocate Credit Note', `
    <div class="form-grid">
      <div class="field"><label>Select Open Invoice/Bill</label>
        <select id="al-inv">${openInvs.map(i => `<option value="${i.id}">${esc(i.invoice_number)} — ${esc(i.contact_name)} (Due ${money(i.amount_due)})</option>`).join('')}</select>
      </div>
      <div class="field"><label>Amount to Apply (Max ${money(rem)})</label><input id="al-amt" type="number" step="0.01" value="${rem}" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitAllocateCredit('${cnId}')">Allocate Credit</button>
  `);
}

async function submitAllocateCredit(cnId) {
  await api(`/api/credit-notes/${cnId}/allocate`, {
    method: 'POST',
    body: {
      invoice_id: document.getElementById('al-inv').value,
      amount: parseFloat(document.getElementById('al-amt').value) || 0,
      date: todayISO(0),
    },
  });
  closeModal();
  toast('Credit note allocated');
  navigate('credit-notes');
}

async function renderExpenses(root) {
  const list = await api('/api/expense-claims');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Expense Claims</h1>
      <button class="xui-btn xui-btn-primary" onclick="openExpenseModal()">+ New Expense Claim</button>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Claimant</th><th>Date</th><th>Description</th><th>Account</th><th class="num">GST</th><th class="num">Total</th><th>Status</th><th>Actions</th></tr></thead>
      <tbody>
        ${list.map(e => `
          <tr>
            <td><strong>${esc(e.claimant_name)}</strong></td>
            <td>${esc(e.date)}</td>
            <td>${esc(e.description)}</td>
            <td>${esc(e.account_code)}</td>
            <td class="num">${money(e.total_tax)}</td>
            <td class="num"><strong>${money(e.total)}</strong></td>
            <td>${badge(e.status)}</td>
            <td>
              ${e.status === 'SUBMITTED' ? `<button class="xui-btn xui-btn-sm xui-btn-green" onclick="approveExp('${e.id}')">Approve</button>` : ''}
              ${e.status === 'AUTHORISED' ? `<button class="xui-btn xui-btn-sm xui-btn-primary" onclick="payExp('${e.id}')">Reimburse</button>` : ''}
            </td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

async function approveExp(id) { await api(`/api/expense-claims/${id}/approve`, { method: 'POST' }); toast('Expense claim approved & posted'); navigate('expenses'); }
async function payExp(id) { await api(`/api/expense-claims/${id}/pay`, { method: 'POST' }); toast('Expense claim reimbursed via bank'); navigate('expenses'); }

// ==================== PRODUCTS & SERVICES (INVENTORY) ====================

async function renderItems(root) {
  const list = await api('/api/items');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Products and services (Inventory)</h1>
      <button class="xui-btn xui-btn-primary" onclick="openItemModal()">+ New Item</button>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Code</th><th>Name</th><th>Tracked</th><th class="num">Cost Price</th><th class="num">Sale Price</th><th class="num">Qty on Hand</th><th class="num">Stock Value</th><th>Action</th></tr></thead>
      <tbody>
        ${list.map(i => `
          <tr>
            <td><strong>${esc(i.code)}</strong></td>
            <td>${esc(i.name)}<div class="muted small">${esc(i.description)}</div></td>
            <td>${i.is_tracked ? badge('TRACKED') : '<span class="muted small">Untracked</span>'}</td>
            <td class="num">${money(i.purchase_price)}</td>
            <td class="num">${money(i.sale_price)}</td>
            <td class="num"><strong>${i.is_tracked ? i.qty_on_hand : '—'}</strong></td>
            <td class="num">${i.is_tracked ? money(i.total_cost_pool) : '—'}</td>
            <td>${i.is_tracked ? `<button class="xui-btn xui-btn-sm" onclick="openAdjustStockModal('${i.id}','${esc(i.code)}',${i.purchase_price})">Adjust Qty</button>` : ''}</td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

function openItemModal() {
  openModal('New Product / Service', `
    <div class="form-grid">
      <div class="field"><label>Item Code *</label><input id="it-code" placeholder="SKU-001" /></div>
      <div class="field"><label>Name *</label><input id="it-name" /></div>
      <div class="field"><label>Sale Price</label><input id="it-sprice" type="number" step="0.01" value="100" /></div>
      <div class="field"><label>Purchase / Cost Price</label><input id="it-pprice" type="number" step="0.01" value="50" /></div>
      <div class="field"><label>Initial Qty on Hand</label><input id="it-qty" type="number" value="0" /></div>
      <div class="field"><label><input id="it-track" type="checkbox" style="width:auto" /> Track inventory item (auto COGS)</label></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitItem()">Save Item</button>
  `);
}

async function submitItem() {
  await api('/api/items', {
    method: 'POST',
    body: {
      code: document.getElementById('it-code').value,
      name: document.getElementById('it-name').value,
      sale_price: parseFloat(document.getElementById('it-sprice').value) || 0,
      purchase_price: parseFloat(document.getElementById('it-pprice').value) || 0,
      qty_on_hand: parseFloat(document.getElementById('it-qty').value) || 0,
      is_tracked: document.getElementById('it-track').checked,
    },
  });
  await refreshCache();
  closeModal();
  toast('Item created');
  navigate('items');
}

function openAdjustStockModal(id, code, unitCost) {
  openModal(`Adjust Stock — ${code}`, `
    <div class="form-grid">
      <div class="field"><label>Quantity Change (+ or -)</label><input id="adj-qty" type="number" step="1" value="5" /></div>
      <div class="field"><label>Unit Cost</label><input id="adj-cost" type="number" step="0.01" value="${unitCost}" /></div>
      <div class="field"><label>Reason</label><input id="adj-reason" value="Stocktake adjustment" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitAdjustStock('${id}')">Post Adjustment</button>
  `);
}

async function submitAdjustStock(id) {
  await api(`/api/items/${id}/adjust`, {
    method: 'POST',
    body: {
      delta_qty: parseFloat(document.getElementById('adj-qty').value) || 0,
      unit_cost: parseFloat(document.getElementById('adj-cost').value) || 0,
      reason: document.getElementById('adj-reason').value,
    },
  });
  closeModal();
  toast('Inventory adjusted & GL updated');
  navigate('items');
}

// ==================== CONTACTS ====================

async function renderContacts(root, filter = '') {
  const [list, groups] = await Promise.all([
    api(`/api/contacts${filter ? '?filter=' + filter : ''}`),
    api('/api/contact-groups'),
  ]);
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Contacts</h1>
      <button class="xui-btn xui-btn-primary" onclick="openContactModal()">+ New Contact</button>
    </div>
    <div class="xui-tabs">
      <button class="xui-tab ${!filter ? 'active' : ''}" onclick="renderContacts(document.getElementById('app-root'),'')">All Contacts</button>
      <button class="xui-tab ${filter === 'customers' ? 'active' : ''}" onclick="renderContacts(document.getElementById('app-root'),'customers')">Customers</button>
      <button class="xui-tab ${filter === 'suppliers' ? 'active' : ''}" onclick="renderContacts(document.getElementById('app-root'),'suppliers')">Suppliers</button>
    </div>
    <div style="margin-bottom:12px;display:flex;gap:8px;align-items:center;">
      <span class="muted small">Groups:</span>
      ${groups.map(g => `<span class="badge badge-authorised">${esc(g.name)} (${g.member_count})</span>`).join('')}
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Contact</th><th>Email / Phone</th><th>City</th><th>Type</th><th class="num">They Owe You</th><th class="num">You Owe Them</th></tr></thead>
      <tbody>
        ${list.map(c => `
          <tr>
            <td><strong><a href="#" onclick="event.preventDefault();openContactDetail('${c.id}')" style="color:var(--xero-blue);text-decoration:none;">${esc(c.name)}</a></strong><div class="muted small">${esc(c.first_name)} ${esc(c.last_name)}</div></td>
            <td>${esc(c.email)}<div class="muted small">${esc(c.phone)}</div></td>
            <td>${esc(c.city)}</td>
            <td>${c.is_customer ? '<span class="badge badge-authorised">Customer</span> ' : ''}${c.is_supplier ? '<span class="badge badge-submitted">Supplier</span>' : ''}</td>
            <td class="num ${c.ar_overdue > 0 ? 'text-red' : ''}">${money(c.ar_outstanding)}</td>
            <td class="num">${money(c.ap_outstanding)}</td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

async function openContactDetail(id) {
  const d = await api(`/api/contacts/${id}`);
  openModal(d.contact.name, `
    <div class="xui-grid-2" style="margin-bottom:14px;">
      <div><strong>Email:</strong> ${esc(d.contact.email)}<br/><strong>Phone:</strong> ${esc(d.contact.phone)}<br/><strong>City:</strong> ${esc(d.contact.city)}, ${esc(d.contact.country)}</div>
      <div style="text-align:right;">
        <div>AR Outstanding: <strong>${money(d.contact.ar_outstanding)}</strong></div>
        <div>AP Outstanding: <strong>${money(d.contact.ap_outstanding)}</strong></div>
      </div>
    </div>
    <h4>Invoices &amp; Bills (${d.invoices.length})</h4>
    <table class="xui-table">
      <thead><tr><th>Number</th><th>Date</th><th>Due</th><th class="num">Total</th><th>Status</th></tr></thead>
      <tbody>
        ${d.invoices.map(i => `<tr><td>${esc(i.invoice_number)}</td><td>${esc(i.date)}</td><td>${esc(i.due_date)}</td><td class="num">${money(i.total)}</td><td>${badge(i.status)}</td></tr>`).join('')}
      </tbody>
    </table>
  `, `<button class="xui-btn xui-btn-primary" onclick="closeModal()">Close</button>`);
}
