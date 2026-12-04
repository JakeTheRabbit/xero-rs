use crate::db::AppState;
use crate::ledger::{
    PendingJournalLine, account_balance, compute_lines, emit_webhook_event, now_iso,
    post_credit_note_journal, post_invoice_journal, post_journal, post_payment_journal,
    record_history, reverse_journal, round2,
};
use crate::models::*;
use crate::seed::reset_and_seed;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::{Duration, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

pub fn api_err(code: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<Value>) {
    (code, Json(json!({ "error": msg.into() })))
}

// ==================== ORGANISATION ====================

pub async fn get_organisation(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let res = conn.query_row(
        "SELECT id, name, legal_name, short_code, country_code, base_currency, tax_number, registration_number,
                financial_year_end_day, financial_year_end_month, sales_tax_basis, sales_tax_period,
                line_amount_types, lock_date, period_lock_date, address, phone, email, website, is_demo, created_at
         FROM organisations LIMIT 1",
        [],
        |r| {
            Ok(Organisation {
                id: r.get(0)?,
                name: r.get(1)?,
                legal_name: r.get(2)?,
                short_code: r.get(3)?,
                country_code: r.get(4)?,
                base_currency: r.get(5)?,
                tax_number: r.get(6)?,
                registration_number: r.get(7)?,
                financial_year_end_day: r.get(8)?,
                financial_year_end_month: r.get(9)?,
                sales_tax_basis: r.get(10)?,
                sales_tax_period: r.get(11)?,
                line_amount_types: r.get(12)?,
                lock_date: r.get(13)?,
                period_lock_date: r.get(14)?,
                address: r.get(15)?,
                phone: r.get(16)?,
                email: r.get(17)?,
                website: r.get(18)?,
                is_demo: r.get::<_, i32>(19)? == 1,
                created_at: r.get(20)?,
            })
        },
    );
    match res {
        Ok(org) => (StatusCode::OK, Json(json!(org))),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct UpdateOrgInput {
    pub name: Option<String>,
    pub legal_name: Option<String>,
    pub tax_number: Option<String>,
    pub base_currency: Option<String>,
    pub sales_tax_basis: Option<String>,
    pub sales_tax_period: Option<String>,
    pub lock_date: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub website: Option<String>,
}

pub async fn update_organisation(
    State(state): State<AppState>,
    Json(body): Json<UpdateOrgInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let lock_val = body.lock_date.as_deref().and_then(|s| if s.trim().is_empty() { None } else { Some(s) });
    let res = conn.execute(
        "UPDATE organisations SET
            name = COALESCE(?1, name),
            legal_name = COALESCE(?2, legal_name),
            tax_number = COALESCE(?3, tax_number),
            base_currency = COALESCE(?4, base_currency),
            sales_tax_basis = COALESCE(?5, sales_tax_basis),
            sales_tax_period = COALESCE(?6, sales_tax_period),
            lock_date = ?7,
            address = COALESCE(?8, address),
            phone = COALESCE(?9, phone),
            email = COALESCE(?10, email),
            website = COALESCE(?11, website)",
        params![
            body.name,
            body.legal_name,
            body.tax_number,
            body.base_currency,
            body.sales_tax_basis,
            body.sales_tax_period,
            lock_val,
            body.address,
            body.phone,
            body.email,
            body.website
        ],
    );
    match res {
        Ok(_) => {
            record_history(&conn, "ORGANISATION", "ORG", "UPDATED", "Organisation settings updated");
            (StatusCode::OK, Json(json!({ "ok": true })))
        }
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn reset_demo_company(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match reset_and_seed(&conn) {
        Ok(_) => (StatusCode::OK, Json(json!({ "ok": true, "message": "Demo Company (NZ) reset to initial state" }))),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

// ==================== CHART OF ACCOUNTS ====================

pub fn list_accounts_inner(conn: &Connection) -> Result<Vec<Account>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.code, a.name, a.account_type, a.account_class, a.status, a.description,
                    a.tax_type, a.enable_payments, a.show_in_expense_claims, a.bank_account_number,
                    a.bank_account_type, a.currency_code, a.is_system, a.watchlist, a.updated_at,
                    COALESCE((SELECT SUM(jl.debit - jl.credit) FROM journal_lines jl WHERE jl.account_code = a.code), 0.0)
             FROM accounts a ORDER BY a.code",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let aclass: String = r.get(4)?;
            let raw_bal: f64 = r.get(16)?;
            let display_bal = if aclass == "LIABILITY" || aclass == "EQUITY" || aclass == "REVENUE" {
                round2(-raw_bal)
            } else {
                round2(raw_bal)
            };
            Ok(Account {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                account_type: r.get(3)?,
                account_class: aclass,
                status: r.get(5)?,
                description: r.get(6)?,
                tax_type: r.get(7)?,
                enable_payments: r.get::<_, i32>(8)? == 1,
                show_in_expense_claims: r.get::<_, i32>(9)? == 1,
                bank_account_number: r.get(10)?,
                bank_account_type: r.get(11)?,
                currency_code: r.get(12)?,
                is_system: r.get::<_, i32>(13)? == 1,
                watchlist: r.get::<_, i32>(14)? == 1,
                ytd_balance: display_bal,
                updated_at: r.get(15)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub async fn list_accounts(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match list_accounts_inner(&conn) {
        Ok(list) => (StatusCode::OK, Json(json!(list))),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct CreateAccountInput {
    pub code: String,
    pub name: String,
    pub account_type: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_none")]
    pub tax_type: String,
    #[serde(default)]
    pub enable_payments: bool,
    #[serde(default)]
    pub show_in_expense_claims: bool,
    #[serde(default)]
    pub bank_account_number: String,
    #[serde(default)]
    pub watchlist: bool,
}
fn default_none() -> String { "NONE".into() }

pub fn infer_account_class(account_type: &str) -> &'static str {
    match account_type {
        "BANK" | "CURRENT" | "FIXED" | "INVENTORY" | "NONCURRENT" | "PREPAYMENT" => "ASSET",
        "CURRLIAB" | "LIABILITY" | "TERMLIAB" | "PAYGLIABILITY" | "SUPERANNUATIONLIABILITY" => "LIABILITY",
        "EQUITY" => "EQUITY",
        "REVENUE" | "SALES" | "OTHERINCOME" => "REVENUE",
        _ => "EXPENSE",
    }
}

pub async fn create_account(
    State(state): State<AppState>,
    Json(body): Json<CreateAccountInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let aclass = infer_account_class(&body.account_type);
    let ts = now_iso();
    let res = conn.execute(
        "INSERT INTO accounts (id, code, name, account_type, account_class, description, tax_type, enable_payments, show_in_expense_claims, bank_account_number, watchlist, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            id,
            body.code.trim(),
            body.name.trim(),
            body.account_type,
            aclass,
            body.description,
            body.tax_type,
            body.enable_payments as i32,
            body.show_in_expense_claims as i32,
            body.bank_account_number,
            body.watchlist as i32,
            ts
        ],
    );
    match res {
        Ok(_) => {
            record_history(&conn, "ACCOUNT", &id, "CREATED", &format!("Account {} - {}", body.code, body.name));
            (StatusCode::CREATED, Json(json!({ "id": id, "code": body.code })))
        }
        Err(e) => api_err(StatusCode::BAD_REQUEST, format!("Cannot create account: {e}")),
    }
}

#[derive(Deserialize)]
pub struct ToggleWatchlistInput {
    pub watchlist: Option<bool>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub tax_type: Option<String>,
    pub status: Option<String>,
}

pub async fn update_account(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ToggleWatchlistInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let res = conn.execute(
        "UPDATE accounts SET
            name = COALESCE(?1, name),
            description = COALESCE(?2, description),
            tax_type = COALESCE(?3, tax_type),
            status = COALESCE(?4, status),
            watchlist = COALESCE(?5, watchlist),
            updated_at = ?6
         WHERE id = ?7 OR code = ?7",
        params![
            body.name,
            body.description,
            body.tax_type,
            body.status,
            body.watchlist.map(|b| b as i32),
            now_iso(),
            id
        ],
    );
    match res {
        Ok(0) => api_err(StatusCode::NOT_FOUND, "Account not found"),
        Ok(_) => (StatusCode::OK, Json(json!({ "ok": true }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

// ==================== TAX RATES, CURRENCIES, TRACKING, BRANDING ====================

pub async fn list_tax_rates(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT tax_type, name, rate, status, can_apply_to_assets, can_apply_to_equity, can_apply_to_expenses, can_apply_to_liabilities, can_apply_to_revenue, report_tax_type FROM tax_rates ORDER BY name")
        .unwrap();
    let list: Vec<TaxRate> = stmt
        .query_map([], |r| {
            Ok(TaxRate {
                tax_type: r.get(0)?,
                name: r.get(1)?,
                rate: r.get(2)?,
                status: r.get(3)?,
                can_apply_to_assets: r.get::<_, i32>(4)? == 1,
                can_apply_to_equity: r.get::<_, i32>(5)? == 1,
                can_apply_to_expenses: r.get::<_, i32>(6)? == 1,
                can_apply_to_liabilities: r.get::<_, i32>(7)? == 1,
                can_apply_to_revenue: r.get::<_, i32>(8)? == 1,
                report_tax_type: r.get(9)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateTaxRateInput {
    pub tax_type: String,
    pub name: String,
    pub rate: f64,
    #[serde(default = "default_none")]
    pub report_tax_type: String,
}

pub async fn create_tax_rate(
    State(state): State<AppState>,
    Json(body): Json<CreateTaxRateInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let rate_dec = if body.rate > 1.0 { body.rate / 100.0 } else { body.rate };
    match conn.execute(
        "INSERT OR REPLACE INTO tax_rates (tax_type, name, rate, report_tax_type) VALUES (?1, ?2, ?3, ?4)",
        params![body.tax_type.to_uppercase(), body.name, rate_dec, body.report_tax_type],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "ok": true }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn list_currencies(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT code, description, rate_to_base, updated_at FROM currencies ORDER BY code").unwrap();
    let list: Vec<Currency> = stmt
        .query_map([], |r| Ok(Currency { code: r.get(0)?, description: r.get(1)?, rate_to_base: r.get(2)?, updated_at: r.get(3)? }))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct UpsertCurrencyInput {
    pub code: String,
    pub description: String,
    pub rate_to_base: f64,
}

pub async fn upsert_currency(
    State(state): State<AppState>,
    Json(body): Json<UpsertCurrencyInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match conn.execute(
        "INSERT OR REPLACE INTO currencies (code, description, rate_to_base, updated_at) VALUES (?1, ?2, ?3, ?4)",
        params![body.code.to_uppercase(), body.description, body.rate_to_base, now_iso()],
    ) {
        Ok(_) => (StatusCode::OK, Json(json!({ "ok": true }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn list_tracking_categories(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, name, status FROM tracking_categories ORDER BY name").unwrap();
    let cats: Vec<(String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    let mut out = Vec::new();
    for (id, name, status) in cats {
        let mut ostmt = conn.prepare("SELECT id, category_id, name, status FROM tracking_options WHERE category_id = ?1 ORDER BY name").unwrap();
        let options: Vec<TrackingOption> = ostmt
            .query_map(params![id], |r| Ok(TrackingOption { id: r.get(0)?, category_id: r.get(1)?, name: r.get(2)?, status: r.get(3)? }))
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        out.push(TrackingCategory { id, name, status, options });
    }
    (StatusCode::OK, Json(json!(out)))
}

#[derive(Deserialize)]
pub struct NameInput {
    pub name: String,
}

pub async fn create_tracking_category(
    State(state): State<AppState>,
    Json(body): Json<NameInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute("INSERT INTO tracking_categories (id, name) VALUES (?1, ?2)", params![id, body.name]) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn create_tracking_option(
    State(state): State<AppState>,
    Path(cat_id): Path<String>,
    Json(body): Json<NameInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute("INSERT INTO tracking_options (id, category_id, name) VALUES (?1, ?2, ?3)", params![id, cat_id, body.name]) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn list_branding_themes(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, name, logo_url, terms, is_default FROM branding_themes").unwrap();
    let list: Vec<Value> = stmt
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "logo_url": r.get::<_, String>(2)?,
                "terms": r.get::<_, String>(3)?,
                "is_default": r.get::<_, i32>(4)? == 1,
            }))
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

// ==================== CONTACTS ====================

pub fn list_contacts_inner(conn: &Connection, filter: Option<&str>) -> Result<Vec<Contact>, String> {
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let where_clause = match filter {
        Some("customers") => "WHERE c.is_customer = 1",
        Some("suppliers") => "WHERE c.is_supplier = 1",
        Some("archived") => "WHERE c.status = 'ARCHIVED'",
        _ => "WHERE c.status = 'ACTIVE'",
    };
    let sql = format!(
        "SELECT c.id, c.contact_number, c.name, c.first_name, c.last_name, c.email, c.phone, c.mobile,
                c.website, c.tax_number, c.bank_account_details, c.address_line1, c.city, c.region,
                c.postal_code, c.country, c.is_customer, c.is_supplier, c.status, c.default_currency,
                c.sales_default_account, c.purchases_default_account, c.payment_terms_days, c.notes, c.updated_at,
                COALESCE((SELECT SUM(amount_due) FROM invoices WHERE contact_id = c.id AND invoice_type = 'ACCREC' AND status = 'AUTHORISED'), 0.0),
                COALESCE((SELECT SUM(amount_due) FROM invoices WHERE contact_id = c.id AND invoice_type = 'ACCREC' AND status = 'AUTHORISED' AND due_date < ?1), 0.0),
                COALESCE((SELECT SUM(amount_due) FROM invoices WHERE contact_id = c.id AND invoice_type = 'ACCPAY' AND status = 'AUTHORISED'), 0.0),
                COALESCE((SELECT SUM(amount_due) FROM invoices WHERE contact_id = c.id AND invoice_type = 'ACCPAY' AND status = 'AUTHORISED' AND due_date < ?1), 0.0)
         FROM contacts c {where_clause} ORDER BY c.name"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![today], |r| {
            Ok(Contact {
                id: r.get(0)?,
                contact_number: r.get(1)?,
                name: r.get(2)?,
                first_name: r.get(3)?,
                last_name: r.get(4)?,
                email: r.get(5)?,
                phone: r.get(6)?,
                mobile: r.get(7)?,
                website: r.get(8)?,
                tax_number: r.get(9)?,
                bank_account_details: r.get(10)?,
                address_line1: r.get(11)?,
                city: r.get(12)?,
                region: r.get(13)?,
                postal_code: r.get(14)?,
                country: r.get(15)?,
                is_customer: r.get::<_, i32>(16)? == 1,
                is_supplier: r.get::<_, i32>(17)? == 1,
                status: r.get(18)?,
                default_currency: r.get(19)?,
                sales_default_account: r.get(20)?,
                purchases_default_account: r.get(21)?,
                payment_terms_days: r.get(22)?,
                notes: r.get(23)?,
                updated_at: r.get(24)?,
                ar_outstanding: round2(r.get(25)?),
                ar_overdue: round2(r.get(26)?),
                ap_outstanding: round2(r.get(27)?),
                ap_overdue: round2(r.get(28)?),
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[derive(Deserialize)]
pub struct ContactQuery {
    pub filter: Option<String>,
}

pub async fn list_contacts(
    State(state): State<AppState>,
    Query(q): Query<ContactQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match list_contacts_inner(&conn, q.filter.as_deref()) {
        Ok(list) => (StatusCode::OK, Json(json!(list))),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct CreateContactInput {
    pub name: String,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub address_line1: String,
    #[serde(default)]
    pub city: String,
    #[serde(default = "default_country")]
    pub country: String,
    #[serde(default)]
    pub tax_number: String,
    #[serde(default)]
    pub bank_account_details: String,
    #[serde(default = "default_true")]
    pub is_customer: bool,
    #[serde(default)]
    pub is_supplier: bool,
    #[serde(default = "default_nzd")]
    pub default_currency: String,
    #[serde(default = "default_terms")]
    pub payment_terms_days: i32,
    #[serde(default)]
    pub notes: String,
}
fn default_country() -> String { "New Zealand".into() }
fn default_true() -> bool { true }
fn default_nzd() -> String { "NZD".into() }
fn default_terms() -> i32 { 20 }

pub async fn create_contact(
    State(state): State<AppState>,
    Json(body): Json<CreateContactInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM contacts", [], |r| r.get(0)).unwrap_or(0);
    let cnum = format!("CON-{:04}", count + 1);
    let ts = now_iso();
    match conn.execute(
        "INSERT INTO contacts (id, contact_number, name, first_name, last_name, email, phone, address_line1, city, country, tax_number, bank_account_details, is_customer, is_supplier, default_currency, payment_terms_days, notes, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            id, cnum, body.name.trim(), body.first_name, body.last_name, body.email, body.phone,
            body.address_line1, body.city, body.country, body.tax_number, body.bank_account_details,
            body.is_customer as i32, body.is_supplier as i32, body.default_currency,
            body.payment_terms_days, body.notes, ts
        ],
    ) {
        Ok(_) => {
            record_history(&conn, "CONTACT", &id, "CREATED", &format!("Contact created: {}", body.name));
            emit_webhook_event(&conn, "CONTACT", "CREATE", &id, json!({ "contact_id": id, "name": body.name }));
            (StatusCode::CREATED, Json(json!({ "id": id, "contact_number": cnum })))
        }
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn get_contact_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let contacts = match list_contacts_inner(&conn, None) {
        Ok(c) => c,
        Err(e) => return api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let Some(contact) = contacts.into_iter().find(|c| c.id == id) else {
        return api_err(StatusCode::NOT_FOUND, "Contact not found");
    };
    let invoices = list_invoices_inner(&conn, None, None, Some(&id)).unwrap_or_default();
    (StatusCode::OK, Json(json!({ "contact": contact, "invoices": invoices })))
}

pub async fn list_contact_groups(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT g.id, g.name, g.status, COUNT(m.contact_id) FROM contact_groups g LEFT JOIN contact_group_members m ON m.group_id = g.id GROUP BY g.id ORDER BY g.name")
        .unwrap();
    let list: Vec<Value> = stmt
        .query_map([], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "status": r.get::<_, String>(2)?, "member_count": r.get::<_, i64>(3)? })))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

pub async fn create_contact_group(
    State(state): State<AppState>,
    Json(body): Json<NameInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute("INSERT INTO contact_groups (id, name) VALUES (?1, ?2)", params![id, body.name]) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

// ==================== ITEMS / INVENTORY ====================

pub fn list_items_inner(conn: &Connection) -> Result<Vec<Item>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, code, name, description, purchase_description, is_sold, is_purchased, is_tracked,
                    sale_price, sale_account_code, sale_tax_type, purchase_price, purchase_account_code,
                    purchase_tax_type, inventory_asset_account_code, cogs_account_code, qty_on_hand, total_cost_pool, updated_at
             FROM items ORDER BY code",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Item {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                description: r.get(3)?,
                purchase_description: r.get(4)?,
                is_sold: r.get::<_, i32>(5)? == 1,
                is_purchased: r.get::<_, i32>(6)? == 1,
                is_tracked: r.get::<_, i32>(7)? == 1,
                sale_price: round2(r.get(8)?),
                sale_account_code: r.get(9)?,
                sale_tax_type: r.get(10)?,
                purchase_price: round2(r.get(11)?),
                purchase_account_code: r.get(12)?,
                purchase_tax_type: r.get(13)?,
                inventory_asset_account_code: r.get(14)?,
                cogs_account_code: r.get(15)?,
                qty_on_hand: round2(r.get(16)?),
                total_cost_pool: round2(r.get(17)?),
                updated_at: r.get(18)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub async fn list_items(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match list_items_inner(&conn) {
        Ok(list) => (StatusCode::OK, Json(json!(list))),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct CreateItemInput {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_tracked: bool,
    #[serde(default)]
    pub sale_price: f64,
    #[serde(default = "default_200")]
    pub sale_account_code: String,
    #[serde(default = "default_output2")]
    pub sale_tax_type: String,
    #[serde(default)]
    pub purchase_price: f64,
    #[serde(default = "default_300")]
    pub purchase_account_code: String,
    #[serde(default = "default_input2")]
    pub purchase_tax_type: String,
    #[serde(default)]
    pub qty_on_hand: f64,
}
fn default_200() -> String { "200".into() }
fn default_300() -> String { "300".into() }
fn default_output2() -> String { "OUTPUT2".into() }
fn default_input2() -> String { "INPUT2".into() }

pub async fn create_item(
    State(state): State<AppState>,
    Json(body): Json<CreateItemInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let cost_pool = round2(body.purchase_price * body.qty_on_hand);
    match conn.execute(
        "INSERT INTO items (id, code, name, description, purchase_description, is_tracked, sale_price, sale_account_code, sale_tax_type, purchase_price, purchase_account_code, purchase_tax_type, qty_on_hand, total_cost_pool, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id, body.code.trim(), body.name.trim(), body.description, body.is_tracked as i32,
            body.sale_price, body.sale_account_code, body.sale_tax_type,
            body.purchase_price, body.purchase_account_code, body.purchase_tax_type,
            body.qty_on_hand, cost_pool, now_iso()
        ],
    ) {
        Ok(_) => {
            record_history(&conn, "ITEM", &id, "CREATED", &format!("Item {} - {}", body.code, body.name));
            (StatusCode::CREATED, Json(json!({ "id": id })))
        }
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct AdjustInventoryInput {
    pub delta_qty: f64,
    pub unit_cost: f64,
    pub reason: String,
}

pub async fn adjust_inventory(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AdjustInventoryInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, f64, f64, String, String)> = conn
        .query_row(
            "SELECT code, qty_on_hand, total_cost_pool, inventory_asset_account_code, cogs_account_code FROM items WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .unwrap_or(None);
    let Some((code, qty, pool, inv_acc, cogs_acc)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Item not found");
    };
    let val = round2(body.delta_qty.abs() * body.unit_cost);
    let new_qty = round2(qty + body.delta_qty);
    let new_pool = round2((pool + body.delta_qty * body.unit_cost).max(0.0));
    let _ = conn.execute(
        "UPDATE items SET qty_on_hand = ?1, total_cost_pool = ?2, updated_at = ?3 WHERE id = ?4",
        params![new_qty, new_pool, now_iso(), id],
    );
    if val > 0.0 {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let lines = if body.delta_qty > 0.0 {
            vec![
                PendingJournalLine { account_code: inv_acc, description: format!("Stock increase {code}: {}", body.reason), debit: val, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
                PendingJournalLine { account_code: cogs_acc, description: format!("Stock adjustment offset {code}"), debit: 0.0, credit: val, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            ]
        } else {
            vec![
                PendingJournalLine { account_code: cogs_acc, description: format!("Stock write-down {code}: {}", body.reason), debit: val, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
                PendingJournalLine { account_code: inv_acc, description: format!("Inventory reduction {code}"), debit: 0.0, credit: val, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            ]
        };
        if let Err(e) = post_journal(&conn, &today, "MANJOURNAL", &id, &code, &format!("Inventory adjustment {code}"), &lines) {
            return api_err(StatusCode::BAD_REQUEST, e);
        }
    }
    (StatusCode::OK, Json(json!({ "ok": true, "qty_on_hand": new_qty })))
}

// ==================== INVOICES & BILLS ====================

pub fn load_invoice_lines(conn: &Connection, invoice_id: &str) -> Vec<InvoiceLine> {
    let mut stmt = conn
        .prepare(
            "SELECT id, invoice_id, sort_order, item_code, description, quantity, unit_amount, discount_rate,
                    account_code, tax_type, tax_amount, line_amount, tracking_option_id
             FROM invoice_lines WHERE invoice_id = ?1 ORDER BY sort_order",
        )
        .unwrap();
    stmt.query_map(params![invoice_id], |r| {
        Ok(InvoiceLine {
            id: r.get(0)?,
            invoice_id: r.get(1)?,
            sort_order: r.get(2)?,
            item_code: r.get(3)?,
            description: r.get(4)?,
            quantity: r.get(5)?,
            unit_amount: r.get(6)?,
            discount_rate: r.get(7)?,
            account_code: r.get(8)?,
            tax_type: r.get(9)?,
            tax_amount: r.get(10)?,
            line_amount: r.get(11)?,
            tracking_option_id: r.get(12)?,
        })
    })
    .unwrap()
    .filter_map(|r| r.ok())
    .collect()
}

pub fn list_invoices_inner(
    conn: &Connection,
    invoice_type: Option<&str>,
    status: Option<&str>,
    contact_id: Option<&str>,
) -> Result<Vec<Invoice>, String> {
    let mut sql = String::from(
        "SELECT i.id, i.invoice_type, i.invoice_number, i.reference, i.contact_id, c.name,
                i.date, i.due_date, i.status, i.line_amount_types, i.currency_code, i.currency_rate,
                i.sub_total, i.total_tax, i.total, i.amount_paid, i.amount_credited, i.amount_due,
                i.sent_to_contact, i.branding_theme_id, i.journal_id, i.notes, i.updated_at
         FROM invoices i JOIN contacts c ON c.id = i.contact_id WHERE 1=1",
    );
    if let Some(t) = invoice_type {
        sql.push_str(&format!(" AND i.invoice_type = '{}'", t.replace('\'', "")));
    }
    if let Some(s) = status {
        if s == "OVERDUE" {
            let today = Utc::now().format("%Y-%m-%d").to_string();
            sql.push_str(&format!(" AND i.status = 'AUTHORISED' AND i.due_date < '{today}' AND i.amount_due > 0.005"));
        } else if !s.is_empty() && s != "ALL" {
            sql.push_str(&format!(" AND i.status = '{}'", s.replace('\'', "")));
        }
    }
    if let Some(cid) = contact_id {
        sql.push_str(&format!(" AND i.contact_id = '{}'", cid.replace('\'', "")));
    }
    sql.push_str(" ORDER BY i.date DESC, i.invoice_number DESC");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let rows = stmt
        .query_map([], |r| {
            Ok(Invoice {
                id: r.get(0)?,
                invoice_type: r.get(1)?,
                invoice_number: r.get(2)?,
                reference: r.get(3)?,
                contact_id: r.get(4)?,
                contact_name: r.get(5)?,
                date: r.get(6)?,
                due_date: r.get(7)?,
                status: r.get(8)?,
                line_amount_types: r.get(9)?,
                currency_code: r.get(10)?,
                currency_rate: r.get(11)?,
                sub_total: round2(r.get(12)?),
                total_tax: round2(r.get(13)?),
                total: round2(r.get(14)?),
                amount_paid: round2(r.get(15)?),
                amount_credited: round2(r.get(16)?),
                amount_due: round2(r.get(17)?),
                sent_to_contact: r.get::<_, i32>(18)? == 1,
                branding_theme_id: r.get(19)?,
                journal_id: r.get(20)?,
                notes: r.get(21)?,
                lines: Vec::new(),
                updated_at: r.get(22)?,
            })
        })
        .map_err(|e| e.to_string())?;
    for r in rows {
        let mut inv = r.map_err(|e| e.to_string())?;
        inv.lines = load_invoice_lines(conn, &inv.id);
        out.push(inv);
    }
    Ok(out)
}

#[derive(Deserialize)]
pub struct InvoiceQuery {
    #[serde(rename = "type")]
    pub invoice_type: Option<String>,
    pub status: Option<String>,
    pub contact_id: Option<String>,
}

pub async fn list_invoices(
    State(state): State<AppState>,
    Query(q): Query<InvoiceQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match list_invoices_inner(
        &conn,
        q.invoice_type.as_deref(),
        q.status.as_deref(),
        q.contact_id.as_deref(),
    ) {
        Ok(list) => (StatusCode::OK, Json(json!(list))),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_invoice(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let list = list_invoices_inner(&conn, None, None, None).unwrap_or_default();
    match list.into_iter().find(|i| i.id == id) {
        Some(inv) => (StatusCode::OK, Json(json!(inv))),
        None => api_err(StatusCode::NOT_FOUND, "Invoice not found"),
    }
}

#[derive(Deserialize)]
pub struct CreateInvoiceInput {
    #[serde(default = "default_accrec")]
    pub invoice_type: String,
    #[serde(default)]
    pub invoice_number: String,
    #[serde(default)]
    pub reference: String,
    pub contact_id: String,
    pub date: String,
    pub due_date: String,
    #[serde(default = "default_draft")]
    pub status: String,
    #[serde(default = "default_excl")]
    pub line_amount_types: String,
    #[serde(default = "default_nzd")]
    pub currency_code: String,
    #[serde(default)]
    pub notes: String,
    pub lines: Vec<DocumentLineInput>,
}
fn default_accrec() -> String { "ACCREC".into() }
fn default_draft() -> String { "DRAFT".into() }
fn default_excl() -> String { "Exclusive".into() }

pub fn create_invoice_inner(conn: &Connection, body: CreateInvoiceInput) -> Result<Invoice, String> {
    if body.lines.is_empty() {
        return Err("At least one line item is required".into());
    }
    let id = Uuid::new_v4().to_string();
    let inv_num = if body.invoice_number.trim().is_empty() {
        let cnt: i64 = conn
            .query_row("SELECT COUNT(*) FROM invoices WHERE invoice_type = ?1", params![body.invoice_type], |r| r.get(0))
            .unwrap_or(0);
        if body.invoice_type == "ACCREC" {
            format!("INV-{:04}", cnt + 47)
        } else {
            format!("BILL-{:03}", cnt + 205)
        }
    } else {
        body.invoice_number.trim().to_string()
    };

    let currency_rate: f64 = conn
        .query_row("SELECT rate_to_base FROM currencies WHERE code = ?1", params![body.currency_code], |r| r.get(0))
        .optional()
        .unwrap_or(None)
        .unwrap_or(1.0);

    let (comp, sub, tax, tot) = compute_lines(conn, &body.lines, &body.line_amount_types);
    let amt_due = if body.status == "AUTHORISED" { tot } else { 0.0 };
    let ts = now_iso();

    conn.execute(
        "INSERT INTO invoices (id, invoice_type, invoice_number, reference, contact_id, date, due_date, status, line_amount_types, currency_code, currency_rate, sub_total, total_tax, total, amount_paid, amount_credited, amount_due, notes, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0.0, 0.0, ?15, ?16, ?17)",
        params![
            id, body.invoice_type, inv_num, body.reference, body.contact_id, body.date, body.due_date,
            body.status, body.line_amount_types, body.currency_code, currency_rate, sub, tax, tot,
            amt_due, body.notes, ts
        ],
    ).map_err(|e| e.to_string())?;

    for (idx, l) in comp.iter().enumerate() {
        conn.execute(
            "INSERT INTO invoice_lines (id, invoice_id, sort_order, item_code, description, quantity, unit_amount, discount_rate, account_code, tax_type, tax_amount, line_amount, tracking_option_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                Uuid::new_v4().to_string(), id, idx as i32, l.item_code, l.description,
                l.quantity, l.unit_amount, l.discount_rate, l.account_code, l.tax_type,
                l.tax_amount, l.line_amount, l.tracking_option_id
            ],
        ).map_err(|e| e.to_string())?;
    }

    if body.status == "AUTHORISED" {
        post_invoice_journal(conn, &id)?;
    }

    record_history(conn, "INVOICE", &id, "CREATED", &format!("{} {} ({}) Total: {:.2}", body.invoice_type, inv_num, body.status, tot));
    emit_webhook_event(conn, "INVOICE", "CREATE", &id, json!({ "invoice_id": id, "invoice_number": inv_num, "status": body.status, "total": tot }));

    let list = list_invoices_inner(conn, None, None, None)?;
    list.into_iter().find(|i| i.id == id).ok_or_else(|| "Created invoice not found".into())
}

pub async fn create_invoice(
    State(state): State<AppState>,
    Json(body): Json<CreateInvoiceInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match create_invoice_inner(&conn, body) {
        Ok(inv) => (StatusCode::CREATED, Json(json!(inv))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e),
    }
}

pub async fn authorise_invoice(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, f64, String)> = conn
        .query_row("SELECT status, total, invoice_number FROM invoices WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .unwrap_or(None);
    let Some((status, total, num)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Invoice not found");
    };
    if status != "DRAFT" && status != "SUBMITTED" {
        return api_err(StatusCode::BAD_REQUEST, format!("Invoice is already {status}"));
    }
    if let Err(e) = conn.execute(
        "UPDATE invoices SET status = 'AUTHORISED', amount_due = ?1, updated_at = ?2 WHERE id = ?3",
        params![total, now_iso(), id],
    ) {
        return api_err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    if let Err(e) = post_invoice_journal(&conn, &id) {
        return api_err(StatusCode::BAD_REQUEST, e);
    }
    record_history(&conn, "INVOICE", &id, "AUTHORISED", &format!("{num} approved & posted to GL"));
    emit_webhook_event(&conn, "INVOICE", "UPDATE", &id, json!({ "invoice_id": id, "status": "AUTHORISED" }));
    (StatusCode::OK, Json(json!({ "ok": true, "status": "AUTHORISED" })))
}

pub async fn void_invoice(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, Option<String>, f64, String)> = conn
        .query_row("SELECT status, journal_id, amount_paid, invoice_number FROM invoices WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()
        .unwrap_or(None);
    let Some((status, jid, paid, num)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Invoice not found");
    };
    if paid > 0.005 {
        return api_err(StatusCode::BAD_REQUEST, "Cannot void an invoice that has payments applied");
    }
    if status == "VOIDED" {
        return api_err(StatusCode::BAD_REQUEST, "Already voided");
    }
    if let Some(j) = jid {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        if let Err(e) = reverse_journal(&conn, &j, &today, &format!("Voided {num}")) {
            return api_err(StatusCode::BAD_REQUEST, e);
        }
    }
    let _ = conn.execute(
        "UPDATE invoices SET status = 'VOIDED', amount_due = 0.0, updated_at = ?1 WHERE id = ?2",
        params![now_iso(), id],
    );
    record_history(&conn, "INVOICE", &id, "VOIDED", &format!("{num} voided with GL reversal"));
    (StatusCode::OK, Json(json!({ "ok": true, "status": "VOIDED" })))
}

pub async fn mark_invoice_sent(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let _ = conn.execute("UPDATE invoices SET sent_to_contact = 1, updated_at = ?1 WHERE id = ?2", params![now_iso(), id]);
    record_history(&conn, "INVOICE", &id, "SENT", "Invoice marked as sent to contact");
    (StatusCode::OK, Json(json!({ "ok": true })))
}

// ==================== PAYMENTS & BATCH PAYMENTS ====================

pub async fn list_payments(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.invoice_id, i.invoice_number, c.name, p.bank_account_code, p.date, p.amount,
                    p.currency_rate, p.reference, p.payment_type, p.status, p.batch_payment_id, p.is_reconciled, p.journal_id, p.updated_at
             FROM payments p
             JOIN invoices i ON i.id = p.invoice_id
             JOIN contacts c ON c.id = i.contact_id
             ORDER BY p.date DESC",
        )
        .unwrap();
    let list: Vec<Payment> = stmt
        .query_map([], |r| {
            Ok(Payment {
                id: r.get(0)?,
                invoice_id: r.get(1)?,
                invoice_number: r.get(2)?,
                contact_name: r.get(3)?,
                bank_account_code: r.get(4)?,
                date: r.get(5)?,
                amount: round2(r.get(6)?),
                currency_rate: r.get(7)?,
                reference: r.get(8)?,
                payment_type: r.get(9)?,
                status: r.get(10)?,
                batch_payment_id: r.get(11)?,
                is_reconciled: r.get::<_, i32>(12)? == 1,
                journal_id: r.get(13)?,
                updated_at: r.get(14)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreatePaymentInput {
    pub invoice_id: String,
    #[serde(default = "default_090")]
    pub bank_account_code: String,
    pub date: String,
    pub amount: f64,
    #[serde(default)]
    pub reference: String,
}
fn default_090() -> String { "090".into() }

pub fn record_payment_inner(
    conn: &Connection,
    invoice_id: &str,
    bank_account_code: &str,
    date: &str,
    amount: f64,
    reference: &str,
    batch_id: Option<&str>,
    is_reconciled: bool,
) -> Result<String, String> {
    let (inv_type, inv_num, status, total, paid, credited, due, contact_name): (
        String, String, String, f64, f64, f64, f64, String
    ) = conn
        .query_row(
            "SELECT i.invoice_type, i.invoice_number, i.status, i.total, i.amount_paid, i.amount_credited, i.amount_due, c.name
             FROM invoices i JOIN contacts c ON c.id = i.contact_id WHERE i.id = ?1",
            params![invoice_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
        )
        .map_err(|_| "Invoice not found".to_string())?;

    if status != "AUTHORISED" {
        return Err(format!("Invoice {inv_num} must be AUTHORISED to record a payment (currently {status})"));
    }
    let amt = round2(amount);
    if amt <= 0.0 || amt > round2(due + 0.01) {
        return Err(format!("Payment amount {amt:.2} invalid (amount due is {due:.2})"));
    }

    let pay_id = Uuid::new_v4().to_string();
    let ptype = if inv_type == "ACCREC" { "ACCRECPAYMENT" } else { "ACCPAYPAYMENT" };
    let ts = now_iso();

    conn.execute(
        "INSERT INTO payments (id, invoice_id, bank_account_code, date, amount, reference, payment_type, status, batch_payment_id, is_reconciled, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'AUTHORISED', ?8, ?9, ?10)",
        params![pay_id, invoice_id, bank_account_code, date, amt, reference, ptype, batch_id, is_reconciled as i32, ts],
    ).map_err(|e| e.to_string())?;

    post_payment_journal(conn, &pay_id, &inv_type, &inv_num, bank_account_code, date, amt, &contact_name)?;

    let new_paid = round2(paid + amt);
    let new_due = round2((total - new_paid - credited).max(0.0));
    let new_status = if new_due < 0.01 { "PAID" } else { "AUTHORISED" };

    conn.execute(
        "UPDATE invoices SET amount_paid = ?1, amount_due = ?2, status = ?3, updated_at = ?4 WHERE id = ?5",
        params![new_paid, new_due, new_status, ts, invoice_id],
    ).map_err(|e| e.to_string())?;

    record_history(conn, "PAYMENT", &pay_id, "CREATED", &format!("Payment {amt:.2} applied to {inv_num} ({new_status})"));
    emit_webhook_event(conn, "PAYMENT", "CREATE", &pay_id, json!({ "payment_id": pay_id, "invoice_id": invoice_id, "amount": amt }));
    Ok(pay_id)
}

pub async fn create_payment(
    State(state): State<AppState>,
    Json(body): Json<CreatePaymentInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match record_payment_inner(&conn, &body.invoice_id, &body.bank_account_code, &body.date, body.amount, &body.reference, None, false) {
        Ok(pid) => (StatusCode::CREATED, Json(json!({ "id": pid }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize)]
pub struct BatchPaymentItem {
    pub invoice_id: String,
    pub amount: f64,
}

#[derive(Deserialize)]
pub struct CreateBatchPaymentInput {
    #[serde(default = "default_090")]
    pub bank_account_code: String,
    pub date: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default = "default_paybatch")]
    pub batch_type: String,
    pub items: Vec<BatchPaymentItem>,
}
fn default_paybatch() -> String { "PAYBATCH".into() }

pub async fn create_batch_payment(
    State(state): State<AppState>,
    Json(body): Json<CreateBatchPaymentInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    if body.items.is_empty() {
        return api_err(StatusCode::BAD_REQUEST, "Batch payment requires at least one invoice");
    }
    let batch_id = Uuid::new_v4().to_string();
    let total: f64 = body.items.iter().map(|i| round2(i.amount)).sum();
    let _ = conn.execute(
        "INSERT INTO batch_payments (id, bank_account_code, date, reference, batch_type, total_amount, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![batch_id, body.bank_account_code, body.date, body.reference, body.batch_type, round2(total), now_iso()],
    );
    let mut payment_ids = Vec::new();
    for item in &body.items {
        match record_payment_inner(&conn, &item.invoice_id, &body.bank_account_code, &body.date, item.amount, &body.reference, Some(&batch_id), false) {
            Ok(pid) => payment_ids.push(pid),
            Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
        }
    }
    (StatusCode::CREATED, Json(json!({ "id": batch_id, "payment_ids": payment_ids, "total_amount": round2(total) })))
}

// ==================== CREDIT NOTES ====================

pub async fn list_credit_notes(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT cn.id, cn.credit_note_type, cn.credit_note_number, cn.reference, cn.contact_id, c.name,
                    cn.date, cn.status, cn.line_amount_types, cn.currency_code, cn.currency_rate,
                    cn.sub_total, cn.total_tax, cn.total, cn.remaining_credit, cn.journal_id, cn.updated_at
             FROM credit_notes cn JOIN contacts c ON c.id = cn.contact_id ORDER BY cn.date DESC",
        )
        .unwrap();
    let list: Vec<CreditNote> = stmt
        .query_map([], |r| {
            Ok(CreditNote {
                id: r.get(0)?,
                credit_note_type: r.get(1)?,
                credit_note_number: r.get(2)?,
                reference: r.get(3)?,
                contact_id: r.get(4)?,
                contact_name: r.get(5)?,
                date: r.get(6)?,
                status: r.get(7)?,
                line_amount_types: r.get(8)?,
                currency_code: r.get(9)?,
                currency_rate: r.get(10)?,
                sub_total: round2(r.get(11)?),
                total_tax: round2(r.get(12)?),
                total: round2(r.get(13)?),
                remaining_credit: round2(r.get(14)?),
                journal_id: r.get(15)?,
                lines: Vec::new(),
                updated_at: r.get(16)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateCreditNoteInput {
    #[serde(default = "default_cn_type")]
    pub credit_note_type: String,
    pub contact_id: String,
    pub date: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default = "default_excl")]
    pub line_amount_types: String,
    pub lines: Vec<DocumentLineInput>,
}
fn default_cn_type() -> String { "ACCRECCREDIT".into() }

pub async fn create_credit_note(
    State(state): State<AppState>,
    Json(body): Json<CreateCreditNoteInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let cnt: i64 = conn.query_row("SELECT COUNT(*) FROM credit_notes", [], |r| r.get(0)).unwrap_or(0);
    let num = format!("CN-{:04}", cnt + 1);
    let cname: String = conn.query_row("SELECT name FROM contacts WHERE id = ?1", params![body.contact_id], |r| r.get(0)).unwrap_or_else(|_| "Contact".into());
    let (comp, sub, tax, tot) = compute_lines(&conn, &body.lines, &body.line_amount_types);
    let ts = now_iso();
    if let Err(e) = conn.execute(
        "INSERT INTO credit_notes (id, credit_note_type, credit_note_number, reference, contact_id, date, status, line_amount_types, sub_total, total_tax, total, remaining_credit, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'AUTHORISED', ?7, ?8, ?9, ?10, ?10, ?11)",
        params![id, body.credit_note_type, num, body.reference, body.contact_id, body.date, body.line_amount_types, sub, tax, tot, ts],
    ) {
        return api_err(StatusCode::BAD_REQUEST, e.to_string());
    }
    for (i, l) in comp.iter().enumerate() {
        let _ = conn.execute(
            "INSERT INTO credit_note_lines (id, credit_note_id, sort_order, item_code, description, quantity, unit_amount, account_code, tax_type, tax_amount, line_amount)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![Uuid::new_v4().to_string(), id, i as i32, l.item_code, l.description, l.quantity, l.unit_amount, l.account_code, l.tax_type, l.tax_amount, l.line_amount],
        );
    }
    if let Err(e) = post_credit_note_journal(&conn, &id, &body.credit_note_type, &num, &body.date, &cname, &comp, tot, tax) {
        return api_err(StatusCode::BAD_REQUEST, e);
    }
    record_history(&conn, "CREDIT_NOTE", &id, "CREATED", &format!("Credit Note {num} authorised for {tot:.2}"));
    (StatusCode::CREATED, Json(json!({ "id": id, "credit_note_number": num, "total": tot })))
}

#[derive(Deserialize)]
pub struct AllocateCreditInput {
    pub invoice_id: String,
    pub amount: f64,
    pub date: String,
}

pub async fn allocate_credit_note(
    State(state): State<AppState>,
    Path(cn_id): Path<String>,
    Json(body): Json<AllocateCreditInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let rem: f64 = match conn.query_row("SELECT remaining_credit FROM credit_notes WHERE id = ?1", params![cn_id], |r| r.get(0)) {
        Ok(v) => v,
        Err(_) => return api_err(StatusCode::NOT_FOUND, "Credit note not found"),
    };
    let (inv_tot, inv_paid, inv_cred, inv_due): (f64, f64, f64, f64) = match conn.query_row(
        "SELECT total, amount_paid, amount_credited, amount_due FROM invoices WHERE id = ?1",
        params![body.invoice_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ) {
        Ok(v) => v,
        Err(_) => return api_err(StatusCode::NOT_FOUND, "Invoice not found"),
    };
    let amt = round2(body.amount);
    if amt <= 0.0 || amt > round2(rem + 0.01) || amt > round2(inv_due + 0.01) {
        return api_err(StatusCode::BAD_REQUEST, "Allocation amount exceeds remaining credit or invoice due");
    }
    let _ = conn.execute(
        "INSERT INTO credit_allocations (id, credit_note_id, invoice_id, amount, date) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![Uuid::new_v4().to_string(), cn_id, body.invoice_id, amt, body.date],
    );
    let new_rem = round2((rem - amt).max(0.0));
    let cn_status = if new_rem < 0.01 { "PAID" } else { "AUTHORISED" };
    let _ = conn.execute("UPDATE credit_notes SET remaining_credit = ?1, status = ?2 WHERE id = ?3", params![new_rem, cn_status, cn_id]);

    let new_cred = round2(inv_cred + amt);
    let new_due = round2((inv_tot - inv_paid - new_cred).max(0.0));
    let inv_status = if new_due < 0.01 { "PAID" } else { "AUTHORISED" };
    let _ = conn.execute(
        "UPDATE invoices SET amount_credited = ?1, amount_due = ?2, status = ?3 WHERE id = ?4",
        params![new_cred, new_due, inv_status, body.invoice_id],
    );
    (StatusCode::OK, Json(json!({ "ok": true, "remaining_credit": new_rem, "invoice_amount_due": new_due })))
}

// ==================== QUOTES ====================

pub async fn list_quotes(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT q.id, q.quote_number, q.reference, q.title, q.summary, q.terms, q.contact_id, c.name,
                    q.date, q.expiry_date, q.status, q.line_amount_types, q.currency_code, q.sub_total,
                    q.total_tax, q.total, q.lines_json, q.converted_invoice_id, q.updated_at
             FROM quotes q JOIN contacts c ON c.id = q.contact_id ORDER BY q.date DESC",
        )
        .unwrap();
    let list: Vec<Quote> = stmt
        .query_map([], |r| {
            let ljson: String = r.get(16)?;
            let lines: Vec<DocumentLineInput> = serde_json::from_str(&ljson).unwrap_or_default();
            Ok(Quote {
                id: r.get(0)?,
                quote_number: r.get(1)?,
                reference: r.get(2)?,
                title: r.get(3)?,
                summary: r.get(4)?,
                terms: r.get(5)?,
                contact_id: r.get(6)?,
                contact_name: r.get(7)?,
                date: r.get(8)?,
                expiry_date: r.get(9)?,
                status: r.get(10)?,
                line_amount_types: r.get(11)?,
                currency_code: r.get(12)?,
                sub_total: round2(r.get(13)?),
                total_tax: round2(r.get(14)?),
                total: round2(r.get(15)?),
                lines,
                converted_invoice_id: r.get(17)?,
                updated_at: r.get(18)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateQuoteInput {
    pub contact_id: String,
    pub date: String,
    pub expiry_date: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub terms: String,
    #[serde(default = "default_draft")]
    pub status: String,
    #[serde(default = "default_excl")]
    pub line_amount_types: String,
    pub lines: Vec<DocumentLineInput>,
}

pub async fn create_quote(
    State(state): State<AppState>,
    Json(body): Json<CreateQuoteInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let cnt: i64 = conn.query_row("SELECT COUNT(*) FROM quotes", [], |r| r.get(0)).unwrap_or(0);
    let qnum = format!("QU-{:04}", cnt + 13);
    let (_, sub, tax, tot) = compute_lines(&conn, &body.lines, &body.line_amount_types);
    match conn.execute(
        "INSERT INTO quotes (id, quote_number, reference, title, summary, terms, contact_id, date, expiry_date, status, line_amount_types, sub_total, total_tax, total, lines_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            id, qnum, body.reference, body.title, body.summary, body.terms, body.contact_id,
            body.date, body.expiry_date, body.status, body.line_amount_types, sub, tax, tot,
            serde_json::to_string(&body.lines).unwrap_or_else(|_| "[]".into()), now_iso()
        ],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id, "quote_number": qnum, "total": tot }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct StatusInput {
    pub status: String,
}

pub async fn update_quote_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<StatusInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let _ = conn.execute("UPDATE quotes SET status = ?1, updated_at = ?2 WHERE id = ?3", params![body.status, now_iso(), id]);
    (StatusCode::OK, Json(json!({ "ok": true, "status": body.status })))
}

pub async fn convert_quote_to_invoice(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, String, String, String, String)> = conn
        .query_row(
            "SELECT contact_id, reference, line_amount_types, currency_code, lines_json FROM quotes WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .unwrap_or(None);
    let Some((cid, refr, lat, curr, ljson)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Quote not found");
    };
    let lines: Vec<DocumentLineInput> = serde_json::from_str(&ljson).unwrap_or_default();
    let today = Utc::now().date_naive();
    let inv = match create_invoice_inner(
        &conn,
        CreateInvoiceInput {
            invoice_type: "ACCREC".into(),
            invoice_number: String::new(),
            reference: refr,
            contact_id: cid,
            date: today.format("%Y-%m-%d").to_string(),
            due_date: (today + Duration::days(20)).format("%Y-%m-%d").to_string(),
            status: "DRAFT".into(),
            line_amount_types: lat,
            currency_code: curr,
            notes: "Converted from Quote".into(),
            lines,
        },
    ) {
        Ok(i) => i,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };
    let _ = conn.execute(
        "UPDATE quotes SET status = 'INVOICED', converted_invoice_id = ?1, updated_at = ?2 WHERE id = ?3",
        params![inv.id, now_iso(), id],
    );
    (StatusCode::CREATED, Json(json!(inv)))
}

// ==================== PURCHASE ORDERS ====================

pub async fn list_purchase_orders(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.po_number, p.reference, p.contact_id, c.name, p.date, p.delivery_date,
                    p.delivery_address, p.attention_to, p.status, p.line_amount_types, p.currency_code,
                    p.sub_total, p.total_tax, p.total, p.lines_json, p.converted_bill_id, p.updated_at
             FROM purchase_orders p JOIN contacts c ON c.id = p.contact_id ORDER BY p.date DESC",
        )
        .unwrap();
    let list: Vec<PurchaseOrder> = stmt
        .query_map([], |r| {
            let ljson: String = r.get(15)?;
            let lines: Vec<DocumentLineInput> = serde_json::from_str(&ljson).unwrap_or_default();
            Ok(PurchaseOrder {
                id: r.get(0)?,
                po_number: r.get(1)?,
                reference: r.get(2)?,
                contact_id: r.get(3)?,
                contact_name: r.get(4)?,
                date: r.get(5)?,
                delivery_date: r.get(6)?,
                delivery_address: r.get(7)?,
                attention_to: r.get(8)?,
                status: r.get(9)?,
                line_amount_types: r.get(10)?,
                currency_code: r.get(11)?,
                sub_total: round2(r.get(12)?),
                total_tax: round2(r.get(13)?),
                total: round2(r.get(14)?),
                lines,
                converted_bill_id: r.get(16)?,
                updated_at: r.get(17)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreatePOInput {
    pub contact_id: String,
    pub date: String,
    #[serde(default)]
    pub delivery_date: String,
    #[serde(default)]
    pub delivery_address: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default = "default_draft")]
    pub status: String,
    #[serde(default = "default_excl")]
    pub line_amount_types: String,
    pub lines: Vec<DocumentLineInput>,
}

pub async fn create_purchase_order(
    State(state): State<AppState>,
    Json(body): Json<CreatePOInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let cnt: i64 = conn.query_row("SELECT COUNT(*) FROM purchase_orders", [], |r| r.get(0)).unwrap_or(0);
    let pnum = format!("PO-{:04}", cnt + 9);
    let (_, sub, tax, tot) = compute_lines(&conn, &body.lines, &body.line_amount_types);
    match conn.execute(
        "INSERT INTO purchase_orders (id, po_number, reference, contact_id, date, delivery_date, delivery_address, status, line_amount_types, sub_total, total_tax, total, lines_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id, pnum, body.reference, body.contact_id, body.date, body.delivery_date, body.delivery_address,
            body.status, body.line_amount_types, sub, tax, tot,
            serde_json::to_string(&body.lines).unwrap_or_else(|_| "[]".into()), now_iso()
        ],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id, "po_number": pnum, "total": tot }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn convert_po_to_bill(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, String, String, String, String)> = conn
        .query_row(
            "SELECT contact_id, reference, line_amount_types, currency_code, lines_json FROM purchase_orders WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .unwrap_or(None);
    let Some((cid, refr, lat, curr, ljson)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Purchase order not found");
    };
    let lines: Vec<DocumentLineInput> = serde_json::from_str(&ljson).unwrap_or_default();
    let today = Utc::now().date_naive();
    let bill = match create_invoice_inner(
        &conn,
        CreateInvoiceInput {
            invoice_type: "ACCPAY".into(),
            invoice_number: String::new(),
            reference: refr,
            contact_id: cid,
            date: today.format("%Y-%m-%d").to_string(),
            due_date: (today + Duration::days(20)).format("%Y-%m-%d").to_string(),
            status: "DRAFT".into(),
            line_amount_types: lat,
            currency_code: curr,
            notes: "Converted from Purchase Order".into(),
            lines,
        },
    ) {
        Ok(b) => b,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };
    let _ = conn.execute(
        "UPDATE purchase_orders SET status = 'BILLED', converted_bill_id = ?1, updated_at = ?2 WHERE id = ?3",
        params![bill.id, now_iso(), id],
    );
    (StatusCode::CREATED, Json(json!(bill)))
}

// ==================== REPEATING INVOICES ====================

pub async fn list_repeating_invoices(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.invoice_type, r.contact_id, c.name, r.reference, r.period_unit, r.period_interval,
                    r.next_scheduled_date, r.due_date_days, r.end_date, r.status, r.line_amount_types,
                    r.currency_code, r.lines_json, r.total, r.updated_at
             FROM repeating_invoices r JOIN contacts c ON c.id = r.contact_id ORDER BY r.next_scheduled_date",
        )
        .unwrap();
    let list: Vec<RepeatingInvoice> = stmt
        .query_map([], |r| {
            let ljson: String = r.get(13)?;
            Ok(RepeatingInvoice {
                id: r.get(0)?,
                invoice_type: r.get(1)?,
                contact_id: r.get(2)?,
                contact_name: r.get(3)?,
                reference: r.get(4)?,
                period_unit: r.get(5)?,
                period_interval: r.get(6)?,
                next_scheduled_date: r.get(7)?,
                due_date_days: r.get(8)?,
                end_date: r.get(9)?,
                status: r.get(10)?,
                line_amount_types: r.get(11)?,
                currency_code: r.get(12)?,
                lines: serde_json::from_str(&ljson).unwrap_or_default(),
                total: round2(r.get(14)?),
                updated_at: r.get(15)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateRepeatingInput {
    #[serde(default = "default_accrec")]
    pub invoice_type: String,
    pub contact_id: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default = "default_monthly")]
    pub period_unit: String,
    #[serde(default = "default_i1")]
    pub period_interval: i32,
    pub next_scheduled_date: String,
    #[serde(default = "default_terms")]
    pub due_date_days: i32,
    pub lines: Vec<DocumentLineInput>,
}
fn default_monthly() -> String { "MONTHLY".into() }
fn default_i1() -> i32 { 1 }

pub async fn create_repeating_invoice(
    State(state): State<AppState>,
    Json(body): Json<CreateRepeatingInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let (_, _, _, tot) = compute_lines(&conn, &body.lines, "Exclusive");
    match conn.execute(
        "INSERT INTO repeating_invoices (id, invoice_type, contact_id, reference, period_unit, period_interval, next_scheduled_date, due_date_days, lines_json, total, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            id, body.invoice_type, body.contact_id, body.reference, body.period_unit,
            body.period_interval, body.next_scheduled_date, body.due_date_days,
            serde_json::to_string(&body.lines).unwrap_or_else(|_| "[]".into()), tot, now_iso()
        ],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id, "total": tot }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn generate_from_repeating(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, String, String, String, i32, String, i32, String, String, String)> = conn
        .query_row(
            "SELECT invoice_type, contact_id, reference, period_unit, period_interval, next_scheduled_date, due_date_days, line_amount_types, currency_code, lines_json
             FROM repeating_invoices WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)),
        )
        .optional()
        .unwrap_or(None);
    let Some((itype, cid, refr, punit, pint, next_d, due_days, lat, curr, ljson)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Repeating template not found");
    };
    let base_d = NaiveDate::parse_from_str(&next_d, "%Y-%m-%d").unwrap_or_else(|_| Utc::now().date_naive());
    let due_d = base_d + Duration::days(due_days as i64);
    let lines: Vec<DocumentLineInput> = serde_json::from_str(&ljson).unwrap_or_default();
    let inv = match create_invoice_inner(
        &conn,
        CreateInvoiceInput {
            invoice_type: itype,
            invoice_number: String::new(),
            reference: refr,
            contact_id: cid,
            date: base_d.format("%Y-%m-%d").to_string(),
            due_date: due_d.format("%Y-%m-%d").to_string(),
            status: "AUTHORISED".into(),
            line_amount_types: lat,
            currency_code: curr,
            notes: "Generated from Repeating Invoice".into(),
            lines,
        },
    ) {
        Ok(i) => i,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };
    let next_sched = if punit == "WEEKLY" {
        base_d + Duration::days(7 * pint as i64)
    } else {
        base_d + Duration::days(30 * pint as i64)
    };
    let _ = conn.execute(
        "UPDATE repeating_invoices SET next_scheduled_date = ?1, updated_at = ?2 WHERE id = ?3",
        params![next_sched.format("%Y-%m-%d").to_string(), now_iso(), id],
    );
    (StatusCode::CREATED, Json(json!(inv)))
}

// ==================== MANUAL JOURNALS & JOURNALS ====================

pub async fn list_manual_journals(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, narration, date, status, line_amount_types, show_on_cash_basis, auto_reverse_date, lines_json, journal_id, updated_at FROM manual_journals ORDER BY date DESC")
        .unwrap();
    let list: Vec<ManualJournal> = stmt
        .query_map([], |r| {
            let ljson: String = r.get(7)?;
            Ok(ManualJournal {
                id: r.get(0)?,
                narration: r.get(1)?,
                date: r.get(2)?,
                status: r.get(3)?,
                line_amount_types: r.get(4)?,
                show_on_cash_basis: r.get::<_, i32>(5)? == 1,
                auto_reverse_date: r.get(6)?,
                lines: serde_json::from_str(&ljson).unwrap_or_default(),
                journal_id: r.get(8)?,
                updated_at: r.get(9)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateManualJournalInput {
    pub narration: String,
    pub date: String,
    #[serde(default = "default_posted")]
    pub status: String,
    #[serde(default)]
    pub auto_reverse_date: Option<String>,
    pub lines: Vec<ManualJournalLineInput>,
}
fn default_posted() -> String { "POSTED".into() }

pub async fn create_manual_journal(
    State(state): State<AppState>,
    Json(body): Json<CreateManualJournalInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let ts = now_iso();
    let ljson = serde_json::to_string(&body.lines).unwrap_or_else(|_| "[]".into());
    let mut posted_jid: Option<String> = None;

    if body.status == "POSTED" {
        let p_lines: Vec<PendingJournalLine> = body
            .lines
            .iter()
            .map(|l| PendingJournalLine {
                account_code: l.account_code.clone(),
                description: l.description.clone(),
                debit: l.debit,
                credit: l.credit,
                tax_amount: 0.0,
                tax_type: l.tax_type.clone(),
                tracking_option_id: l.tracking_option_id.clone(),
            })
            .collect();
        match post_journal(&conn, &body.date, "MANJOURNAL", &id, "MJ", &body.narration, &p_lines) {
            Ok(jid) => posted_jid = Some(jid),
            Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
        }
    }

    match conn.execute(
        "INSERT INTO manual_journals (id, narration, date, status, auto_reverse_date, lines_json, journal_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, body.narration, body.date, body.status, body.auto_reverse_date, ljson, posted_jid, ts],
    ) {
        Ok(_) => {
            record_history(&conn, "MANUAL_JOURNAL", &id, "CREATED", &format!("Manual journal: {}", body.narration));
            (StatusCode::CREATED, Json(json!({ "id": id, "journal_id": posted_jid, "status": body.status })))
        }
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn list_journals(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, journal_number, journal_date, source_type, source_id, reference, narration, created_at FROM journals ORDER BY journal_number DESC LIMIT 200")
        .unwrap();
    let journals: Vec<(String, i64, String, String, String, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut out = Vec::new();
    for (id, num, dt, st, sid, refr, narr, cat) in journals {
        let mut lstmt = conn
            .prepare("SELECT id, journal_id, account_code, account_name, account_type, description, debit, credit, net_amount, gross_amount, tax_amount, tax_type, tracking_option_id FROM journal_lines WHERE journal_id = ?1")
            .unwrap();
        let lines: Vec<JournalLine> = lstmt
            .query_map(params![id], |r| {
                Ok(JournalLine {
                    id: r.get(0)?,
                    journal_id: r.get(1)?,
                    account_code: r.get(2)?,
                    account_name: r.get(3)?,
                    account_type: r.get(4)?,
                    description: r.get(5)?,
                    debit: round2(r.get(6)?),
                    credit: round2(r.get(7)?),
                    net_amount: round2(r.get(8)?),
                    gross_amount: round2(r.get(9)?),
                    tax_amount: round2(r.get(10)?),
                    tax_type: r.get(11)?,
                    tracking_option_id: r.get(12)?,
                })
            })
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        out.push(Journal {
            id,
            journal_number: num,
            journal_date: dt,
            source_type: st,
            source_id: sid,
            reference: refr,
            narration: narr,
            lines,
            created_at: cat,
        });
    }
    (StatusCode::OK, Json(json!(out)))
}

// ==================== EXPENSE CLAIMS ====================

pub async fn list_expense_claims(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, claimant_name, contact_id, date, due_date, description, account_code, tax_type, sub_total, total_tax, total, status, receipt_file_id, journal_id, payment_journal_id, updated_at FROM expense_claims ORDER BY date DESC")
        .unwrap();
    let list: Vec<ExpenseClaim> = stmt
        .query_map([], |r| {
            Ok(ExpenseClaim {
                id: r.get(0)?,
                claimant_name: r.get(1)?,
                contact_id: r.get(2)?,
                date: r.get(3)?,
                due_date: r.get(4)?,
                description: r.get(5)?,
                account_code: r.get(6)?,
                tax_type: r.get(7)?,
                sub_total: round2(r.get(8)?),
                total_tax: round2(r.get(9)?),
                total: round2(r.get(10)?),
                status: r.get(11)?,
                receipt_file_id: r.get(12)?,
                journal_id: r.get(13)?,
                payment_journal_id: r.get(14)?,
                updated_at: r.get(15)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateExpenseClaimInput {
    pub claimant_name: String,
    pub date: String,
    pub description: String,
    #[serde(default = "default_429")]
    pub account_code: String,
    #[serde(default = "default_input2")]
    pub tax_type: String,
    pub total: f64,
}
fn default_429() -> String { "429".into() }

pub async fn create_expense_claim(
    State(state): State<AppState>,
    Json(body): Json<CreateExpenseClaimInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let (_, sub, tax, tot) = compute_lines(
        &conn,
        &[DocumentLineInput {
            item_code: String::new(),
            description: body.description.clone(),
            quantity: 1.0,
            unit_amount: body.total,
            discount_rate: 0.0,
            account_code: body.account_code.clone(),
            tax_type: body.tax_type.clone(),
            tracking_option_id: String::new(),
        }],
        "Inclusive",
    );
    match conn.execute(
        "INSERT INTO expense_claims (id, claimant_name, date, description, account_code, tax_type, sub_total, total_tax, total, status, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'SUBMITTED', ?10)",
        params![id, body.claimant_name, body.date, body.description, body.account_code, body.tax_type, sub, tax, tot, now_iso()],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id, "total": tot }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn approve_expense_claim(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, String, String, String, String, f64, f64, f64, String)> = conn
        .query_row(
            "SELECT claimant_name, date, description, account_code, tax_type, sub_total, total_tax, total, status FROM expense_claims WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
        )
        .optional()
        .unwrap_or(None);
    let Some((claimant, date, desc, acc, ttype, sub, tax, tot, status)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Expense claim not found");
    };
    if status != "SUBMITTED" {
        return api_err(StatusCode::BAD_REQUEST, format!("Cannot approve claim in status {status}"));
    }
    let mut jlines = vec![
        PendingJournalLine { account_code: acc, description: format!("{claimant}: {desc}"), debit: sub, credit: 0.0, tax_amount: tax, tax_type: ttype, tracking_option_id: String::new() },
        PendingJournalLine { account_code: "804".into(), description: format!("Unpaid expense claim - {claimant}"), debit: 0.0, credit: tot, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
    ];
    if tax > 0.0 {
        jlines.push(PendingJournalLine { account_code: "820".into(), description: format!("GST on expense claim - {claimant}"), debit: tax, credit: 0.0, tax_amount: tax, tax_type: "INPUT2".into(), tracking_option_id: String::new() });
    }
    let jid = match post_journal(&conn, &date, "EXPCLAIM", &id, "EXP", &format!("Expense claim approved: {claimant}"), &jlines) {
        Ok(j) => j,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };
    let _ = conn.execute("UPDATE expense_claims SET status = 'AUTHORISED', journal_id = ?1, updated_at = ?2 WHERE id = ?3", params![jid, now_iso(), id]);
    (StatusCode::OK, Json(json!({ "ok": true, "status": "AUTHORISED" })))
}

pub async fn pay_expense_claim(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, f64, String)> = conn
        .query_row("SELECT claimant_name, total, status FROM expense_claims WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .unwrap_or(None);
    let Some((claimant, tot, status)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Expense claim not found");
    };
    if status != "AUTHORISED" {
        return api_err(StatusCode::BAD_REQUEST, "Expense claim must be AUTHORISED before paying");
    }
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let jid = match post_journal(
        &conn,
        &today,
        "EXPCLAIM",
        &id,
        "EXP-PAY",
        &format!("Reimbursement paid to {claimant}"),
        &[
            PendingJournalLine { account_code: "804".into(), description: format!("Clear unpaid expense claim - {claimant}"), debit: tot, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: "090".into(), description: format!("Reimbursement bank transfer - {claimant}"), debit: 0.0, credit: tot, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
        ],
    ) {
        Ok(j) => j,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };
    let _ = conn.execute("UPDATE expense_claims SET status = 'PAID', payment_journal_id = ?1, updated_at = ?2 WHERE id = ?3", params![jid, now_iso(), id]);
    (StatusCode::OK, Json(json!({ "ok": true, "status": "PAID" })))
}

// ==================== BUDGETS, HISTORY, WEBHOOKS ====================

#[derive(Deserialize)]
pub struct UpsertBudgetInput {
    #[serde(default = "default_budget_name")]
    pub name: String,
    pub period_year: i32,
    pub account_code: String,
    pub monthly_amount: f64,
}
fn default_budget_name() -> String { "Overall Budget".into() }

pub async fn upsert_budget(
    State(state): State<AppState>,
    Json(body): Json<UpsertBudgetInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let m = round2(body.monthly_amount);
    let _ = conn.execute("DELETE FROM budgets WHERE period_year = ?1 AND account_code = ?2", params![body.period_year, body.account_code]);
    let id = Uuid::new_v4().to_string();
    match conn.execute(
        "INSERT INTO budgets (id, name, period_year, account_code, m1, m2, m3, m4, m5, m6, m7, m8, m9, m10, m11, m12)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?5, ?5, ?5, ?5, ?5, ?5, ?5, ?5, ?5, ?5)",
        params![id, body.name, body.period_year, body.account_code, m],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn list_history(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, entity_type, entity_id, action, details, user_name, created_at FROM history_records ORDER BY created_at DESC LIMIT 100")
        .unwrap();
    let list: Vec<HistoryRecord> = stmt
        .query_map([], |r| {
            Ok(HistoryRecord {
                id: r.get(0)?,
                entity_type: r.get(1)?,
                entity_id: r.get(2)?,
                action: r.get(3)?,
                details: r.get(4)?,
                user_name: r.get(5)?,
                created_at: r.get(6)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

pub async fn list_webhooks(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn.prepare("SELECT id, url, event_category, active, created_at FROM webhooks ORDER BY created_at DESC").unwrap();
    let hooks: Vec<Value> = stmt
        .query_map([], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "url": r.get::<_, String>(1)?, "event_category": r.get::<_, String>(2)?, "active": r.get::<_, i32>(3)? == 1, "created_at": r.get::<_, String>(4)? })))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    let mut estmt = conn.prepare("SELECT id, event_category, event_type, resource_id, payload_json, status, created_at FROM webhook_events ORDER BY created_at DESC LIMIT 50").unwrap();
    let events: Vec<Value> = estmt
        .query_map([], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "event_category": r.get::<_, String>(1)?, "event_type": r.get::<_, String>(2)?, "resource_id": r.get::<_, String>(3)?, "payload": r.get::<_, String>(4)?, "status": r.get::<_, String>(5)?, "created_at": r.get::<_, String>(6)? })))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!({ "webhooks": hooks, "events": events })))
}

#[derive(Deserialize)]
pub struct CreateWebhookInput {
    pub url: String,
    pub event_category: String,
    #[serde(default)]
    pub secret_key: String,
}

pub async fn create_webhook(
    State(state): State<AppState>,
    Json(body): Json<CreateWebhookInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute(
        "INSERT INTO webhooks (id, url, event_category, secret_key, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, body.url, body.event_category, body.secret_key, now_iso()],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub fn current_bank_balance(conn: &Connection, code: &str) -> f64 {
    account_balance(conn, code, None)
}
