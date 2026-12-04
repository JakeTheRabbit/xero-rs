// Banking, Bank Reconciliation Workbench, Bank Rules, Chart of Accounts, Manual Journals, All 11+ Reports, GST Return, Analytics, Budgets

async function renderBanking(root) {
  const [accounts, txns, transfers] = await Promise.all([
    api('/api/banking/accounts'),
    api('/api/bank-transactions'),
    api('/api/bank-transfers'),
  ]);

  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Bank Accounts</h1>
      <div class="xui-actions">
        <button class="xui-btn xui-btn-primary" onclick="openBankTxnModal('SPEND')">Spend Money</button>
        <button class="xui-btn xui-btn-green" onclick="openBankTxnModal('RECEIVE')">Receive Money</button>
        <button class="xui-btn" onclick="openTransferModal()">Transfer Money</button>
        <button class="xui-btn" onclick="navigate('bank-rules')">Bank Rules</button>
      </div>
    </div>

    <div class="xui-grid-2">
      ${accounts.map(b => `
        <div class="xui-card">
          <div class="xui-card-header">
            <div>
              <div class="xui-card-title">${esc(b.name)}</div>
              <div class="muted small">${esc(b.bank_account_number)} • Account ${esc(b.code)} (${esc(b.currency_code)})</div>
            </div>
            <button class="xui-btn xui-btn-primary" onclick="navigate('reconcile','${esc(b.code)}')">
              ${b.unreconciled_count > 0 ? `Reconcile ${b.unreconciled_count} items` : 'All Reconciled ✓'}
            </button>
          </div>
          <div class="xui-card-body">
            <div style="display:flex;justify-content:space-between;margin-bottom:14px;">
              <div><div class="muted small">Statement Balance</div><div style="font-size:22px;font-weight:700;" class="num">${money(b.statement_balance)}</div></div>
              <div style="text-align:right;"><div class="muted small">Balance in Xero</div><div style="font-size:22px;font-weight:700;" class="num">${money(b.balance_in_xero)}</div></div>
            </div>
            <div style="display:flex;gap:8px;flex-wrap:wrap;">
              <button class="xui-btn xui-btn-sm" onclick="openCsvImportModal('${esc(b.code)}')">Import CSV Statement</button>
              <button class="xui-btn xui-btn-sm" onclick="simulateFeed('${esc(b.code)}')">↻ Pull Live Bank Feed</button>
            </div>
          </div>
        </div>
      `).join('')}
    </div>

    <div class="xui-card">
      <div class="xui-card-header"><h3 class="xui-card-title">Recent Bank Transactions &amp; Transfers</h3></div>
      <div class="xui-table-wrap"><table class="xui-table">
        <thead><tr><th>Date</th><th>Type</th><th>Bank</th><th>Contact / Ref</th><th class="num">Total</th><th>Status</th></tr></thead>
        <tbody>
          ${txns.map(t => `
            <tr>
              <td>${esc(t.date)}</td>
              <td>${badge(t.transaction_type)}</td>
              <td>${esc(t.bank_account_code)}</td>
              <td><strong>${esc(t.contact_name)}</strong> <span class="muted small">${esc(t.reference)}</span></td>
              <td class="num ${t.transaction_type.startsWith('RECEIVE') ? 'text-green' : ''}">${money(t.total)}</td>
              <td>${t.is_reconciled ? badge('RECONCILED') : badge('UNRECONCILED')}</td>
            </tr>
          `).join('')}
          ${transfers.map(tr => `
            <tr>
              <td>${esc(tr.date)}</td>
              <td>${badge('TRANSFER')}</td>
              <td>${esc(tr.from_bank_account_code)} → ${esc(tr.to_bank_account_code)}</td>
              <td>${esc(tr.reference)}</td>
              <td class="num">${money(tr.amount)}</td>
              <td>${badge(tr.is_reconciled ? 'RECONCILED' : 'AUTHORISED')}</td>
            </tr>
          `).join('')}
        </tbody>
      </table></div>
    </div>
  `;
}

async function simulateFeed(bankCode) {
  const res = await api(`/api/banking/${bankCode}/simulate-feed`, { method: 'POST' });
  toast(res.message);
  navigate('reconcile', bankCode);
}

function openCsvImportModal(bankCode) {
  const sample = `Date,Amount,Payee,Description,Reference\n${todayISO(0)},-64.50,OfficeMax NZ,Printer paper & pens,OM-112\n${todayISO(0)},1250.00,Ridgeway University,Consulting retainer,INV-MISC`;
  openModal(`Import Bank Statement CSV (Account ${bankCode})`, `
    <div class="field">
      <label>Paste CSV (Date, Amount, Payee, Description, Reference)</label>
      <textarea id="csv-text" rows="7" style="font-family:monospace;font-size:12px;">${sample}</textarea>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitCsvImport('${bankCode}')">Import Lines</button>
  `);
}

async function submitCsvImport(bankCode) {
  const res = await api(`/api/banking/${bankCode}/import-csv`, {
    method: 'POST',
    body: { csv_text: document.getElementById('csv-text').value },
  });
  closeModal();
  toast(`Imported ${res.imported} bank statement lines`);
  navigate('reconcile', bankCode);
}

// ==================== XERO 2-COLUMN RECONCILIATION WORKBENCH ====================

async function renderReconcile(root, bankCode) {
  const data = await api(`/api/banking/${bankCode}/reconcile-items`);
  const diff = Number((data.statement_balance - data.balance_in_xero).toFixed(2));

  root.innerHTML = `
    <div class="xui-page-header">
      <div>
        <h1 class="xui-page-title">Bank Reconciliation — Account ${esc(bankCode)}</h1>
        <div class="muted small">
          Statement Balance: <strong>${money(data.statement_balance)}</strong> &nbsp;|&nbsp;
          Balance in Xero: <strong>${money(data.balance_in_xero)}</strong> &nbsp;|&nbsp;
          Difference: <strong class="${Math.abs(diff) < 0.02 ? 'text-green' : 'text-red'}">${money(diff)}</strong>
        </div>
      </div>
      <div class="xui-actions">
        <button class="xui-btn" onclick="navigate('banking')">← All Bank Accounts</button>
        <button class="xui-btn" onclick="openCsvImportModal('${esc(bankCode)}')">Import CSV</button>
        <button class="xui-btn" onclick="simulateFeed('${esc(bankCode)}')">↻ Pull Feed</button>
      </div>
    </div>

    ${data.unreconciled.length === 0 ? `
      <div class="xui-card"><div class="xui-card-body" style="text-align:center;padding:40px;">
        <div style="font-size:32px;color:var(--xero-green);">✓</div>
        <h3>Great job! All statement lines are reconciled.</h3>
        <button class="xui-btn xui-btn-primary" onclick="simulateFeed('${esc(bankCode)}')">Pull New Bank Feed Lines</button>
      </div></div>
    ` : data.unreconciled.map(item => {
      const l = item.statement_line;
      const isRec = l.amount > 0;
      const sm = item.suggested_match;
      const sr = item.suggested_rule;
      const rowCls = sm ? 'has-match' : sr ? 'has-rule' : '';

      return `
        <div class="recon-row ${rowCls}" id="recon-${l.id}">
          <div class="recon-left">
            <div style="display:flex;justify-content:space-between;align-items:baseline;">
              <span class="muted small">${esc(l.date)}</span>
              <strong style="font-size:16px;" class="num ${isRec ? 'text-green' : 'text-red'}">
                ${isRec ? 'Received ' + money(l.amount) : 'Spent ' + money(Math.abs(l.amount))}
              </strong>
            </div>
            <div style="font-weight:700;font-size:15px;margin-top:4px;">${esc(l.payee)}</div>
            <div class="muted small">${esc(l.description)} ${l.reference ? '• Ref: ' + esc(l.reference) : ''}</div>
            ${l.discussion_note ? `<div class="small" style="margin-top:6px;background:#fef3c7;padding:4px 8px;border-radius:4px;">💬 ${esc(l.discussion_note)}</div>` : ''}
          </div>

          <div>
            ${sm ? `
              <div class="recon-match-banner">
                <div>
                  <strong class="text-green">✓ Match Found: ${esc(sm.invoice_number)} — ${esc(sm.contact_name)}</strong>
                  <div class="small muted">Due ${esc(sm.due_date)} • Amount ${money(sm.amount_due)}</div>
                </div>
                <button class="xui-btn xui-btn-green" onclick="doReconMatch('${l.id}','${sm.invoice_id}','${esc(bankCode)}')">OK (Match)</button>
              </div>
            ` : ''}

            ${sr ? `
              <div class="recon-rule-banner">
                <div>
                  <strong class="text-blue">⚡ Bank Rule: ${esc(sr.name)}</strong>
                  <div class="small muted">Account ${esc(sr.account_code)} • Tax ${esc(sr.tax_type)} • ${esc(sr.description_template)}</div>
                </div>
                <button class="xui-btn xui-btn-primary" onclick="doReconRule('${l.id}','${sr.contact_id || ''}','${esc(sr.contact_name || l.payee)}','${esc(sr.account_code)}','${esc(sr.tax_type)}','${esc(sr.description_template || l.description)}','${esc(bankCode)}')">OK (Apply Rule)</button>
              </div>
            ` : ''}

            <div class="form-grid-3" style="margin-bottom:8px;">
              <div class="field"><label>Who</label><input id="rc-who-${l.id}" value="${esc(sr ? (sr.contact_name || l.payee) : l.payee)}" /></div>
              <div class="field"><label>What (Account)</label><select id="rc-acc-${l.id}">${accountOptionsHtml(sr ? sr.account_code : (isRec ? '200' : '429'))}</select></div>
              <div class="field"><label>Tax Rate</label><select id="rc-tax-${l.id}">${taxOptionsHtml(sr ? sr.tax_type : (isRec ? 'OUTPUT2' : 'INPUT2'))}</select></div>
            </div>
            <div style="display:flex;gap:8px;align-items:center;">
              <input id="rc-why-${l.id}" style="flex:1;padding:6px 8px;border:1px solid #cbd5e1;border-radius:4px;" value="${esc(sr ? (sr.description_template || l.description) : (l.description || l.payee))}" placeholder="Why / Description" />
              <button class="xui-btn xui-btn-green xui-btn-sm" onclick="doReconCreate('${l.id}','${esc(bankCode)}')">OK (Create)</button>
              <button class="xui-btn xui-btn-sm" onclick="openReconTransfer('${l.id}','${esc(bankCode)}')">Transfer</button>
              <button class="xui-btn xui-btn-sm" onclick="promptDiscuss('${l.id}','${esc(bankCode)}')">Discuss</button>
            </div>
          </div>
        </div>
      `;
    }).join('')}

    <div class="xui-card" style="margin-top:20px;">
      <div class="xui-card-header"><h3 class="xui-card-title">Reconciled Statement Lines (${data.reconciled.length})</h3></div>
      <div class="xui-table-wrap"><table class="xui-table">
        <thead><tr><th>Date</th><th>Payee</th><th>Description</th><th>Ref</th><th class="num">Amount</th><th>Matched To</th></tr></thead>
        <tbody>
          ${data.reconciled.map(r => `
            <tr>
              <td>${esc(r.date)}</td><td><strong>${esc(r.payee)}</strong></td><td>${esc(r.description)}</td>
              <td class="muted">${esc(r.reference)}</td>
              <td class="num ${r.amount >= 0 ? 'text-green' : ''}">${money(r.amount)}</td>
              <td>${badge(r.matched_entity_type || 'RECONCILED')}</td>
            </tr>
          `).join('')}
        </tbody>
      </table></div>
    </div>
  `;
}

async function doReconMatch(stmtId, invId, bankCode) {
  await api('/api/banking/reconcile/match', { method: 'POST', body: { statement_line_id: stmtId, invoice_id: invId } });
  toast('Matched & reconciled against invoice/bill!');
  renderReconcile(document.getElementById('app-root'), bankCode);
}

async function doReconRule(stmtId, contactId, contactName, accCode, taxType, desc, bankCode) {
  await api('/api/banking/reconcile/create', {
    method: 'POST',
    body: { statement_line_id: stmtId, contact_id: contactId || null, contact_name: contactName, account_code: accCode, tax_type: taxType, description: desc },
  });
  toast('Bank rule applied & reconciled!');
  renderReconcile(document.getElementById('app-root'), bankCode);
}

async function doReconCreate(stmtId, bankCode) {
  await api('/api/banking/reconcile/create', {
    method: 'POST',
    body: {
      statement_line_id: stmtId,
      contact_id: null,
      contact_name: document.getElementById(`rc-who-${stmtId}`).value,
      account_code: document.getElementById(`rc-acc-${stmtId}`).value,
      tax_type: document.getElementById(`rc-tax-${stmtId}`).value,
      description: document.getElementById(`rc-why-${stmtId}`).value,
    },
  });
  toast('Created bank transaction & reconciled!');
  renderReconcile(document.getElementById('app-root'), bankCode);
}

function openReconTransfer(stmtId, bankCode) {
  const other = bankCode === '090' ? '091' : '090';
  openModal('Reconcile as Bank Transfer', `
    <div class="field"><label>Transfer To / From Bank Account</label><select id="rt-other">${accountOptionsHtml(other, true)}</select></div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-green" onclick="submitReconTransfer('${stmtId}','${bankCode}')">OK (Transfer)</button>
  `);
}

async function submitReconTransfer(stmtId, bankCode) {
  await api('/api/banking/reconcile/transfer', {
    method: 'POST',
    body: { statement_line_id: stmtId, other_bank_account_code: document.getElementById('rt-other').value },
  });
  closeModal();
  toast('Transfer created & reconciled');
  renderReconcile(document.getElementById('app-root'), bankCode);
}

async function promptDiscuss(stmtId, bankCode) {
  const note = prompt('Add discussion note for your accountant/bookkeeper:');
  if (note === null) return;
  await api(`/api/banking/statements/${stmtId}/discuss`, { method: 'POST', body: { note } });
  renderReconcile(document.getElementById('app-root'), bankCode);
}

// ==================== BANK RULES ====================

async function renderBankRules(root) {
  const rules = await api('/api/bank-rules');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Bank Rules</h1>
      <button class="xui-btn xui-btn-primary" onclick="openBankRuleModal()">+ Create Rule</button>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Rule Name</th><th>Type</th><th>Condition</th><th>Assign Account</th><th>Tax</th><th>Description</th><th></th></tr></thead>
      <tbody>
        ${rules.map(r => `
          <tr>
            <td><strong>${esc(r.name)}</strong></td>
            <td>${badge(r.rule_type)}</td>
            <td>${esc(r.match_field)} ${esc(r.match_operator)} "<strong>${esc(r.match_value)}</strong>"</td>
            <td>${esc(r.account_code)}</td>
            <td>${esc(r.tax_type)}</td>
            <td>${esc(r.description_template)}</td>
            <td><button class="xui-btn xui-btn-sm xui-btn-danger" onclick="delRule('${r.id}')">Delete</button></td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

function openBankRuleModal() {
  openModal('Create Bank Rule', `
    <div class="form-grid">
      <div class="field"><label>Rule Name</label><input id="br-name" placeholder="e.g. Coffee Meetings" /></div>
      <div class="field"><label>Money Direction</label><select id="br-type"><option value="SPEND">Spend Money</option><option value="RECEIVE">Receive Money</option></select></div>
      <div class="field"><label>Match Field</label><select id="br-field"><option value="PAYEE">Payee</option><option value="DESCRIPTION">Description</option><option value="ANY">Any Text</option></select></div>
      <div class="field"><label>Contains Text</label><input id="br-val" placeholder="Mojo" /></div>
      <div class="field"><label>Account</label><select id="br-acc">${accountOptionsHtml('420')}</select></div>
      <div class="field"><label>Tax Rate</label><select id="br-tax">${taxOptionsHtml('INPUT2')}</select></div>
      <div class="field"><label>Description</label><input id="br-desc" value="Client coffee & meals" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitBankRule()">Save Rule</button>
  `);
}

async function submitBankRule() {
  await api('/api/bank-rules', {
    method: 'POST',
    body: {
      name: document.getElementById('br-name').value,
      rule_type: document.getElementById('br-type').value,
      match_field: document.getElementById('br-field').value,
      match_operator: 'CONTAINS',
      match_value: document.getElementById('br-val').value,
      account_code: document.getElementById('br-acc').value,
      tax_type: document.getElementById('br-tax').value,
      description_template: document.getElementById('br-desc').value,
    },
  });
  closeModal();
  toast('Bank rule created');
  navigate('bank-rules');
}

async function delRule(id) { await api(`/api/bank-rules/${id}`, { method: 'DELETE' }); navigate('bank-rules'); }

// ==================== CHART OF ACCOUNTS & MANUAL JOURNALS ====================

async function renderChartOfAccounts(root, classFilter = 'ALL') {
  const list = await api('/api/accounts');
  const filtered = classFilter === 'ALL' ? list : list.filter(a => a.account_class === classFilter);
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Chart of Accounts</h1>
      <button class="xui-btn xui-btn-primary" onclick="openAccountModal()">+ Add Account</button>
    </div>
    <div class="xui-tabs">
      ${['ALL', 'ASSET', 'LIABILITY', 'EQUITY', 'REVENUE', 'EXPENSE'].map(c => `
        <button class="xui-tab ${classFilter === c ? 'active' : ''}" onclick="renderChartOfAccounts(document.getElementById('app-root'),'${c}')">${c}</button>
      `).join('')}
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Code</th><th>Name</th><th>Type</th><th>Class</th><th>Tax Rate</th><th class="num">YTD Balance</th><th>Watchlist</th></tr></thead>
      <tbody>
        ${filtered.map(a => `
          <tr>
            <td><strong>${esc(a.code)}</strong></td>
            <td>${esc(a.name)}</td>
            <td class="small muted">${esc(a.account_type)}</td>
            <td>${badge(a.account_class)}</td>
            <td class="small">${esc(a.tax_type)}</td>
            <td class="num"><strong>${money(a.ytd_balance)}</strong></td>
            <td><input type="checkbox" ${a.watchlist ? 'checked' : ''} onchange="toggleWatchlist('${a.id}',this.checked)" /></td>
          </tr>
        `).join('')}
      </tbody>
    </table></div></div>
  `;
}

function openAccountModal() {
  openModal('Add Account to Chart of Accounts', `
    <div class="form-grid">
      <div class="field"><label>Account Code *</label><input id="ac-code" placeholder="e.g. 495" /></div>
      <div class="field"><label>Account Name *</label><input id="ac-name" placeholder="Software Hosting" /></div>
      <div class="field"><label>Account Type</label>
        <select id="ac-type"><option value="EXPENSE">Expense</option><option value="DIRECTCOSTS">Direct Costs</option><option value="REVENUE">Revenue</option><option value="OTHERINCOME">Other Income</option><option value="BANK">Bank</option><option value="CURRENT">Current Asset</option><option value="FIXED">Fixed Asset</option><option value="CURRLIAB">Current Liability</option><option value="TERMLIAB">Non-current Liability</option><option value="EQUITY">Equity</option></select>
      </div>
      <div class="field"><label>Default Tax Rate</label><select id="ac-tax">${taxOptionsHtml('INPUT2')}</select></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitAccount()">Save Account</button>
  `);
}

async function submitAccount() {
  await api('/api/accounts', {
    method: 'POST',
    body: {
      code: document.getElementById('ac-code').value,
      name: document.getElementById('ac-name').value,
      account_type: document.getElementById('ac-type').value,
      tax_type: document.getElementById('ac-tax').value,
    },
  });
  await refreshCache();
  closeModal();
  toast('Account added');
  navigate('accounts');
}

async function toggleWatchlist(id, checked) {
  await api(`/api/accounts/${id}`, { method: 'PUT', body: { watchlist: checked } });
  toast(checked ? 'Added to Dashboard Watchlist' : 'Removed from Watchlist');
}

async function renderManualJournals(root) {
  const [mjs, journals] = await Promise.all([api('/api/manual-journals'), api('/api/journals')]);
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Manual Journals &amp; Double-Entry General Ledger</h1>
      <button class="xui-btn xui-btn-primary" onclick="openManualJournalModal()">+ New Manual Journal</button>
    </div>
    <div class="xui-card">
      <div class="xui-card-header"><h3 class="xui-card-title">Complete General Ledger Journals (${journals.length} posted)</h3></div>
      <div class="xui-table-wrap"><table class="xui-table">
        <thead><tr><th>#</th><th>Date</th><th>Source</th><th>Narration</th><th>Lines (DR / CR)</th></tr></thead>
        <tbody>
          ${journals.map(j => `
            <tr>
              <td><strong>#${j.journal_number}</strong></td>
              <td>${esc(j.journal_date)}</td>
              <td>${badge(j.source_type)}</td>
              <td><strong>${esc(j.narration)}</strong><div class="muted small">Ref: ${esc(j.reference)}</div></td>
              <td>
                ${j.lines.map(l => `
                  <div class="small" style="display:flex;justify-content:space-between;gap:14px;">
                    <span>${esc(l.account_code)} ${esc(l.account_name)}</span>
                    <span class="num">${l.debit > 0 ? 'DR ' + money(l.debit) : 'CR ' + money(l.credit)}</span>
                  </div>
                `).join('')}
              </td>
            </tr>
          `).join('')}
        </tbody>
      </table></div>
    </div>
  `;
}

// ==================== ALL FINANCIAL REPORTS ====================

async function renderReports(root, activeReport = 'profit-and-loss') {
  const tabs = [
    ['profit-and-loss', 'Profit & Loss'],
    ['balance-sheet', 'Balance Sheet'],
    ['trial-balance', 'Trial Balance'],
    ['general-ledger', 'General Ledger'],
    ['aged-receivables', 'Aged Receivables'],
    ['aged-payables', 'Aged Payables'],
    ['bank-summary', 'Bank Summary'],
    ['executive-summary', 'Executive Summary'],
  ];

  const data = await api(`/api/reports/${activeReport}`);
  let bodyHtml = '';

  if (activeReport === 'profit-and-loss') {
    const sec = (title, rows, totLabel, totVal) => `
      <tr class="report-section-hdr"><td colspan="3">${title}</td></tr>
      ${rows.map(r => `<tr><td>${esc(r.code)}</td><td>${esc(r.name)}</td><td class="num">${money(r.amount)}</td></tr>`).join('')}
      <tr class="report-total"><td colspan="2">${totLabel}</td><td class="num">${money(totVal)}</td></tr>
    `;
    bodyHtml = `
      <table class="xui-table">
        <thead><tr><th style="width:90px">Code</th><th>Account</th><th class="num">Amount (NZD)</th></tr></thead>
        <tbody>
          ${sec('Trading Income', data.trading_income, 'Total Trading Income', data.total_trading_income)}
          ${sec('Less Cost of Sales', data.cost_of_sales, 'Total Cost of Sales', data.total_cost_of_sales)}
          <tr class="report-total"><td colspan="2">Gross Profit</td><td class="num text-blue">${money(data.gross_profit)}</td></tr>
          ${data.other_income.length ? sec('Other Income', data.other_income, 'Total Other Income', data.total_other_income) : ''}
          ${sec('Less Operating Expenses', data.operating_expenses, 'Total Operating Expenses', data.total_operating_expenses)}
          <tr class="report-total"><td colspan="2" style="font-size:15px;">Net Profit</td><td class="num ${data.net_profit >= 0 ? 'text-green' : 'text-red'}" style="font-size:15px;">${money(data.net_profit)}</td></tr>
        </tbody>
      </table>`;
  } else if (activeReport === 'balance-sheet') {
    const sec = (title, rows, totLabel, totVal) => `
      <tr class="report-section-hdr"><td colspan="3">${title}</td></tr>
      ${rows.map(r => `<tr><td>${esc(r.code)}</td><td>${esc(r.name)}</td><td class="num">${money(r.amount)}</td></tr>`).join('')}
      <tr class="report-total"><td colspan="2">${totLabel}</td><td class="num">${money(totVal)}</td></tr>
    `;
    bodyHtml = `
      <div style="margin-bottom:10px;">${data.balanced ? '<span class="badge badge-paid">✓ BALANCED (Net Assets == Total Equity)</span>' : '<span class="badge badge-overdue">OUT OF BALANCE</span>'}</div>
      <table class="xui-table">
        <thead><tr><th style="width:90px">Code</th><th>Account</th><th class="num">As at ${esc(data.as_of_date)}</th></tr></thead>
        <tbody>
          ${sec('Bank', data.bank, 'Total Bank', data.total_bank)}
          ${sec('Current Assets', data.current_assets, 'Total Current Assets', data.total_current_assets)}
          ${sec('Fixed Assets', data.fixed_assets, 'Total Fixed Assets', data.total_fixed_assets)}
          <tr class="report-total"><td colspan="2">Total Assets</td><td class="num">${money(data.total_assets)}</td></tr>
          ${sec('Current Liabilities', data.current_liabilities, 'Total Current Liabilities', data.total_current_liabilities)}
          ${sec('Non-Current Liabilities', data.non_current_liabilities, 'Total Non-Current Liabilities', data.total_non_current_liabilities)}
          <tr class="report-total"><td colspan="2">Total Liabilities</td><td class="num">${money(data.total_liabilities)}</td></tr>
          <tr class="report-total"><td colspan="2">Net Assets</td><td class="num text-blue">${money(data.net_assets)}</td></tr>
          ${sec('Equity', data.equity, 'Total Equity', data.total_equity)}
        </tbody>
      </table>`;
  } else if (activeReport === 'trial-balance') {
    bodyHtml = `
      <div style="margin-bottom:10px;">${data.balanced ? '<span class="badge badge-paid">✓ BALANCED (Total Debits == Total Credits)</span>' : '<span class="badge badge-overdue">UNBALANCED</span>'}</div>
      <table class="xui-table">
        <thead><tr><th>Code</th><th>Account</th><th>Type</th><th class="num">YTD Debit</th><th class="num">YTD Credit</th></tr></thead>
        <tbody>
          ${data.rows.map(r => `<tr><td>${esc(r.code)}</td><td>${esc(r.name)}</td><td class="small muted">${esc(r.account_type)}</td><td class="num">${r.ytd_debit ? money(r.ytd_debit) : ''}</td><td class="num">${r.ytd_credit ? money(r.ytd_credit) : ''}</td></tr>`).join('')}
          <tr class="report-total"><td colspan="3">Total</td><td class="num">${money(data.total_debit)}</td><td class="num">${money(data.total_credit)}</td></tr>
        </tbody>
      </table>`;
  } else if (activeReport === 'general-ledger') {
    bodyHtml = `
      <table class="xui-table">
        <thead><tr><th>Date</th><th>Account</th><th>Source</th><th>Description</th><th class="num">Debit</th><th class="num">Credit</th><th class="num">Running Bal</th></tr></thead>
        <tbody>
          ${data.entries.map(e => `<tr><td>${esc(e.date)}</td><td><strong>${esc(e.account_code)}</strong> ${esc(e.account_name)}</td><td>${badge(e.source_type)}</td><td>${esc(e.description)}</td><td class="num">${e.debit ? money(e.debit) : ''}</td><td class="num">${e.credit ? money(e.credit) : ''}</td><td class="num">${money(e.running_balance)}</td></tr>`).join('')}
        </tbody>
      </table>`;
  } else if (activeReport === 'aged-receivables' || activeReport === 'aged-payables') {
    bodyHtml = `
      <table class="xui-table">
        <thead><tr><th>Contact</th><th class="num">Current</th><th class="num">1-30 Days</th><th class="num">31-60 Days</th><th class="num">61-90 Days</th><th class="num">90+ Days</th><th class="num">Total</th></tr></thead>
        <tbody>
          ${data.contacts.map(c => `<tr><td><strong>${esc(c.contact_name)}</strong></td><td class="num">${money(c.current)}</td><td class="num">${money(c.days_1_30)}</td><td class="num">${money(c.days_31_60)}</td><td class="num">${money(c.days_61_90)}</td><td class="num">${money(c.days_90_plus)}</td><td class="num"><strong>${money(c.total)}</strong></td></tr>`).join('')}
          <tr class="report-total"><td>Total</td><td class="num">${money(data.totals.current)}</td><td class="num">${money(data.totals.days_1_30)}</td><td class="num">${money(data.totals.days_31_60)}</td><td class="num">${money(data.totals.days_61_90)}</td><td class="num">${money(data.totals.days_90_plus)}</td><td class="num">${money(data.totals.total)}</td></tr>
        </tbody>
      </table>`;
  } else if (activeReport === 'bank-summary') {
    bodyHtml = `
      <table class="xui-table">
        <thead><tr><th>Bank Account</th><th class="num">Opening</th><th class="num">Cash Received</th><th class="num">Cash Spent</th><th class="num">Closing (Xero)</th><th class="num">Statement Bal</th></tr></thead>
        <tbody>
          ${data.accounts.map(a => `<tr><td><strong>${esc(a.name)}</strong> (${esc(a.code)})</td><td class="num">${money(a.opening_balance)}</td><td class="num text-green">${money(a.cash_received)}</td><td class="num text-red">${money(a.cash_spent)}</td><td class="num"><strong>${money(a.closing_balance)}</strong></td><td class="num">${money(a.statement_balance)}</td></tr>`).join('')}
        </tbody>
      </table>`;
  } else {
    bodyHtml = `
      <div class="xui-grid-4">
        <div class="kpi-box"><div class="kpi-label">Cash Position</div><div class="kpi-val text-blue">${money(data.cash_position)}</div></div>
        <div class="kpi-box"><div class="kpi-label">Income YTD</div><div class="kpi-val">${money(data.income_ytd)}</div></div>
        <div class="kpi-box"><div class="kpi-label">Net Profit YTD</div><div class="kpi-val text-green">${money(data.net_profit_ytd)}</div></div>
        <div class="kpi-box"><div class="kpi-label">Net Profit Margin</div><div class="kpi-val">${data.net_profit_margin_pct}%</div></div>
        <div class="kpi-box"><div class="kpi-label">Gross Margin</div><div class="kpi-val">${data.gross_profit_margin_pct}%</div></div>
        <div class="kpi-box"><div class="kpi-label">Accounts Receivable</div><div class="kpi-val">${money(data.accounts_receivable)}</div></div>
        <div class="kpi-box"><div class="kpi-label">Accounts Payable</div><div class="kpi-val">${money(data.accounts_payable)}</div></div>
        <div class="kpi-box"><div class="kpi-label">Current Ratio</div><div class="kpi-val">${data.current_ratio}x</div></div>
      </div>`;
  }

  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Financial Reports</h1>
      <div class="xui-actions">
        <a class="xui-btn" href="/api/reports/export-csv?report=${encodeURIComponent(activeReport)}" target="_blank">⬇ Export CSV</a>
        <button class="xui-btn" onclick="window.print()">🖨 Print / PDF</button>
      </div>
    </div>
    <div class="xui-tabs">
      ${tabs.map(([key, lbl]) => `<button class="xui-tab ${activeReport === key ? 'active' : ''}" onclick="renderReports(document.getElementById('app-root'),'${key}')">${lbl}</button>`).join('')}
    </div>
    <div class="xui-card"><div class="xui-card-body">${bodyHtml}</div></div>
  `;
}

// ==================== GST RETURN (NZ IRD GST101A) ====================

async function renderGstReturn(root) {
  const [preview, filed] = await Promise.all([api('/api/reports/gst-return'), api('/api/gst-returns')]);
  root.innerHTML = `
    <div class="xui-page-header">
      <div>
        <h1 class="xui-page-title">GST Return (NZ IRD GST101A)</h1>
        <div class="muted small">Period: ${esc(preview.period_start)} to ${esc(preview.period_end)}</div>
      </div>
      <button class="xui-btn xui-btn-green" onclick="fileGstNow('${preview.period_start}','${preview.period_end}')">Finalise &amp; File Return</button>
    </div>
    <div class="xui-grid-2">
      <div class="xui-card">
        <div class="xui-card-header"><h3 class="xui-card-title">GST101A Boxes</h3></div>
        <div class="xui-card-body">
          <table class="xui-table">
            <tbody>
              <tr><td><strong>Box 5</strong> — Total sales and income (incl. GST)</td><td class="num">${money(preview.box5_total_sales)}</td></tr>
              <tr><td><strong>Box 6</strong> — Zero-rated supplies</td><td class="num">${money(preview.box6_zero_rated)}</td></tr>
              <tr><td><strong>Box 7</strong> — Net taxable sales (Box 5 − Box 6)</td><td class="num">${money(preview.box7_net_sales)}</td></tr>
              <tr><td><strong>Box 8</strong> — Total GST collected on sales</td><td class="num"><strong>${money(preview.box8_gst_collected)}</strong></td></tr>
              <tr><td><strong>Box 11</strong> — Total purchases and expenses (incl. GST)</td><td class="num">${money(preview.box11_total_purchases)}</td></tr>
              <tr><td><strong>Box 13</strong> — Total GST credit on purchases</td><td class="num"><strong>${money(preview.box13_gst_credit)}</strong></td></tr>
              <tr class="report-total"><td><strong>Box 15</strong> — Net GST (${preview.net_direction === 'TO_PAY' ? 'To Pay IRD' : 'Refund Due'})</td><td class="num text-blue" style="font-size:16px;">${money(preview.box15_net_gst)}</td></tr>
            </tbody>
          </table>
        </div>
      </div>
      <div class="xui-card">
        <div class="xui-card-header"><h3 class="xui-card-title">Filed GST Returns (${filed.length})</h3></div>
        <div class="xui-card-body">
          ${filed.length === 0 ? '<div class="muted">No GST returns filed yet. Click "Finalise & File Return" to lock this period.</div>' : `
            <table class="xui-table">
              <thead><tr><th>Period</th><th class="num">Box 8</th><th class="num">Box 13</th><th class="num">Net GST</th><th>Status</th></tr></thead>
              <tbody>
                ${filed.map(f => `<tr><td>${esc(f.period_start)} → ${esc(f.period_end)}</td><td class="num">${money(f.box8_gst_collected)}</td><td class="num">${money(f.box13_gst_credit)}</td><td class="num"><strong>${money(f.box15_net_gst)}</strong></td><td>${badge(f.status)}</td></tr>`).join('')}
              </tbody>
            </table>
          `}
        </div>
      </div>
    </div>
    <div class="xui-card">
      <div class="xui-card-header"><h3 class="xui-card-title">GST Audit Report (${preview.audit_lines.length} transactions)</h3></div>
      <div class="xui-table-wrap"><table class="xui-table">
        <thead><tr><th>Date</th><th>Ref</th><th>Account</th><th>Description</th><th>Tax Type</th><th class="num">Net</th><th class="num">GST</th></tr></thead>
        <tbody>
          ${preview.audit_lines.map(a => `<tr><td>${esc(a.date)}</td><td>${esc(a.reference)}</td><td>${esc(a.account_code)} ${esc(a.account_name)}</td><td>${esc(a.description)}</td><td>${esc(a.tax_type)}</td><td class="num">${money(a.net_amount)}</td><td class="num">${money(a.tax_amount)}</td></tr>`).join('')}
        </tbody>
      </table></div>
    </div>
  `;
}

async function fileGstNow(start, end) {
  await api('/api/reports/gst-return/file', { method: 'POST', body: { period_start: start, period_end: end, due_date: todayISO(28) } });
  toast('GST Return finalised & recorded');
  navigate('gst');
}

// ==================== ANALYTICS & BUDGETS ====================

async function renderAnalytics(root) {
  const a = await api('/api/reports/analytics');
  root.innerHTML = `
    <div class="xui-page-header"><h1 class="xui-page-title">Business Snapshot &amp; Short-Term Cash Flow</h1></div>
    <div class="xui-grid-3" style="margin-bottom:16px;">
      <div class="kpi-box"><div class="kpi-label">Current Cash Balance</div><div class="kpi-val text-blue">${money(a.current_cash)}</div></div>
      <div class="kpi-box"><div class="kpi-label">30-Day Projected Balance</div><div class="kpi-val text-green">${money(a.projected_30_days.projected_balance)}</div><div class="small muted">+${money(a.projected_30_days.expected_in)} in / -${money(a.projected_30_days.expected_out)} out</div></div>
      <div class="kpi-box"><div class="kpi-label">90-Day Projected Balance</div><div class="kpi-val">${money(a.projected_90_days.projected_balance)}</div><div class="small muted">+${money(a.projected_90_days.expected_in)} in / -${money(a.projected_90_days.expected_out)} out</div></div>
    </div>
    <div class="xui-card">
      <div class="xui-card-header"><h3 class="xui-card-title">Monthly Cash In / Out Breakdown</h3></div>
      <div class="xui-table-wrap"><table class="xui-table">
        <thead><tr><th>Month</th><th class="num">Cash In</th><th class="num">Cash Out</th><th class="num">Net Movement</th></tr></thead>
        <tbody>
          ${a.monthly_cashflow.map(m => `<tr><td><strong>${esc(m.month)}</strong></td><td class="num text-green">${money(m.cash_in)}</td><td class="num text-red">${money(m.cash_out)}</td><td class="num"><strong>${money(m.net)}</strong></td></tr>`).join('')}
        </tbody>
      </table></div>
    </div>
  `;
}

async function renderBudgets(root) {
  const data = await api('/api/reports/budget-variance');
  root.innerHTML = `
    <div class="xui-page-header">
      <h1 class="xui-page-title">Budget Manager &amp; Variance (${data.year})</h1>
      <button class="xui-btn xui-btn-primary" onclick="openBudgetModal(${data.year})">+ Set Account Budget</button>
    </div>
    <div class="xui-card"><div class="xui-table-wrap"><table class="xui-table">
      <thead><tr><th>Account</th><th>Class</th><th class="num">YTD Actual</th><th class="num">Annual Budget</th><th class="num">Variance</th><th class="num">Var %</th></tr></thead>
      <tbody>
        ${data.rows.map(r => `<tr><td><strong>${esc(r.account_code)}</strong> ${esc(r.account_name)}</td><td>${badge(r.account_class)}</td><td class="num">${money(r.actual)}</td><td class="num">${money(r.budget)}</td><td class="num ${r.variance >= 0 ? 'text-green' : 'text-red'}">${money(r.variance)}</td><td class="num">${r.variance_pct}%</td></tr>`).join('')}
      </tbody>
    </table></div></div>
  `;
}

function openBudgetModal(year) {
  openModal(`Set Monthly Budget (${year})`, `
    <div class="form-grid">
      <div class="field"><label>Account</label><select id="bg-acc">${accountOptionsHtml('200')}</select></div>
      <div class="field"><label>Monthly Amount (NZD)</label><input id="bg-amt" type="number" step="0.01" value="5000" /></div>
    </div>
  `, `
    <button class="xui-btn" onclick="closeModal()">Cancel</button>
    <button class="xui-btn xui-btn-primary" onclick="submitBudget(${year})">Save Budget</button>
  `);
}

async function submitBudget(year) {
  await api('/api/budgets', {
    method: 'POST',
    body: { period_year: year, account_code: document.getElementById('bg-acc').value, monthly_amount: parseFloat(document.getElementById('bg-amt').value) || 0 },
  });
  closeModal();
  toast('Budget updated');
  navigate('budgets');
}
