use crate::ledger::{
    PendingJournalLine, compute_lines, now_iso, post_bank_transaction_journal, post_credit_note_journal,
    post_invoice_journal, post_journal, post_payment_journal, record_history, round2,
};
use crate::models::DocumentLineInput;
use crate::payroll::{create_draft_pay_run, post_pay_run};
use chrono::{Datelike, Duration, Utc};
use rusqlite::{Connection, params};
use uuid::Uuid;

fn days_ago(n: i64) -> String {
    (Utc::now().date_naive() - Duration::days(n))
        .format("%Y-%m-%d")
        .to_string()
}

fn days_ahead(n: i64) -> String {
    (Utc::now().date_naive() + Duration::days(n))
        .format("%Y-%m-%d")
        .to_string()
}

pub fn seed_if_empty(conn: &Connection) -> Result<(), String> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM organisations", [], |r| r.get(0))
        .unwrap_or(0);
    if count > 0 {
        return Ok(());
    }
    seed_demo_company(conn)
}

pub fn reset_and_seed(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "PRAGMA foreign_keys = OFF;
         DELETE FROM history_records;
         DELETE FROM webhook_events;
         DELETE FROM webhooks;
         DELETE FROM files;
         DELETE FROM folders;
         DELETE FROM budgets;
         DELETE FROM gst_returns;
         DELETE FROM timesheets;
         DELETE FROM leave_requests;
         DELETE FROM payslips;
         DELETE FROM pay_runs;
         DELETE FROM employees;
         DELETE FROM project_expenses;
         DELETE FROM project_time_entries;
         DELETE FROM project_tasks;
         DELETE FROM projects;
         DELETE FROM fixed_assets;
         DELETE FROM expense_claims;
         DELETE FROM manual_journals;
         DELETE FROM journal_lines;
         DELETE FROM journals;
         DELETE FROM bank_rules;
         DELETE FROM bank_statement_lines;
         DELETE FROM bank_transfers;
         DELETE FROM bank_transactions;
         DELETE FROM batch_payments;
         DELETE FROM payments;
         DELETE FROM purchase_orders;
         DELETE FROM quotes;
         DELETE FROM credit_allocations;
         DELETE FROM credit_note_lines;
         DELETE FROM credit_notes;
         DELETE FROM repeating_invoices;
         DELETE FROM invoice_lines;
         DELETE FROM invoices;
         DELETE FROM items;
         DELETE FROM contact_group_members;
         DELETE FROM contact_groups;
         DELETE FROM contacts;
         DELETE FROM branding_themes;
         DELETE FROM tracking_options;
         DELETE FROM tracking_categories;
         DELETE FROM currencies;
         DELETE FROM tax_rates;
         DELETE FROM accounts;
         DELETE FROM organisations;
         PRAGMA foreign_keys = ON;",
    )
    .map_err(|e| format!("Reset failed: {e}"))?;

    seed_demo_company(conn)
}

