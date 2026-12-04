use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub files_dir: PathBuf,
}

impl AppState {
    pub fn new(db_path: &str, files_dir: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&files_dir).map_err(|e| format!("Failed creating files dir: {e}"))?;
        let conn = if db_path == ":memory:" {
            Connection::open_in_memory()
        } else {
            if let Some(parent) = PathBuf::from(db_path).parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("Failed creating db dir: {e}"))?;
                }
            }
            Connection::open(db_path)
        }
        .map_err(|e| format!("SQLite open error: {e}"))?;

        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
            .map_err(|e| format!("SQLite pragma error: {e}"))?;

        init_schema(&conn)?;
        Ok(Self {
            db: Arc::new(Mutex::new(conn)),
            files_dir,
        })
    }
}

pub fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS organisations (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            legal_name TEXT NOT NULL,
            short_code TEXT NOT NULL,
            country_code TEXT NOT NULL DEFAULT 'NZ',
            base_currency TEXT NOT NULL DEFAULT 'NZD',
            tax_number TEXT NOT NULL DEFAULT '',
            registration_number TEXT NOT NULL DEFAULT '',
            financial_year_end_day INTEGER NOT NULL DEFAULT 31,
            financial_year_end_month INTEGER NOT NULL DEFAULT 3,
            sales_tax_basis TEXT NOT NULL DEFAULT 'PAYMENTS',
            sales_tax_period TEXT NOT NULL DEFAULT 'TWOMONTHLY',
            line_amount_types TEXT NOT NULL DEFAULT 'Exclusive',
            lock_date TEXT,
            period_lock_date TEXT,
            address TEXT NOT NULL DEFAULT '',
            phone TEXT NOT NULL DEFAULT '',
            email TEXT NOT NULL DEFAULT '',
            website TEXT NOT NULL DEFAULT '',
            is_demo INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS accounts (
            id TEXT PRIMARY KEY,
            code TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            account_type TEXT NOT NULL, -- BANK, CURRENT, CURRLIAB, DEPRECIATN, DIRECTCOSTS, EQUITY, EXPENSE, FIXED, INVENTORY, LIABILITY, NONCURRENT, OTHERINCOME, OVERHEADS, PREPAYMENT, REVENUE, SALES, TERMLIAB, PAYGLIABILITY, SUPERANNUATIONEXPENSE, SUPERANNUATIONLIABILITY, WAGESEXPENSE
            account_class TEXT NOT NULL, -- ASSET, EQUITY, EXPENSE, LIABILITY, REVENUE
            status TEXT NOT NULL DEFAULT 'ACTIVE',
            description TEXT NOT NULL DEFAULT '',
            tax_type TEXT NOT NULL DEFAULT 'NONE',
            enable_payments INTEGER NOT NULL DEFAULT 0,
            show_in_expense_claims INTEGER NOT NULL DEFAULT 0,
            bank_account_number TEXT NOT NULL DEFAULT '',
            bank_account_type TEXT NOT NULL DEFAULT '',
            currency_code TEXT NOT NULL DEFAULT 'NZD',
            is_system INTEGER NOT NULL DEFAULT 0,
            watchlist INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tax_rates (
            tax_type TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            rate REAL NOT NULL,
            status TEXT NOT NULL DEFAULT 'ACTIVE',
            can_apply_to_assets INTEGER NOT NULL DEFAULT 1,
            can_apply_to_equity INTEGER NOT NULL DEFAULT 0,
            can_apply_to_expenses INTEGER NOT NULL DEFAULT 1,
            can_apply_to_liabilities INTEGER NOT NULL DEFAULT 1,
            can_apply_to_revenue INTEGER NOT NULL DEFAULT 1,
            report_tax_type TEXT NOT NULL DEFAULT 'NONE'
        );

        CREATE TABLE IF NOT EXISTS currencies (
            code TEXT PRIMARY KEY,
            description TEXT NOT NULL,
            rate_to_base REAL NOT NULL DEFAULT 1.0,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tracking_categories (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            status TEXT NOT NULL DEFAULT 'ACTIVE'
        );

        CREATE TABLE IF NOT EXISTS tracking_options (
            id TEXT PRIMARY KEY,
            category_id TEXT NOT NULL REFERENCES tracking_categories(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'ACTIVE'
        );

        CREATE TABLE IF NOT EXISTS branding_themes (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            logo_url TEXT NOT NULL DEFAULT '',
            terms TEXT NOT NULL DEFAULT '',
            is_default INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS contacts (
            id TEXT PRIMARY KEY,
            contact_number TEXT NOT NULL DEFAULT '',
            name TEXT NOT NULL,
            first_name TEXT NOT NULL DEFAULT '',
            last_name TEXT NOT NULL DEFAULT '',
            email TEXT NOT NULL DEFAULT '',
            phone TEXT NOT NULL DEFAULT '',
            mobile TEXT NOT NULL DEFAULT '',
            website TEXT NOT NULL DEFAULT '',
            tax_number TEXT NOT NULL DEFAULT '',
            bank_account_details TEXT NOT NULL DEFAULT '',
            address_line1 TEXT NOT NULL DEFAULT '',
            city TEXT NOT NULL DEFAULT '',
            region TEXT NOT NULL DEFAULT '',
            postal_code TEXT NOT NULL DEFAULT '',
            country TEXT NOT NULL DEFAULT 'New Zealand',
            is_customer INTEGER NOT NULL DEFAULT 0,
            is_supplier INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'ACTIVE',
            default_currency TEXT NOT NULL DEFAULT 'NZD',
            sales_default_account TEXT NOT NULL DEFAULT '200',
            purchases_default_account TEXT NOT NULL DEFAULT '400',
            payment_terms_days INTEGER NOT NULL DEFAULT 20,
            notes TEXT NOT NULL DEFAULT '',
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS contact_groups (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL UNIQUE,
            status TEXT NOT NULL DEFAULT 'ACTIVE'
        );

        CREATE TABLE IF NOT EXISTS contact_group_members (
            group_id TEXT NOT NULL REFERENCES contact_groups(id) ON DELETE CASCADE,
            contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
            PRIMARY KEY (group_id, contact_id)
        );

        CREATE TABLE IF NOT EXISTS items (
            id TEXT PRIMARY KEY,
            code TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            purchase_description TEXT NOT NULL DEFAULT '',
            is_sold INTEGER NOT NULL DEFAULT 1,
            is_purchased INTEGER NOT NULL DEFAULT 1,
            is_tracked INTEGER NOT NULL DEFAULT 0,
            sale_price REAL NOT NULL DEFAULT 0.0,
            sale_account_code TEXT NOT NULL DEFAULT '200',
            sale_tax_type TEXT NOT NULL DEFAULT 'OUTPUT2',
            purchase_price REAL NOT NULL DEFAULT 0.0,
            purchase_account_code TEXT NOT NULL DEFAULT '300',
            purchase_tax_type TEXT NOT NULL DEFAULT 'INPUT2',
            inventory_asset_account_code TEXT NOT NULL DEFAULT '630',
            cogs_account_code TEXT NOT NULL DEFAULT '310',
            qty_on_hand REAL NOT NULL DEFAULT 0.0,
            total_cost_pool REAL NOT NULL DEFAULT 0.0,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS invoices (
            id TEXT PRIMARY KEY,
            invoice_type TEXT NOT NULL, -- ACCREC (Sales Invoice) or ACCPAY (Purchase Bill)
            invoice_number TEXT NOT NULL,
            reference TEXT NOT NULL DEFAULT '',
            contact_id TEXT NOT NULL REFERENCES contacts(id),
            date TEXT NOT NULL,
            due_date TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, SUBMITTED, AUTHORISED, PAID, VOIDED, DELETED
            line_amount_types TEXT NOT NULL DEFAULT 'Exclusive', -- Exclusive, Inclusive, NoTax
            currency_code TEXT NOT NULL DEFAULT 'NZD',
            currency_rate REAL NOT NULL DEFAULT 1.0,
            sub_total REAL NOT NULL DEFAULT 0.0,
            total_tax REAL NOT NULL DEFAULT 0.0,
            total REAL NOT NULL DEFAULT 0.0,
            amount_paid REAL NOT NULL DEFAULT 0.0,
            amount_credited REAL NOT NULL DEFAULT 0.0,
            amount_due REAL NOT NULL DEFAULT 0.0,
            sent_to_contact INTEGER NOT NULL DEFAULT 0,
            branding_theme_id TEXT NOT NULL DEFAULT '',
            journal_id TEXT,
            notes TEXT NOT NULL DEFAULT '',
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS invoice_lines (
            id TEXT PRIMARY KEY,
            invoice_id TEXT NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
            sort_order INTEGER NOT NULL DEFAULT 0,
            item_code TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            quantity REAL NOT NULL DEFAULT 1.0,
            unit_amount REAL NOT NULL DEFAULT 0.0,
            discount_rate REAL NOT NULL DEFAULT 0.0,
            account_code TEXT NOT NULL DEFAULT '200',
            tax_type TEXT NOT NULL DEFAULT 'OUTPUT2',
            tax_amount REAL NOT NULL DEFAULT 0.0,
            line_amount REAL NOT NULL DEFAULT 0.0,
            tracking_option_id TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS repeating_invoices (
            id TEXT PRIMARY KEY,
            invoice_type TEXT NOT NULL DEFAULT 'ACCREC',
            contact_id TEXT NOT NULL REFERENCES contacts(id),
            reference TEXT NOT NULL DEFAULT '',
            period_unit TEXT NOT NULL DEFAULT 'MONTHLY', -- WEEKLY, MONTHLY
            period_interval INTEGER NOT NULL DEFAULT 1,
            next_scheduled_date TEXT NOT NULL,
            due_date_days INTEGER NOT NULL DEFAULT 20,
            end_date TEXT,
            status TEXT NOT NULL DEFAULT 'AUTHORISED', -- DRAFT, AUTHORISED, DELETED
            line_amount_types TEXT NOT NULL DEFAULT 'Exclusive',
            currency_code TEXT NOT NULL DEFAULT 'NZD',
            lines_json TEXT NOT NULL DEFAULT '[]',
            total REAL NOT NULL DEFAULT 0.0,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS credit_notes (
            id TEXT PRIMARY KEY,
            credit_note_type TEXT NOT NULL, -- ACCRECCREDIT or ACCPAYCREDIT
            credit_note_number TEXT NOT NULL,
            reference TEXT NOT NULL DEFAULT '',
            contact_id TEXT NOT NULL REFERENCES contacts(id),
            date TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, SUBMITTED, AUTHORISED, PAID, VOIDED
            line_amount_types TEXT NOT NULL DEFAULT 'Exclusive',
            currency_code TEXT NOT NULL DEFAULT 'NZD',
            currency_rate REAL NOT NULL DEFAULT 1.0,
            sub_total REAL NOT NULL DEFAULT 0.0,
            total_tax REAL NOT NULL DEFAULT 0.0,
            total REAL NOT NULL DEFAULT 0.0,
            remaining_credit REAL NOT NULL DEFAULT 0.0,
            journal_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS credit_note_lines (
            id TEXT PRIMARY KEY,
            credit_note_id TEXT NOT NULL REFERENCES credit_notes(id) ON DELETE CASCADE,
            sort_order INTEGER NOT NULL DEFAULT 0,
            item_code TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            quantity REAL NOT NULL DEFAULT 1.0,
            unit_amount REAL NOT NULL DEFAULT 0.0,
            account_code TEXT NOT NULL DEFAULT '200',
            tax_type TEXT NOT NULL DEFAULT 'OUTPUT2',
            tax_amount REAL NOT NULL DEFAULT 0.0,
            line_amount REAL NOT NULL DEFAULT 0.0
        );

        CREATE TABLE IF NOT EXISTS credit_allocations (
            id TEXT PRIMARY KEY,
            credit_note_id TEXT NOT NULL REFERENCES credit_notes(id) ON DELETE CASCADE,
            invoice_id TEXT NOT NULL REFERENCES invoices(id),
            amount REAL NOT NULL,
            date TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS quotes (
            id TEXT PRIMARY KEY,
            quote_number TEXT NOT NULL UNIQUE,
            reference TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL DEFAULT '',
            summary TEXT NOT NULL DEFAULT '',
            terms TEXT NOT NULL DEFAULT '',
            contact_id TEXT NOT NULL REFERENCES contacts(id),
            date TEXT NOT NULL,
            expiry_date TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, SENT, ACCEPTED, DECLINED, INVOICED, DELETED
            line_amount_types TEXT NOT NULL DEFAULT 'Exclusive',
            currency_code TEXT NOT NULL DEFAULT 'NZD',
            sub_total REAL NOT NULL DEFAULT 0.0,
            total_tax REAL NOT NULL DEFAULT 0.0,
            total REAL NOT NULL DEFAULT 0.0,
            lines_json TEXT NOT NULL DEFAULT '[]',
            converted_invoice_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS purchase_orders (
            id TEXT PRIMARY KEY,
            po_number TEXT NOT NULL UNIQUE,
            reference TEXT NOT NULL DEFAULT '',
            contact_id TEXT NOT NULL REFERENCES contacts(id),
            date TEXT NOT NULL,
            delivery_date TEXT NOT NULL DEFAULT '',
            delivery_address TEXT NOT NULL DEFAULT '',
            attention_to TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, SUBMITTED, AUTHORISED, BILLED, DELETED
            line_amount_types TEXT NOT NULL DEFAULT 'Exclusive',
            currency_code TEXT NOT NULL DEFAULT 'NZD',
            sub_total REAL NOT NULL DEFAULT 0.0,
            total_tax REAL NOT NULL DEFAULT 0.0,
            total REAL NOT NULL DEFAULT 0.0,
            lines_json TEXT NOT NULL DEFAULT '[]',
            converted_bill_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS payments (
            id TEXT PRIMARY KEY,
            invoice_id TEXT NOT NULL REFERENCES invoices(id),
            bank_account_code TEXT NOT NULL,
            date TEXT NOT NULL,
            amount REAL NOT NULL,
            currency_rate REAL NOT NULL DEFAULT 1.0,
            reference TEXT NOT NULL DEFAULT '',
            payment_type TEXT NOT NULL, -- ACCRECPAYMENT or ACCPAYPAYMENT
            status TEXT NOT NULL DEFAULT 'AUTHORISED', -- AUTHORISED, DELETED
            batch_payment_id TEXT,
            is_reconciled INTEGER NOT NULL DEFAULT 0,
            journal_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS batch_payments (
            id TEXT PRIMARY KEY,
            bank_account_code TEXT NOT NULL,
            date TEXT NOT NULL,
            reference TEXT NOT NULL DEFAULT '',
            particulars TEXT NOT NULL DEFAULT '',
            batch_type TEXT NOT NULL DEFAULT 'PAYBATCH', -- PAYBATCH or RECBATCH
            total_amount REAL NOT NULL DEFAULT 0.0,
            status TEXT NOT NULL DEFAULT 'AUTHORISED',
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS bank_transactions (
            id TEXT PRIMARY KEY,
            transaction_type TEXT NOT NULL, -- RECEIVE, SPEND, RECEIVE-OVERPAYMENT, SPEND-OVERPAYMENT, RECEIVE-PREPAYMENT, SPEND-PREPAYMENT
            bank_account_code TEXT NOT NULL,
            contact_id TEXT REFERENCES contacts(id),
            date TEXT NOT NULL,
            reference TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'AUTHORISED', -- AUTHORISED, DELETED
            line_amount_types TEXT NOT NULL DEFAULT 'Exclusive',
            currency_code TEXT NOT NULL DEFAULT 'NZD',
            sub_total REAL NOT NULL DEFAULT 0.0,
            total_tax REAL NOT NULL DEFAULT 0.0,
            total REAL NOT NULL DEFAULT 0.0,
            is_reconciled INTEGER NOT NULL DEFAULT 0,
            lines_json TEXT NOT NULL DEFAULT '[]',
            journal_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS bank_transfers (
            id TEXT PRIMARY KEY,
            from_bank_account_code TEXT NOT NULL,
            to_bank_account_code TEXT NOT NULL,
            date TEXT NOT NULL,
            amount REAL NOT NULL,
            reference TEXT NOT NULL DEFAULT '',
            is_reconciled INTEGER NOT NULL DEFAULT 0,
            journal_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS bank_statement_lines (
            id TEXT PRIMARY KEY,
            bank_account_code TEXT NOT NULL,
            date TEXT NOT NULL,
            amount REAL NOT NULL, -- positive = received/deposit, negative = spent/withdrawal
            payee TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            reference TEXT NOT NULL DEFAULT '',
            cheque_number TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'UNRECONCILED', -- UNRECONCILED, RECONCILED, DELETED
            matched_entity_type TEXT, -- PAYMENT, BANK_TRANSACTION, BANK_TRANSFER
            matched_entity_id TEXT,
            discussion_note TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS bank_rules (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            rule_type TEXT NOT NULL DEFAULT 'SPEND', -- SPEND or RECEIVE
            bank_account_code TEXT NOT NULL DEFAULT '', -- empty = all bank accounts
            match_field TEXT NOT NULL DEFAULT 'PAYEE', -- PAYEE, DESCRIPTION, REFERENCE, ANY
            match_operator TEXT NOT NULL DEFAULT 'CONTAINS', -- CONTAINS, EQUALS, STARTS_WITH
            match_value TEXT NOT NULL,
            contact_id TEXT REFERENCES contacts(id),
            account_code TEXT NOT NULL,
            tax_type TEXT NOT NULL DEFAULT 'INPUT2',
            description_template TEXT NOT NULL DEFAULT '',
            priority INTEGER NOT NULL DEFAULT 10,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS journals (
            id TEXT PRIMARY KEY,
            journal_number INTEGER NOT NULL,
            journal_date TEXT NOT NULL,
            source_type TEXT NOT NULL, -- ACCREC, ACCPAY, ACCRECPAYMENT, ACCPAYPAYMENT, ACCRECCREDIT, ACCPAYCREDIT, CASHREC, CASHPAID, TRANSFER, MANJOURNAL, EXPCLAIM, PAYRUN, DEPRECIATION, REVERSAL
            source_id TEXT NOT NULL DEFAULT '',
            reference TEXT NOT NULL DEFAULT '',
            narration TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS journal_lines (
            id TEXT PRIMARY KEY,
            journal_id TEXT NOT NULL REFERENCES journals(id) ON DELETE CASCADE,
            account_code TEXT NOT NULL,
            account_name TEXT NOT NULL,
            account_type TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            debit REAL NOT NULL DEFAULT 0.0,
            credit REAL NOT NULL DEFAULT 0.0,
            net_amount REAL NOT NULL DEFAULT 0.0, -- debit - credit
            gross_amount REAL NOT NULL DEFAULT 0.0,
            tax_amount REAL NOT NULL DEFAULT 0.0,
            tax_type TEXT NOT NULL DEFAULT 'NONE',
            tracking_option_id TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS manual_journals (
            id TEXT PRIMARY KEY,
            narration TEXT NOT NULL,
            date TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, POSTED, VOIDED
            line_amount_types TEXT NOT NULL DEFAULT 'NoTax',
            show_on_cash_basis INTEGER NOT NULL DEFAULT 1,
            auto_reverse_date TEXT,
            lines_json TEXT NOT NULL DEFAULT '[]',
            journal_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS expense_claims (
            id TEXT PRIMARY KEY,
            claimant_name TEXT NOT NULL,
            contact_id TEXT REFERENCES contacts(id),
            date TEXT NOT NULL,
            due_date TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL,
            account_code TEXT NOT NULL DEFAULT '429',
            tax_type TEXT NOT NULL DEFAULT 'INPUT2',
            sub_total REAL NOT NULL DEFAULT 0.0,
            total_tax REAL NOT NULL DEFAULT 0.0,
            total REAL NOT NULL DEFAULT 0.0,
            status TEXT NOT NULL DEFAULT 'SUBMITTED', -- SUBMITTED, AUTHORISED, PAID, DECLINED
            receipt_file_id TEXT,
            journal_id TEXT,
            payment_journal_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS fixed_assets (
            id TEXT PRIMARY KEY,
            asset_number TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            asset_type TEXT NOT NULL DEFAULT 'Office Equipment',
            purchase_date TEXT NOT NULL,
            purchase_price REAL NOT NULL,
            residual_value REAL NOT NULL DEFAULT 0.0,
            depreciation_method TEXT NOT NULL DEFAULT 'STRAIGHT_LINE', -- STRAIGHT_LINE, DIMINISHING_VALUE, NO_DEPRECIATION
            depreciation_rate REAL NOT NULL DEFAULT 20.0, -- annual %
            effective_life_years REAL NOT NULL DEFAULT 5.0,
            asset_account_code TEXT NOT NULL DEFAULT '710',
            accum_dep_account_code TEXT NOT NULL DEFAULT '711',
            dep_expense_account_code TEXT NOT NULL DEFAULT '416',
            accumulated_depreciation REAL NOT NULL DEFAULT 0.0,
            book_value REAL NOT NULL,
            last_depreciation_date TEXT,
            disposal_date TEXT,
            disposal_price REAL,
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, REGISTERED, DISPOSED
            serial_number TEXT NOT NULL DEFAULT '',
            warranty_expiry TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            contact_id TEXT REFERENCES contacts(id),
            status TEXT NOT NULL DEFAULT 'INPROGRESS', -- INPROGRESS, CLOSED, DRAFT
            estimate_amount REAL NOT NULL DEFAULT 0.0,
            deadline TEXT NOT NULL DEFAULT '',
            currency_code TEXT NOT NULL DEFAULT 'NZD',
            total_invoiced REAL NOT NULL DEFAULT 0.0,
            notes TEXT NOT NULL DEFAULT '',
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS project_tasks (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            charge_type TEXT NOT NULL DEFAULT 'TIME', -- TIME, FIXED, NON_CHARGEABLE
            rate REAL NOT NULL DEFAULT 120.0,
            estimated_minutes INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'ACTIVE'
        );

        CREATE TABLE IF NOT EXISTS project_time_entries (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            task_id TEXT NOT NULL REFERENCES project_tasks(id) ON DELETE CASCADE,
            user_name TEXT NOT NULL DEFAULT 'Demo User',
            date TEXT NOT NULL,
            duration_minutes INTEGER NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT 'ACTIVE', -- ACTIVE, INVOICED, LOCKED
            invoice_id TEXT
        );

        CREATE TABLE IF NOT EXISTS project_expenses (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            description TEXT NOT NULL,
            date TEXT NOT NULL,
            cost_amount REAL NOT NULL,
            charge_amount REAL NOT NULL,
            status TEXT NOT NULL DEFAULT 'ACTIVE', -- ACTIVE, INVOICED
            invoice_id TEXT
        );

        CREATE TABLE IF NOT EXISTS employees (
            id TEXT PRIMARY KEY,
            first_name TEXT NOT NULL,
            last_name TEXT NOT NULL,
            email TEXT NOT NULL DEFAULT '',
            phone TEXT NOT NULL DEFAULT '',
            job_title TEXT NOT NULL DEFAULT '',
            start_date TEXT NOT NULL,
            tax_code TEXT NOT NULL DEFAULT 'M', -- M, ME, S, SH, ST, SA
            ird_number TEXT NOT NULL DEFAULT '',
            bank_account TEXT NOT NULL DEFAULT '',
            pay_frequency TEXT NOT NULL DEFAULT 'FORTNIGHTLY', -- WEEKLY, FORTNIGHTLY, MONTHLY
            salary_annual REAL NOT NULL DEFAULT 0.0,
            hourly_rate REAL NOT NULL DEFAULT 0.0,
            hours_per_week REAL NOT NULL DEFAULT 40.0,
            kiwisaver_employee_rate REAL NOT NULL DEFAULT 3.0, -- 0, 3, 4, 6, 8, 10
            kiwisaver_employer_rate REAL NOT NULL DEFAULT 3.0,
            annual_leave_balance_hours REAL NOT NULL DEFAULT 80.0,
            sick_leave_balance_hours REAL NOT NULL DEFAULT 40.0,
            status TEXT NOT NULL DEFAULT 'ACTIVE', -- ACTIVE, TERMINATED
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS pay_runs (
            id TEXT PRIMARY KEY,
            pay_frequency TEXT NOT NULL DEFAULT 'FORTNIGHTLY',
            period_start TEXT NOT NULL,
            period_end TEXT NOT NULL,
            payment_date TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, POSTED
            total_gross REAL NOT NULL DEFAULT 0.0,
            total_paye REAL NOT NULL DEFAULT 0.0,
            total_kiwisaver_emp REAL NOT NULL DEFAULT 0.0,
            total_kiwisaver_er REAL NOT NULL DEFAULT 0.0,
            total_net REAL NOT NULL DEFAULT 0.0,
            journal_id TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS payslips (
            id TEXT PRIMARY KEY,
            pay_run_id TEXT NOT NULL REFERENCES pay_runs(id) ON DELETE CASCADE,
            employee_id TEXT NOT NULL REFERENCES employees(id),
            employee_name TEXT NOT NULL,
            ordinary_hours REAL NOT NULL DEFAULT 0.0,
            gross_earnings REAL NOT NULL DEFAULT 0.0,
            paye_tax REAL NOT NULL DEFAULT 0.0,
            acc_levy REAL NOT NULL DEFAULT 0.0,
            kiwisaver_employee REAL NOT NULL DEFAULT 0.0,
            kiwisaver_employer REAL NOT NULL DEFAULT 0.0,
            other_deductions REAL NOT NULL DEFAULT 0.0,
            reimbursements REAL NOT NULL DEFAULT 0.0,
            net_pay REAL NOT NULL DEFAULT 0.0,
            notes TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS leave_requests (
            id TEXT PRIMARY KEY,
            employee_id TEXT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
            leave_type TEXT NOT NULL DEFAULT 'Annual Leave', -- Annual Leave, Sick Leave, Bereavement, Unpaid
            start_date TEXT NOT NULL,
            end_date TEXT NOT NULL,
            hours REAL NOT NULL DEFAULT 8.0,
            status TEXT NOT NULL DEFAULT 'PENDING', -- PENDING, APPROVED, DECLINED
            description TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS timesheets (
            id TEXT PRIMARY KEY,
            employee_id TEXT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
            period_start TEXT NOT NULL,
            period_end TEXT NOT NULL,
            hours REAL NOT NULL DEFAULT 40.0,
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, APPROVED
            notes TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS gst_returns (
            id TEXT PRIMARY KEY,
            period_start TEXT NOT NULL,
            period_end TEXT NOT NULL,
            due_date TEXT NOT NULL,
            box5_total_sales REAL NOT NULL DEFAULT 0.0,
            box6_zero_rated REAL NOT NULL DEFAULT 0.0,
            box7_net_sales REAL NOT NULL DEFAULT 0.0,
            box8_gst_collected REAL NOT NULL DEFAULT 0.0,
            box11_total_purchases REAL NOT NULL DEFAULT 0.0,
            box13_gst_credit REAL NOT NULL DEFAULT 0.0,
            box15_net_gst REAL NOT NULL DEFAULT 0.0,
            status TEXT NOT NULL DEFAULT 'DRAFT', -- DRAFT, FILED
            filed_at TEXT
        );

        CREATE TABLE IF NOT EXISTS budgets (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            period_year INTEGER NOT NULL,
            account_code TEXT NOT NULL,
            m1 REAL NOT NULL DEFAULT 0.0,
            m2 REAL NOT NULL DEFAULT 0.0,
            m3 REAL NOT NULL DEFAULT 0.0,
            m4 REAL NOT NULL DEFAULT 0.0,
            m5 REAL NOT NULL DEFAULT 0.0,
            m6 REAL NOT NULL DEFAULT 0.0,
            m7 REAL NOT NULL DEFAULT 0.0,
            m8 REAL NOT NULL DEFAULT 0.0,
            m9 REAL NOT NULL DEFAULT 0.0,
            m10 REAL NOT NULL DEFAULT 0.0,
            m11 REAL NOT NULL DEFAULT 0.0,
            m12 REAL NOT NULL DEFAULT 0.0
        );

        CREATE TABLE IF NOT EXISTS folders (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            is_inbox INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS files (
            id TEXT PRIMARY KEY,
            folder_id TEXT NOT NULL REFERENCES folders(id),
            name TEXT NOT NULL,
            mime_type TEXT NOT NULL DEFAULT 'application/octet-stream',
            size_bytes INTEGER NOT NULL DEFAULT 0,
            storage_name TEXT NOT NULL,
            linked_entity_type TEXT NOT NULL DEFAULT '',
            linked_entity_id TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS webhooks (
            id TEXT PRIMARY KEY,
            url TEXT NOT NULL,
            event_category TEXT NOT NULL DEFAULT 'INVOICE', -- INVOICE, CONTACT, PAYMENT, BANK_TRANSACTION
            secret_key TEXT NOT NULL DEFAULT '',
            active INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS webhook_events (
            id TEXT PRIMARY KEY,
            webhook_id TEXT,
            event_category TEXT NOT NULL,
            event_type TEXT NOT NULL,
            resource_id TEXT NOT NULL,
            payload_json TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'RECORDED',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS history_records (
            id TEXT PRIMARY KEY,
            entity_type TEXT NOT NULL,
            entity_id TEXT NOT NULL,
            action TEXT NOT NULL,
            details TEXT NOT NULL,
            user_name TEXT NOT NULL DEFAULT 'Demo User',
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_journals_date ON journals(journal_date);
        CREATE INDEX IF NOT EXISTS idx_journal_lines_account ON journal_lines(account_code);
        CREATE INDEX IF NOT EXISTS idx_journal_lines_journal ON journal_lines(journal_id);
        CREATE INDEX IF NOT EXISTS idx_invoices_type_status ON invoices(invoice_type, status);
        CREATE INDEX IF NOT EXISTS idx_invoices_contact ON invoices(contact_id);
        CREATE INDEX IF NOT EXISTS idx_stmt_bank_status ON bank_statement_lines(bank_account_code, status);
        CREATE INDEX IF NOT EXISTS idx_history_entity ON history_records(entity_type, entity_id);
        "#,
    )
    .map_err(|e| format!("Schema init error: {e}"))
}