pub fn seed_demo_company(conn: &Connection) -> Result<(), String> {
    let ts = now_iso();
    let org_id = Uuid::new_v4().to_string();

    conn.execute(
        "INSERT INTO organisations (id, name, legal_name, short_code, country_code, base_currency, tax_number, registration_number, financial_year_end_day, financial_year_end_month, sales_tax_basis, sales_tax_period, line_amount_types, address, phone, email, website, is_demo, created_at)
         VALUES (?1, 'Demo Company (NZ)', 'Demo Company New Zealand Limited', '!DEMO1', 'NZ', 'NZD', '123-456-789', '9429041234567', 31, 3, 'INVOICE', 'TWOMONTHLY', 'Exclusive', '19-23 Taranaki Street, Te Aro, Wellington 6011, New Zealand', '+64 4 819 4800', 'accounts@democompany.co.nz', 'https://democompany.co.nz', 1, ?2)",
        params![org_id, ts],
    ).map_err(|e| e.to_string())?;

    // Tax Rates (NZ GST)
    let tax_rates = [
        ("OUTPUT2", "15% GST on Income", 0.15, "OUTPUT"),
        ("INPUT2", "15% GST on Expenses", 0.15, "INPUT"),
        ("NONE", "No GST", 0.0, "NONE"),
        ("EXEMPT", "Exempt Income", 0.0, "EXEMPT"),
        ("EXEMPTEXPENSES", "Exempt Expenses", 0.0, "EXEMPT"),
        ("ZERORATED", "Zero Rated", 0.0, "ZERORATED"),
        ("ZERORATEDOUTPUT", "Zero Rated Exports", 0.0, "ZERORATEDOUTPUT"),
        ("ZERORATEDINPUT", "Zero Rated Purchases", 0.0, "ZERORATEDINPUT"),
    ];
    for (tt, name, rate, rtt) in tax_rates {
        conn.execute(
            "INSERT INTO tax_rates (tax_type, name, rate, report_tax_type) VALUES (?1, ?2, ?3, ?4)",
            params![tt, name, rate, rtt],
        ).map_err(|e| e.to_string())?;
    }

    // Multi-Currency Rates (Base: NZD)
    let currencies = [
        ("NZD", "New Zealand Dollar", 1.0),
        ("USD", "United States Dollar", 0.59),
        ("AUD", "Australian Dollar", 0.91),
        ("GBP", "British Pound", 0.47),
        ("EUR", "Euro", 0.55),
        ("CAD", "Canadian Dollar", 0.82),
        ("JPY", "Japanese Yen", 91.50),
    ];
    for (code, desc, rate) in currencies {
        conn.execute(
            "INSERT INTO currencies (code, description, rate_to_base, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![code, desc, rate, ts],
        ).map_err(|e| e.to_string())?;
    }

    // Tracking Categories (Xero Demo Company classic: Region)
    let tc_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO tracking_categories (id, name, status) VALUES (?1, 'Region', 'ACTIVE')",
        params![tc_id],
    ).map_err(|e| e.to_string())?;
    let mut opt_north = String::new();
    for opt in ["North", "South", "Eastside", "Westside"] {
        let oid = Uuid::new_v4().to_string();
        if opt == "North" { opt_north = oid.clone(); }
        conn.execute(
            "INSERT INTO tracking_options (id, category_id, name, status) VALUES (?1, ?2, ?3, 'ACTIVE')",
            params![oid, tc_id, opt],
        ).map_err(|e| e.to_string())?;
    }

    // Branding Themes
    let bt_std = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO branding_themes (id, name, terms, is_default) VALUES (?1, 'Standard', 'Payment due within 20 days. Please quote invoice number as reference.', 1)",
        params![bt_std],
    ).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO branding_themes (id, name, terms, is_default) VALUES (?1, 'Special Projects', '50% deposit on acceptance, balance on completion.', 0)",
        params![Uuid::new_v4().to_string()],
    ).map_err(|e| e.to_string())?;

    // Full Xero NZ Chart of Accounts
    let accounts = [
        ("090", "Business Bank Account", "BANK", "ASSET", "NONE", 1, 0, "02-0500-0123456-00", "BANK", 1, 1),
        ("091", "Business Savings Account", "BANK", "ASSET", "NONE", 1, 0, "02-0500-0123456-01", "BANK", 1, 0),
        ("200", "Sales", "REVENUE", "REVENUE", "OUTPUT2", 0, 0, "", "", 0, 1),
        ("260", "Other Revenue", "OTHERINCOME", "REVENUE", "OUTPUT2", 0, 0, "", "", 0, 0),
        ("270", "Interest Income", "OTHERINCOME", "REVENUE", "NONE", 0, 0, "", "", 0, 0),
        ("300", "Purchases", "DIRECTCOSTS", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("310", "Cost of Goods Sold", "DIRECTCOSTS", "EXPENSE", "INPUT2", 0, 0, "", "", 0, 0),
        ("400", "Advertising", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 1),
        ("404", "Bank Fees", "EXPENSE", "EXPENSE", "NONE", 0, 0, "", "", 0, 0),
        ("408", "Cleaning", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("412", "Consulting & Accounting", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("416", "Depreciation", "DEPRECIATN", "EXPENSE", "NONE", 0, 0, "", "", 0, 0),
        ("420", "Entertainment", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 1),
        ("429", "General Expenses", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("433", "Insurance", "EXPENSE", "EXPENSE", "INPUT2", 0, 0, "", "", 0, 0),
        ("449", "Motor Vehicle Expenses", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("453", "Office Expenses", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("461", "Printing & Stationery", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("469", "Rent", "EXPENSE", "EXPENSE", "INPUT2", 0, 0, "", "", 0, 1),
        ("473", "Repairs and Maintenance", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("477", "Wages and Salaries", "WAGESEXPENSE", "EXPENSE", "NONE", 0, 0, "", "", 0, 1),
        ("478", "KiwiSaver Employer Contributions", "SUPERANNUATIONEXPENSE", "EXPENSE", "NONE", 0, 0, "", "", 0, 0),
        ("485", "Subscriptions", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("489", "Telephone & Internet", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("493", "Travel - National", "EXPENSE", "EXPENSE", "INPUT2", 0, 1, "", "", 0, 0),
        ("610", "Accounts Receivable", "CURRENT", "ASSET", "NONE", 0, 0, "", "", 1, 0),
        ("620", "Prepayments", "PREPAYMENT", "ASSET", "NONE", 0, 0, "", "", 1, 0),
        ("630", "Inventory", "INVENTORY", "ASSET", "NONE", 0, 0, "", "", 1, 0),
        ("710", "Office Equipment", "FIXED", "ASSET", "INPUT2", 0, 0, "", "", 0, 0),
        ("711", "Less Accumulated Depreciation on Office Equipment", "FIXED", "ASSET", "NONE", 0, 0, "", "", 0, 0),
        ("720", "Computer Equipment", "FIXED", "ASSET", "INPUT2", 0, 0, "", "", 0, 0),
        ("721", "Less Accumulated Depreciation on Computer Equipment", "FIXED", "ASSET", "NONE", 0, 0, "", "", 0, 0),
        ("800", "Accounts Payable", "CURRLIAB", "LIABILITY", "NONE", 0, 0, "", "", 1, 0),
        ("804", "Unpaid Expense Claims", "CURRLIAB", "LIABILITY", "NONE", 0, 0, "", "", 1, 0),
        ("820", "GST", "CURRLIAB", "LIABILITY", "NONE", 0, 0, "", "", 1, 0),
        ("825", "PAYE Payable", "PAYGLIABILITY", "LIABILITY", "NONE", 0, 0, "", "", 1, 0),
        ("826", "KiwiSaver Payable", "SUPERANNUATIONLIABILITY", "LIABILITY", "NONE", 0, 0, "", "", 1, 0),
        ("830", "Income Tax Payable", "CURRLIAB", "LIABILITY", "NONE", 0, 0, "", "", 0, 0),
        ("860", "Rounding", "CURRLIAB", "LIABILITY", "NONE", 0, 0, "", "", 1, 0),
        ("900", "Loan - Business Term Facility", "TERMLIAB", "LIABILITY", "NONE", 0, 0, "", "", 0, 0),
        ("960", "Retained Earnings", "EQUITY", "EQUITY", "NONE", 0, 0, "", "", 1, 0),
        ("970", "Owner A Funds Introduced", "EQUITY", "EQUITY", "NONE", 0, 0, "", "", 0, 0),
        ("980", "Owner A Drawings", "EQUITY", "EQUITY", "NONE", 0, 0, "", "", 0, 0),
    ];

    for (code, name, atype, aclass, ttype, en_pay, show_exp, bnum, btype, is_sys, wl) in accounts {
        conn.execute(
            "INSERT INTO accounts (id, code, name, account_type, account_class, tax_type, enable_payments, show_in_expense_claims, bank_account_number, bank_account_type, is_system, watchlist, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![Uuid::new_v4().to_string(), code, name, atype, aclass, ttype, en_pay, show_exp, bnum, btype, is_sys, wl, ts],
        ).map_err(|e| e.to_string())?;
    }

    // Contacts (Xero Demo Company NZ classics)
    let contacts_spec = [
        ("Ridgeway University", "Claire", "Thompson", "accounts@ridgeway.ac.nz", "04 555 0101", "Wellington", 1, 0),
        ("Bayside Club", "Marcus", "Vance", "finance@baysideclub.co.nz", "09 555 0192", "Auckland", 1, 0),
        ("City Limousines", "David", "Ngata", "bookings@citylimos.co.nz", "04 555 0144", "Wellington", 1, 1),
        ("DI Designs", "Sophie", "Kerr", "sophie@didesigns.co.nz", "03 555 0188", "Christchurch", 1, 0),
        ("Smart Agency", "Hannah", "Reeves", "billing@smartagency.co.nz", "09 555 0211", "Auckland", 1, 1),
        ("Central Copiers", "Peter", "Galloway", "billing@centralcopiers.co.nz", "04 555 0330", "Wellington", 0, 1),
        ("Swanston Security", "Grant", "Mead", "accounts@swanstonsec.co.nz", "04 555 0412", "Wellington", 0, 1),
        ("Truxton Property Management", "Rachel", "Sinclair", "rent@truxtonpm.co.nz", "04 555 0520", "Wellington", 0, 1),
        ("Spark Business NZ", "Billing", "Team", "invoices@spark.co.nz", "0800 323 232", "Auckland", 0, 1),
        ("Marine Systems", "Callum", "Fraser", "ap@marinesystems.co.nz", "09 555 0778", "Auckland", 1, 0),
    ];

    let mut cid_map = std::collections::HashMap::new();
    for (idx, (name, fnm, lnm, email, phone, city, is_c, is_s)) in contacts_spec.iter().enumerate() {
        let cid = Uuid::new_v4().to_string();
        cid_map.insert(*name, cid.clone());
        conn.execute(
            "INSERT INTO contacts (id, contact_number, name, first_name, last_name, email, phone, city, country, is_customer, is_supplier, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'New Zealand', ?9, ?10, ?11)",
            params![cid, format!("CON-{:04}", idx + 1), name, fnm, lnm, email, phone, city, is_c, is_s, ts],
        ).map_err(|e| e.to_string())?;
    }

    // Contact Group
    let cg_id = Uuid::new_v4().to_string();
    conn.execute("INSERT INTO contact_groups (id, name) VALUES (?1, 'VIP Clients')", params![cg_id]).map_err(|e| e.to_string())?;
    for vip in ["Ridgeway University", "Bayside Club", "Marine Systems"] {
        let _ = conn.execute("INSERT INTO contact_group_members (group_id, contact_id) VALUES (?1, ?2)", params![cg_id, cid_map[vip]]);
    }

    // Items / Inventory (Tracked & Untracked)
    let items_spec = [
        ("GB1-WHITE", "Golf Balls - White Single", "Pro tour white golf balls", 1, 45.0, 20.0, 150.0),
        ("TS-BLK-L", "Branded Polo Shirt - Black L", "Embroidered cotton polo", 1, 65.0, 28.0, 80.0),
        ("BOOK-ADV", "Advisory & Bookkeeping Hour", "Monthly cloud accounting & advisory", 0, 165.0, 0.0, 0.0),
        ("DEV-WEB", "Custom Web Development", "Hourly engineering services", 0, 185.0, 0.0, 0.0),
        ("HW-DOCK", "USB-C Thunderbolt Dock", "Hardware accessory (tracked)", 1, 320.0, 180.0, 25.0),
    ];
    for (code, name, desc, tracked, s_price, p_price, qty) in items_spec {
        let pool = round2(p_price * qty);
        conn.execute(
            "INSERT INTO items (id, code, name, description, purchase_description, is_sold, is_purchased, is_tracked, sale_price, sale_account_code, sale_tax_type, purchase_price, purchase_account_code, purchase_tax_type, inventory_asset_account_code, cogs_account_code, qty_on_hand, total_cost_pool, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4, 1, 1, ?5, ?6, '200', 'OUTPUT2', ?7, '300', 'INPUT2', '630', '310', ?8, ?9, ?10)",
            params![Uuid::new_v4().to_string(), code, name, desc, tracked, s_price, p_price, qty, pool, ts],
        ).map_err(|e| e.to_string())?;
    }

    // Opening Balances Journal (Balanced: Assets = Liabilities + Equity)
    // Bank 090: $42,500, Savings 091: $25,000, Inventory 630: $9,740, Office Equip 710: $12,000, Computer Equip 720: $18,500
    // Accum Dep 711: -$2,000, Accum Dep 721: -$3,500, Loan 900: $15,000, Owner Equity 970: $50,000, Retained Earnings 960: $37,240
    // DR: 42500 + 25000 + 9740 + 12000 + 18500 = 107,740
    // CR: 2000 + 3500 + 15000 + 50000 + 37240 = 107,740
    post_journal(
        conn,
        &days_ago(95),
        "MANJOURNAL",
        "OPENING",
        "OB-001",
        "Opening Balances - Demo Company (NZ)",
        &[
            PendingJournalLine { account_code: "090".into(), description: "Opening Bank Balance".into(), debit: 42500.0, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "091".into(), description: "Opening Savings Balance".into(), debit: 25000.0, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "630".into(), description: "Opening Inventory".into(), debit: 9740.0, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "710".into(), description: "Office Fitout & Furniture".into(), debit: 12000.0, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "720".into(), description: "MacBook Pro Fleet".into(), debit: 18500.0, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "711".into(), description: "Opening Accum Dep - Office Equip".into(), debit: 0.0, credit: 2000.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "721".into(), description: "Opening Accum Dep - Computers".into(), debit: 0.0, credit: 3500.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "900".into(), description: "Business Term Facility".into(), debit: 0.0, credit: 15000.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "970".into(), description: "Owner Capital Introduced".into(), debit: 0.0, credit: 50000.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "960".into(), description: "Opening Retained Earnings".into(), debit: 0.0, credit: 37240.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
        ],
    )?;

    // Helper to create invoices/bills cleanly
    let create_inv = |inv_type: &str, num: &str, contact: &str, date: &str, due: &str, status: &str, refr: &str, lines: Vec<DocumentLineInput>| -> Result<(String, f64), String> {
        let id = Uuid::new_v4().to_string();
        let (comp, sub, tax, tot) = compute_lines(conn, &lines, "Exclusive");
        let amt_due = if status == "AUTHORISED" { tot } else { 0.0 };
        conn.execute(
            "INSERT INTO invoices (id, invoice_type, invoice_number, reference, contact_id, date, due_date, status, line_amount_types, currency_code, currency_rate, sub_total, total_tax, total, amount_paid, amount_credited, amount_due, sent_to_contact, branding_theme_id, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'Exclusive', 'NZD', 1.0, ?9, ?10, ?11, 0.0, 0.0, ?12, 1, ?13, ?14)",
            params![id, inv_type, num, refr, cid_map[contact], date, due, status, sub, tax, tot, amt_due, bt_std, ts],
        ).map_err(|e| e.to_string())?;
        for (idx, l) in comp.iter().enumerate() {
            conn.execute(
                "INSERT INTO invoice_lines (id, invoice_id, sort_order, item_code, description, quantity, unit_amount, discount_rate, account_code, tax_type, tax_amount, line_amount, tracking_option_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![Uuid::new_v4().to_string(), id, idx as i32, l.item_code, l.description, l.quantity, l.unit_amount, l.discount_rate, l.account_code, l.tax_type, l.tax_amount, l.line_amount, l.tracking_option_id],
            ).map_err(|e| e.to_string())?;
        }
        if status == "AUTHORISED" || status == "PAID" {
            post_invoice_journal(conn, &id)?;
        }
        Ok((id, tot))
    };

    // Sales Invoices (Paid, Overdue, Awaiting Payment, Draft)
    let (inv1_id, inv1_tot) = create_inv(
        "ACCREC", "INV-0041", "Ridgeway University", &days_ago(55), &days_ago(35), "AUTHORISED", "Q3 Portal Upgrade",
        vec![DocumentLineInput { item_code: "DEV-WEB".into(), description: "Campus Portal Architecture & API".into(), quantity: 40.0, unit_amount: 185.0, discount_rate: 0.0, account_code: "200".into(), tax_type: "OUTPUT2".into(), tracking_option_id: opt_north.clone() }],
    )?;
    // Pay INV-0041 in full
    let pay1_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO payments (id, invoice_id, bank_account_code, date, amount, reference, payment_type, status, is_reconciled, updated_at)
         VALUES (?1, ?2, '090', ?3, ?4, 'INV-0041', 'ACCRECPAYMENT', 'AUTHORISED', 1, ?5)",
        params![pay1_id, inv1_id, days_ago(38), inv1_tot, ts],
    ).map_err(|e| e.to_string())?;
    post_payment_journal(conn, &pay1_id, "ACCREC", "INV-0041", "090", &days_ago(38), inv1_tot, "Ridgeway University")?;
    conn.execute("UPDATE invoices SET amount_paid = ?1, amount_due = 0.0, status = 'PAID' WHERE id = ?2", params![inv1_tot, inv1_id]).map_err(|e| e.to_string())?;

    let (inv2_id, inv2_tot) = create_inv(
        "ACCREC", "INV-0042", "Bayside Club", &days_ago(40), &days_ago(20), "AUTHORISED", "Pro Shop Stock",
        vec![
            DocumentLineInput { item_code: "GB1-WHITE".into(), description: "Golf Balls - White Single".into(), quantity: 30.0, unit_amount: 45.0, discount_rate: 0.0, account_code: "200".into(), tax_type: "OUTPUT2".into(), tracking_option_id: opt_north.clone() },
            DocumentLineInput { item_code: "TS-BLK-L".into(), description: "Branded Polo Shirt - Black L".into(), quantity: 15.0, unit_amount: 65.0, discount_rate: 5.0, account_code: "200".into(), tax_type: "OUTPUT2".into(), tracking_option_id: opt_north.clone() },
        ],
    )?;
    // Pay INV-0042
    let pay2_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO payments (id, invoice_id, bank_account_code, date, amount, reference, payment_type, status, is_reconciled, updated_at)
         VALUES (?1, ?2, '090', ?3, ?4, 'INV-0042', 'ACCRECPAYMENT', 'AUTHORISED', 1, ?5)",
        params![pay2_id, inv2_id, days_ago(18), inv2_tot, ts],
    ).map_err(|e| e.to_string())?;
    post_payment_journal(conn, &pay2_id, "ACCREC", "INV-0042", "090", &days_ago(18), inv2_tot, "Bayside Club")?;
    conn.execute("UPDATE invoices SET amount_paid = ?1, amount_due = 0.0, status = 'PAID' WHERE id = ?2", params![inv2_tot, inv2_id]).map_err(|e| e.to_string())?;

    // Overdue Invoice (ready to match against bank feed!)
    let (_inv3_id, inv3_tot) = create_inv(
        "ACCREC", "INV-0043", "City Limousines", &days_ago(32), &days_ago(12), "AUTHORISED", "Fleet Booking Integration",
        vec![DocumentLineInput { item_code: "DEV-WEB".into(), description: "Dispatch API & Dashboard".into(), quantity: 24.0, unit_amount: 185.0, discount_rate: 0.0, account_code: "200".into(), tax_type: "OUTPUT2".into(), tracking_option_id: opt_north.clone() }],
    )?;

    // Awaiting Payment Invoice (upcoming)
    let (_inv4_id, inv4_tot) = create_inv(
        "ACCREC", "INV-0044", "Marine Systems", &days_ago(8), &days_ahead(12), "AUTHORISED", "Hardware & Retainer",
        vec![
            DocumentLineInput { item_code: "HW-DOCK".into(), description: "USB-C Thunderbolt Dock".into(), quantity: 5.0, unit_amount: 320.0, discount_rate: 0.0, account_code: "200".into(), tax_type: "OUTPUT2".into(), tracking_option_id: String::new() },
            DocumentLineInput { item_code: "BOOK-ADV".into(), description: "Advisory & Bookkeeping Hour".into(), quantity: 10.0, unit_amount: 165.0, discount_rate: 0.0, account_code: "200".into(), tax_type: "OUTPUT2".into(), tracking_option_id: String::new() },
        ],
    )?;

    // Overdue Invoice #2
    let (_inv5_id, _inv5_tot) = create_inv(
        "ACCREC", "INV-0045", "DI Designs", &days_ago(48), &days_ago(28), "AUTHORISED", "Brand Retainer",
        vec![DocumentLineInput { item_code: "BOOK-ADV".into(), description: "Monthly Advisory Retainer".into(), quantity: 8.0, unit_amount: 165.0, discount_rate: 0.0, account_code: "200".into(), tax_type: "OUTPUT2".into(), tracking_option_id: String::new() }],
    )?;

    // Draft Invoice
    let _ = create_inv(
        "ACCREC", "INV-0046", "Smart Agency", &days_ago(1), &days_ahead(19), "DRAFT", "Website Redesign Phase 2",
        vec![DocumentLineInput { item_code: "DEV-WEB".into(), description: "Frontend Architecture Sprint".into(), quantity: 16.0, unit_amount: 185.0, discount_rate: 0.0, account_code: "200".into(), tax_type: "OUTPUT2".into(), tracking_option_id: String::new() }],
    )?;

    // Supplier Bills (Paid, Overdue, Awaiting Payment, Draft)
    let (bill1_id, bill1_tot) = create_inv(
        "ACCPAY", "BILL-201", "Truxton Property Management", &days_ago(35), &days_ago(15), "AUTHORISED", "Office Rent - Last Month",
        vec![DocumentLineInput { item_code: String::new(), description: "Level 4 Taranaki St Office Lease".into(), quantity: 1.0, unit_amount: 3200.0, discount_rate: 0.0, account_code: "469".into(), tax_type: "INPUT2".into(), tracking_option_id: String::new() }],
    )?;
    let pay_b1 = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO payments (id, invoice_id, bank_account_code, date, amount, reference, payment_type, status, is_reconciled, updated_at)
         VALUES (?1, ?2, '090', ?3, ?4, 'RENT', 'ACCPAYPAYMENT', 'AUTHORISED', 1, ?5)",
        params![pay_b1, bill1_id, days_ago(15), bill1_tot, ts],
    ).map_err(|e| e.to_string())?;
    post_payment_journal(conn, &pay_b1, "ACCPAY", "BILL-201", "090", &days_ago(15), bill1_tot, "Truxton Property Management")?;
    conn.execute("UPDATE invoices SET amount_paid = ?1, amount_due = 0.0, status = 'PAID' WHERE id = ?2", params![bill1_tot, bill1_id]).map_err(|e| e.to_string())?;

    // Unpaid Bill ready to match in Bank Reconciliation!
    let (_bill2_id, bill2_tot) = create_inv(
        "ACCPAY", "BILL-202", "Central Copiers", &days_ago(18), &days_ago(3), "AUTHORISED", "Printer Lease & Toner",
        vec![DocumentLineInput { item_code: String::new(), description: "Multifunction Copier Monthly Service".into(), quantity: 1.0, unit_amount: 420.0, discount_rate: 0.0, account_code: "461".into(), tax_type: "INPUT2".into(), tracking_option_id: String::new() }],
    )?;

    let (_bill3_id, _bill3_tot) = create_inv(
        "ACCPAY", "BILL-203", "Swanston Security", &days_ago(10), &days_ahead(10), "AUTHORISED", "Alarm Monitoring",
        vec![DocumentLineInput { item_code: String::new(), description: "24/7 Commercial Security Monitoring".into(), quantity: 1.0, unit_amount: 280.0, discount_rate: 0.0, account_code: "429".into(), tax_type: "INPUT2".into(), tracking_option_id: String::new() }],
    )?;

    let (_bill4_id, _bill4_tot) = create_inv(
        "ACCPAY", "BILL-204", "Truxton Property Management", &days_ago(5), &days_ahead(15), "AUTHORISED", "Office Rent - Current Month",
        vec![DocumentLineInput { item_code: String::new(), description: "Level 4 Taranaki St Office Lease".into(), quantity: 1.0, unit_amount: 3200.0, discount_rate: 0.0, account_code: "469".into(), tax_type: "INPUT2".into(), tracking_option_id: String::new() }],
    )?;

    // Credit Note (Authorised)
    let cn_id = Uuid::new_v4().to_string();
    let cn_lines = vec![DocumentLineInput {
        item_code: String::new(),
        description: "Goodwill discount on Q3 support".into(),
        quantity: 1.0,
        unit_amount: 250.0,
        discount_rate: 0.0,
        account_code: "200".into(),
        tax_type: "OUTPUT2".into(),
        tracking_option_id: String::new(),
    }];
    let (cn_comp, cn_sub, cn_tax, cn_tot) = compute_lines(conn, &cn_lines, "Exclusive");
    conn.execute(
        "INSERT INTO credit_notes (id, credit_note_type, credit_note_number, reference, contact_id, date, status, line_amount_types, currency_code, currency_rate, sub_total, total_tax, total, remaining_credit, updated_at)
         VALUES (?1, 'ACCRECCREDIT', 'CN-0001', 'Goodwill', ?2, ?3, 'AUTHORISED', 'Exclusive', 'NZD', 1.0, ?4, ?5, ?6, ?6, ?7)",
        params![cn_id, cid_map["DI Designs"], days_ago(14), cn_sub, cn_tax, cn_tot, ts],
    ).map_err(|e| e.to_string())?;
    for (i, l) in cn_comp.iter().enumerate() {
        conn.execute(
            "INSERT INTO credit_note_lines (id, credit_note_id, sort_order, item_code, description, quantity, unit_amount, account_code, tax_type, tax_amount, line_amount)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![Uuid::new_v4().to_string(), cn_id, i as i32, l.item_code, l.description, l.quantity, l.unit_amount, l.account_code, l.tax_type, l.tax_amount, l.line_amount],
        ).map_err(|e| e.to_string())?;
    }
    post_credit_note_journal(conn, &cn_id, "ACCRECCREDIT", "CN-0001", &days_ago(14), "DI Designs", &cn_comp, cn_tot, cn_tax)?;

    // Quotes
    let q_lines = vec![DocumentLineInput {
        item_code: "DEV-WEB".into(),
        description: "Mobile Booking Portal MVP".into(),
        quantity: 60.0,
        unit_amount: 185.0,
        discount_rate: 0.0,
        account_code: "200".into(),
        tax_type: "OUTPUT2".into(),
        tracking_option_id: opt_north.clone(),
    }];
    let (_, q_sub, q_tax, q_tot) = compute_lines(conn, &q_lines, "Exclusive");
    conn.execute(
        "INSERT INTO quotes (id, quote_number, reference, title, summary, terms, contact_id, date, expiry_date, status, line_amount_types, currency_code, sub_total, total_tax, total, lines_json, updated_at)
         VALUES (?1, 'QU-0012', 'Mobile MVP', 'Mobile Booking Portal', 'Full design & Rust backend implementation', 'Valid for 30 days', ?2, ?3, ?4, 'SENT', 'Exclusive', 'NZD', ?5, ?6, ?7, ?8, ?9)",
        params![Uuid::new_v4().to_string(), cid_map["Ridgeway University"], days_ago(6), days_ahead(24), q_sub, q_tax, q_tot, serde_json::to_string(&q_lines).unwrap(), ts],
    ).map_err(|e| e.to_string())?;

    // Purchase Orders
    let po_lines = vec![DocumentLineInput {
        item_code: "HW-DOCK".into(),
        description: "USB-C Thunderbolt Dock Restock".into(),
        quantity: 10.0,
        unit_amount: 180.0,
        discount_rate: 0.0,
        account_code: "300".into(),
        tax_type: "INPUT2".into(),
        tracking_option_id: String::new(),
    }];
    let (_, po_sub, po_tax, po_tot) = compute_lines(conn, &po_lines, "Exclusive");
    conn.execute(
        "INSERT INTO purchase_orders (id, po_number, reference, contact_id, date, delivery_date, delivery_address, attention_to, status, line_amount_types, currency_code, sub_total, total_tax, total, lines_json, updated_at)
         VALUES (?1, 'PO-0008', 'Q4 Stock', ?2, ?3, ?4, '19 Taranaki St, Wellington', 'Warehouse Desk', 'AUTHORISED', 'Exclusive', 'NZD', ?5, ?6, ?7, ?8, ?9)",
        params![Uuid::new_v4().to_string(), cid_map["Smart Agency"], days_ago(4), days_ahead(7), po_sub, po_tax, po_tot, serde_json::to_string(&po_lines).unwrap(), ts],
    ).map_err(|e| e.to_string())?;

    // Repeating Invoice
    let rep_lines = vec![DocumentLineInput {
        item_code: "BOOK-ADV".into(),
        description: "Monthly Managed Hosting & Advisory".into(),
        quantity: 4.0,
        unit_amount: 165.0,
        discount_rate: 0.0,
        account_code: "200".into(),
        tax_type: "OUTPUT2".into(),
        tracking_option_id: String::new(),
    }];
    let (_, _, _, rep_tot) = compute_lines(conn, &rep_lines, "Exclusive");
    conn.execute(
        "INSERT INTO repeating_invoices (id, invoice_type, contact_id, reference, period_unit, period_interval, next_scheduled_date, due_date_days, status, line_amount_types, currency_code, lines_json, total, updated_at)
         VALUES (?1, 'ACCREC', ?2, 'Monthly Retainer', 'MONTHLY', 1, ?3, 20, 'AUTHORISED', 'Exclusive', 'NZD', ?4, ?5, ?6)",
        params![Uuid::new_v4().to_string(), cid_map["Bayside Club"], days_ahead(14), serde_json::to_string(&rep_lines).unwrap(), rep_tot, ts],
    ).map_err(|e| e.to_string())?;

    // Direct Spend Money bank transaction (reconciled)
    let bt1_id = Uuid::new_v4().to_string();
    let bt1_lines = vec![DocumentLineInput {
        item_code: String::new(),
        description: "Fibre Broadband & Mobile Plan".into(),
        quantity: 1.0,
        unit_amount: 180.0,
        discount_rate: 0.0,
        account_code: "489".into(),
        tax_type: "INPUT2".into(),
        tracking_option_id: String::new(),
    }];
    let (bt1_comp, bt1_sub, bt1_tax, bt1_tot) = compute_lines(conn, &bt1_lines, "Exclusive");
    conn.execute(
        "INSERT INTO bank_transactions (id, transaction_type, bank_account_code, contact_id, date, reference, status, line_amount_types, currency_code, sub_total, total_tax, total, is_reconciled, lines_json, updated_at)
         VALUES (?1, 'SPEND', '090', ?2, ?3, 'SPARK-DD', 'AUTHORISED', 'Exclusive', 'NZD', ?4, ?5, ?6, 1, ?7, ?8)",
        params![bt1_id, cid_map["Spark Business NZ"], days_ago(22), bt1_sub, bt1_tax, bt1_tot, serde_json::to_string(&bt1_lines).unwrap(), ts],
    ).map_err(|e| e.to_string())?;
    post_bank_transaction_journal(conn, &bt1_id, "SPEND", "090", &days_ago(22), "SPARK-DD", "Spark Business NZ", &bt1_comp, bt1_tot, bt1_tax)?;

    // Bank Rules (so Bank Reconciliation auto-suggests!)
    conn.execute(
        "INSERT INTO bank_rules (id, name, rule_type, bank_account_code, match_field, match_operator, match_value, contact_id, account_code, tax_type, description_template, priority, created_at)
         VALUES (?1, 'Spark Fibre & Mobile', 'SPEND', '090', 'PAYEE', 'CONTAINS', 'Spark', ?2, '489', 'INPUT2', 'Monthly Telecommunications', 1, ?3)",
        params![Uuid::new_v4().to_string(), cid_map["Spark Business NZ"], ts],
    ).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO bank_rules (id, name, rule_type, bank_account_code, match_field, match_operator, match_value, contact_id, account_code, tax_type, description_template, priority, created_at)
         VALUES (?1, 'Bank Account Fees', 'SPEND', '090', 'DESCRIPTION', 'CONTAINS', 'Bank Fee', NULL, '404', 'NONE', 'Monthly Bank Service Fee', 2, ?2)",
        params![Uuid::new_v4().to_string(), ts],
    ).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO bank_rules (id, name, rule_type, bank_account_code, match_field, match_operator, match_value, contact_id, account_code, tax_type, description_template, priority, created_at)
         VALUES (?1, 'Interest Earned', 'RECEIVE', '091', 'DESCRIPTION', 'CONTAINS', 'Interest', NULL, '270', 'NONE', 'Monthly Savings Interest', 3, ?2)",
        params![Uuid::new_v4().to_string(), ts],
    ).map_err(|e| e.to_string())?;

    // Bank Statement Lines (Reconciled history + 7 Unreconciled lines ready for the Reconciliation Workbench!)
    let stmt_lines = [
        ("090", days_ago(95), 42500.0, "Opening Balance", "Initial Statement Balance", "OB-001", "RECONCILED", Some("MANUAL"), Some("OPENING")),
        ("090", days_ago(38), inv1_tot, "Ridgeway University", "Direct Credit INV-0041", "INV-0041", "RECONCILED", Some("PAYMENT"), Some(pay1_id.as_str())),
        ("090", days_ago(22), -bt1_tot, "Spark Business NZ", "Direct Debit Fibre", "SPARK-DD", "RECONCILED", Some("BANK_TRANSACTION"), Some(bt1_id.as_str())),
        ("090", days_ago(18), inv2_tot, "Bayside Club", "Payment INV-0042", "INV-0042", "RECONCILED", Some("PAYMENT"), Some(pay2_id.as_str())),
        ("090", days_ago(15), -bill1_tot, "Truxton Property Management", "Automatic Payment Rent", "RENT", "RECONCILED", Some("PAYMENT"), Some(pay_b1.as_str())),
        // Unreconciled lines for 090 (including exact matches for INV-0043, BILL-202, Spark rule, Bank Fee rule!)
        ("090", days_ago(3), inv3_tot, "City Limousines", "Direct Credit INV-0043", "INV-0043", "UNRECONCILED", None, None),
        ("090", days_ago(2), -bill2_tot, "Central Copiers", "Bill Payment BILL-202", "BILL-202", "UNRECONCILED", None, None),
        ("090", days_ago(2), -207.0, "Spark Business NZ", "Monthly Fibre Broadband", "SPARK-OCT", "UNRECONCILED", None, None),
        ("090", days_ago(1), -15.0, "BNZ Bank", "Monthly Account Bank Fee", "FEE-01", "UNRECONCILED", None, None),
        ("090", days_ago(1), -86.25, "Mojo Coffee Roasters", "Client lunch meeting", "EFTPOS", "UNRECONCILED", None, None),
        ("090", days_ago(1), inv4_tot, "Marine Systems", "Partial/Full INV-0044", "INV-0044", "UNRECONCILED", None, None),
        // Savings Account 091
        ("091", days_ago(95), 25000.0, "Opening Balance", "Initial Savings Balance", "OB-002", "RECONCILED", Some("MANUAL"), Some("OPENING")),
        ("091", days_ago(1), 94.50, "BNZ Savings", "Credit Interest Payment", "INT-11", "UNRECONCILED", None, None),
    ];

    for (bcode, dt, amt, payee, desc, refr, status, mtype, mid) in stmt_lines {
        conn.execute(
            "INSERT INTO bank_statement_lines (id, bank_account_code, date, amount, payee, description, reference, status, matched_entity_type, matched_entity_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![Uuid::new_v4().to_string(), bcode, dt, amt, payee, desc, refr, status, mtype, mid, ts],
        ).map_err(|e| e.to_string())?;
    }

    // Fixed Assets
    let assets_spec = [
        ("FA-0001", "MacBook Pro 16\" Fleet (x4)", "Computer Equipment", days_ago(240), 18500.0, 2000.0, "DIMINISHING_VALUE", 40.0, 3.0, "720", "721", 3500.0, "REGISTERED"),
        ("FA-0002", "Wellington Office Fitout & Desks", "Office Equipment", days_ago(300), 12000.0, 1000.0, "STRAIGHT_LINE", 16.0, 6.0, "710", "711", 2000.0, "REGISTERED"),
        ("FA-0003", "Sony Conference Camera System", "Office Equipment", days_ago(10), 2850.0, 0.0, "STRAIGHT_LINE", 25.0, 4.0, "710", "711", 0.0, "DRAFT"),
    ];
    for (num, name, atype, pdate, pprice, resid, meth, rate, life, aacc, adacc, accum, status) in assets_spec {
        let bv = round2(pprice - accum);
        conn.execute(
            "INSERT INTO fixed_assets (id, asset_number, name, asset_type, purchase_date, purchase_price, residual_value, depreciation_method, depreciation_rate, effective_life_years, asset_account_code, accum_dep_account_code, dep_expense_account_code, accumulated_depreciation, book_value, status, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, '416', ?13, ?14, ?15, ?16)",
            params![Uuid::new_v4().to_string(), num, name, atype, pdate, pprice, resid, meth, rate, life, aacc, adacc, accum, bv, status, ts],
        ).map_err(|e| e.to_string())?;
    }

    // Projects, Tasks, Time Entries & Expenses
    let proj1_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO projects (id, name, contact_id, status, estimate_amount, deadline, currency_code, total_invoiced, notes, updated_at)
         VALUES (?1, 'Campus Mobile Portal v2', ?2, 'INPROGRESS', 18500.0, ?3, 'NZD', 7400.0, 'Phase 2 mobile booking & SSO rollout', ?4)",
        params![proj1_id, cid_map["Ridgeway University"], days_ahead(45), ts],
    ).map_err(|e| e.to_string())?;

    let task1_id = Uuid::new_v4().to_string();
    let task2_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO project_tasks (id, project_id, name, charge_type, rate, estimated_minutes) VALUES (?1, ?2, 'Rust API Engineering', 'TIME', 185.0, 3600)",
        params![task1_id, proj1_id],
    ).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO project_tasks (id, project_id, name, charge_type, rate, estimated_minutes) VALUES (?1, ?2, 'UX Design & Prototyping', 'TIME', 150.0, 1200)",
        params![task2_id, proj1_id],
    ).map_err(|e| e.to_string())?;

    conn.execute(
        "INSERT INTO project_time_entries (id, project_id, task_id, user_name, date, duration_minutes, description, status)
         VALUES (?1, ?2, ?3, 'Aroha Patel', ?4, 390, 'Implemented OAuth2 token exchange & ledger queries', 'ACTIVE')",
        params![Uuid::new_v4().to_string(), proj1_id, task1_id, days_ago(3)],
    ).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO project_time_entries (id, project_id, task_id, user_name, date, duration_minutes, description, status)
         VALUES (?1, ?2, ?3, 'Mei-Ling Chen', ?4, 240, 'Interactive dashboard wireframes & XUI polish', 'ACTIVE')",
        params![Uuid::new_v4().to_string(), proj1_id, task2_id, days_ago(2)],
    ).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO project_expenses (id, project_id, description, date, cost_amount, charge_amount, status)
         VALUES (?1, ?2, 'Cloud Staging Cluster & SSL Certificates', ?3, 180.0, 225.0, 'ACTIVE')",
        params![Uuid::new_v4().to_string(), proj1_id, days_ago(4)],
    ).map_err(|e| e.to_string())?;

    // NZ Payroll Employees
    let emps = [
        ("Aroha", "Patel", "aroha@democompany.co.nz", "Lead Engineer", "M", "112-345-678", 118000.0, 56.73, 4.0, 3.0),
        ("Liam", "Henderson", "liam@democompany.co.nz", "Senior Accountant", "M", "118-992-441", 96000.0, 46.15, 3.0, 3.0),
        ("Mei-Ling", "Chen", "meiling@democompany.co.nz", "Product Designer", "M", "124-501-889", 92000.0, 44.23, 3.0, 3.0),
        ("Wiremu", "Tamati", "wiremu@democompany.co.nz", "Operations Coordinator", "M", "130-210-334", 74000.0, 35.58, 3.0, 3.0),
    ];
    let mut first_emp_id = String::new();
    for (i, (f, l, em, title, tc, ird, sal, hr, kse, ksr)) in emps.iter().enumerate() {
        let eid = Uuid::new_v4().to_string();
        if i == 0 { first_emp_id = eid.clone(); }
        conn.execute(
            "INSERT INTO employees (id, first_name, last_name, email, job_title, start_date, tax_code, ird_number, pay_frequency, salary_annual, hourly_rate, hours_per_week, kiwisaver_employee_rate, kiwisaver_employer_rate, annual_leave_balance_hours, sick_leave_balance_hours, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'FORTNIGHTLY', ?9, ?10, 40.0, ?11, ?12, 92.5, 40.0, ?13)",
            params![eid, f, l, em, title, days_ago(400), tc, ird, sal, hr, kse, ksr, ts],
        ).map_err(|e| e.to_string())?;
    }

    // One Posted Pay Run + One Draft Pay Run
    let pr1 = create_draft_pay_run(conn, "FORTNIGHTLY", &days_ago(28), &days_ago(15), &days_ago(14))?;
    post_pay_run(conn, &pr1, "090")?;
    let _pr2 = create_draft_pay_run(conn, "FORTNIGHTLY", &days_ago(14), &days_ago(1), &days_ahead(1))?;

    // Leave Request
    conn.execute(
        "INSERT INTO leave_requests (id, employee_id, leave_type, start_date, end_date, hours, status, description, created_at)
         VALUES (?1, ?2, 'Annual Leave', ?3, ?4, 16.0, 'PENDING', 'Long weekend trip to Queenstown', ?5)",
        params![Uuid::new_v4().to_string(), first_emp_id, days_ahead(14), days_ahead(15), ts],
    ).map_err(|e| e.to_string())?;

    // Expense Claim (Submitted & awaiting approval)
    conn.execute(
        "INSERT INTO expense_claims (id, claimant_name, date, due_date, description, account_code, tax_type, sub_total, total_tax, total, status, updated_at)
         VALUES (?1, 'Aroha Patel', ?2, ?3, 'Return flights WLG-AKL for client workshop', '493', 'INPUT2', 313.04, 46.96, 360.00, 'SUBMITTED', ?4)",
        params![Uuid::new_v4().to_string(), days_ago(3), days_ahead(10), ts],
    ).map_err(|e| e.to_string())?;

    // Budgets for Current Year
    let cur_year = Utc::now().date_naive().year();
    let budget_rows = [
        ("200", 14000.0),
        ("310", 2500.0),
        ("400", 850.0),
        ("469", 3200.0),
        ("477", 14500.0),
        ("489", 220.0),
    ];
    for (acode, monthly) in budget_rows {
        conn.execute(
            "INSERT INTO budgets (id, name, period_year, account_code, m1, m2, m3, m4, m5, m6, m7, m8, m9, m10, m11, m12)
             VALUES (?1, 'Overall Budget', ?2, ?3, ?4, ?4, ?4, ?4, ?4, ?4, ?4, ?4, ?4, ?4, ?4, ?4)",
            params![Uuid::new_v4().to_string(), cur_year, acode, monthly],
        ).map_err(|e| e.to_string())?;
    }

    // Folders for File Library
    conn.execute("INSERT INTO folders (id, name, is_inbox, created_at) VALUES (?1, 'Inbox', 1, ?2)", params![Uuid::new_v4().to_string(), ts]).map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO folders (id, name, is_inbox, created_at) VALUES (?1, 'Contracts & Leases', 0, ?2)", params![Uuid::new_v4().to_string(), ts]).map_err(|e| e.to_string())?;
    conn.execute("INSERT INTO folders (id, name, is_inbox, created_at) VALUES (?1, 'Receipts & Tax', 0, ?2)", params![Uuid::new_v4().to_string(), ts]).map_err(|e| e.to_string())?;

    record_history(conn, "ORGANISATION", &org_id, "SEEDED", "Demo Company (NZ) initialized with balanced opening ledger");
    Ok(())
}
