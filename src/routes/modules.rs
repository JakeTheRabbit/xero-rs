use crate::db::AppState;
use crate::ledger::{PendingJournalLine, account_balance, now_iso, post_journal, record_history, round2};
use crate::models::*;
use crate::payroll::{create_draft_pay_run, post_pay_run};
use crate::reports::{cashflow_analytics, gst_return_preview, profit_and_loss, today_str};
use crate::routes::accounting::{CreateInvoiceInput, api_err, create_invoice_inner};
use axum::{
    Json,
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{Duration, Utc};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

// ==================== DASHBOARD ====================

pub async fn get_dashboard(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let today = today_str();

    // Bank accounts
    let mut bstmt = conn
        .prepare("SELECT id, code, name, bank_account_number FROM accounts WHERE account_type = 'BANK' AND status = 'ACTIVE' ORDER BY code")
        .unwrap();
    let banks: Vec<(String, String, String, String)> = bstmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    let mut bank_cards = Vec::new();
    for (id, code, name, num) in banks {
        let xero_bal = account_balance(&conn, &code, None);
        let stmt_bal: f64 = conn
            .query_row("SELECT COALESCE(SUM(amount), 0.0) FROM bank_statement_lines WHERE bank_account_code = ?1 AND status != 'DELETED'", params![code], |r| r.get(0))
            .unwrap_or(0.0);
        let unrec: i64 = conn
            .query_row("SELECT COUNT(*) FROM bank_statement_lines WHERE bank_account_code = ?1 AND status = 'UNRECONCILED'", params![code], |r| r.get(0))
            .unwrap_or(0);
        bank_cards.push(json!({
            "id": id,
            "code": code,
            "name": name,
            "bank_account_number": num,
            "balance_in_xero": round2(xero_bal),
            "statement_balance": round2(stmt_bal),
            "unreconciled_count": unrec,
        }));
    }

    // Account Watchlist
    let mut wstmt = conn
        .prepare("SELECT code, name, account_class FROM accounts WHERE watchlist = 1 ORDER BY code")
        .unwrap();
    let wl_rows: Vec<(String, String, String)> = wstmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    let this_month = &today[0..7];
    let mut watchlist = Vec::new();
    for (code, name, aclass) in wl_rows {
        let ytd_raw = account_balance(&conn, &code, None);
        let ytd = if aclass == "REVENUE" || aclass == "LIABILITY" || aclass == "EQUITY" { round2(-ytd_raw) } else { round2(ytd_raw) };
        let m_raw: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(jl.debit - jl.credit), 0.0) FROM journal_lines jl JOIN journals j ON j.id = jl.journal_id WHERE jl.account_code = ?1 AND substr(j.journal_date, 1, 7) = ?2",
                params![code, this_month],
                |r| r.get(0),
            )
            .unwrap_or(0.0);
        let this_m = if aclass == "REVENUE" || aclass == "LIABILITY" || aclass == "EQUITY" { round2(-m_raw) } else { round2(m_raw) };
        watchlist.push(json!({ "code": code, "name": name, "this_month": this_m, "ytd": ytd }));
    }

    // Invoices Owed to You (ACCREC)
    let ar_draft_cnt: i64 = conn.query_row("SELECT COUNT(*) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'DRAFT'", [], |r| r.get(0)).unwrap_or(0);
    let ar_draft_sum: f64 = conn.query_row("SELECT COALESCE(SUM(total), 0.0) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'DRAFT'", [], |r| r.get(0)).unwrap_or(0.0);
    let ar_await_cnt: i64 = conn.query_row("SELECT COUNT(*) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'AUTHORISED'", [], |r| r.get(0)).unwrap_or(0);
    let ar_await_sum: f64 = conn.query_row("SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'AUTHORISED'", [], |r| r.get(0)).unwrap_or(0.0);
    let ar_over_cnt: i64 = conn.query_row("SELECT COUNT(*) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'AUTHORISED' AND due_date < ?1", params![today], |r| r.get(0)).unwrap_or(0);
    let ar_over_sum: f64 = conn.query_row("SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'AUTHORISED' AND due_date < ?1", params![today], |r| r.get(0)).unwrap_or(0.0);

    // Bills to Pay (ACCPAY)
    let ap_draft_cnt: i64 = conn.query_row("SELECT COUNT(*) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'DRAFT'", [], |r| r.get(0)).unwrap_or(0);
    let ap_draft_sum: f64 = conn.query_row("SELECT COALESCE(SUM(total), 0.0) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'DRAFT'", [], |r| r.get(0)).unwrap_or(0.0);
    let ap_await_cnt: i64 = conn.query_row("SELECT COUNT(*) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'AUTHORISED'", [], |r| r.get(0)).unwrap_or(0);
    let ap_await_sum: f64 = conn.query_row("SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'AUTHORISED'", [], |r| r.get(0)).unwrap_or(0.0);
    let ap_over_cnt: i64 = conn.query_row("SELECT COUNT(*) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'AUTHORISED' AND due_date < ?1", params![today], |r| r.get(0)).unwrap_or(0);
    let ap_over_sum: f64 = conn.query_row("SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'AUTHORISED' AND due_date < ?1", params![today], |r| r.get(0)).unwrap_or(0.0);

    let analytics = cashflow_analytics(&conn).unwrap_or_else(|_| json!({}));

    (
        StatusCode::OK,
        Json(json!({
            "bank_accounts": bank_cards,
            "watchlist": watchlist,
            "invoices_owed": {
                "draft_count": ar_draft_cnt,
                "draft_total": round2(ar_draft_sum),
                "awaiting_count": ar_await_cnt,
                "awaiting_total": round2(ar_await_sum),
                "overdue_count": ar_over_cnt,
                "overdue_total": round2(ar_over_sum),
            },
            "bills_to_pay": {
                "draft_count": ap_draft_cnt,
                "draft_total": round2(ap_draft_sum),
                "awaiting_count": ap_await_cnt,
                "awaiting_total": round2(ap_await_sum),
                "overdue_count": ap_over_cnt,
                "overdue_total": round2(ap_over_sum),
            },
            "analytics": analytics,
        })),
    )
}

// ==================== FIXED ASSETS ====================

pub async fn list_fixed_assets(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT id, asset_number, name, asset_type, purchase_date, purchase_price, residual_value,
                    depreciation_method, depreciation_rate, effective_life_years, asset_account_code,
                    accum_dep_account_code, dep_expense_account_code, accumulated_depreciation, book_value,
                    last_depreciation_date, disposal_date, disposal_price, status, serial_number, warranty_expiry, description, updated_at
             FROM fixed_assets ORDER BY asset_number",
        )
        .unwrap();
    let list: Vec<FixedAsset> = stmt
        .query_map([], |r| {
            Ok(FixedAsset {
                id: r.get(0)?,
                asset_number: r.get(1)?,
                name: r.get(2)?,
                asset_type: r.get(3)?,
                purchase_date: r.get(4)?,
                purchase_price: round2(r.get(5)?),
                residual_value: round2(r.get(6)?),
                depreciation_method: r.get(7)?,
                depreciation_rate: r.get(8)?,
                effective_life_years: r.get(9)?,
                asset_account_code: r.get(10)?,
                accum_dep_account_code: r.get(11)?,
                dep_expense_account_code: r.get(12)?,
                accumulated_depreciation: round2(r.get(13)?),
                book_value: round2(r.get(14)?),
                last_depreciation_date: r.get(15)?,
                disposal_date: r.get(16)?,
                disposal_price: r.get(17)?,
                status: r.get(18)?,
                serial_number: r.get(19)?,
                warranty_expiry: r.get(20)?,
                description: r.get(21)?,
                updated_at: r.get(22)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateAssetInput {
    pub name: String,
    #[serde(default = "default_asset_type")]
    pub asset_type: String,
    pub purchase_date: String,
    pub purchase_price: f64,
    #[serde(default)]
    pub residual_value: f64,
    #[serde(default = "default_sl")]
    pub depreciation_method: String,
    #[serde(default = "default_rate20")]
    pub depreciation_rate: f64,
    #[serde(default = "default_710")]
    pub asset_account_code: String,
    #[serde(default = "default_711")]
    pub accum_dep_account_code: String,
    #[serde(default)]
    pub serial_number: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_reg")]
    pub status: String,
}
fn default_asset_type() -> String { "Office Equipment".into() }
fn default_sl() -> String { "STRAIGHT_LINE".into() }
fn default_rate20() -> f64 { 20.0 }
fn default_710() -> String { "710".into() }
fn default_711() -> String { "711".into() }
fn default_reg() -> String { "DRAFT".into() }

pub async fn create_fixed_asset(
    State(state): State<AppState>,
    Json(body): Json<CreateAssetInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let cnt: i64 = conn.query_row("SELECT COUNT(*) FROM fixed_assets", [], |r| r.get(0)).unwrap_or(0);
    let num = format!("FA-{:04}", cnt + 1);
    let life = if body.depreciation_rate > 0.0 { round2(100.0 / body.depreciation_rate) } else { 5.0 };
    match conn.execute(
        "INSERT INTO fixed_assets (id, asset_number, name, asset_type, purchase_date, purchase_price, residual_value, depreciation_method, depreciation_rate, effective_life_years, asset_account_code, accum_dep_account_code, accumulated_depreciation, book_value, status, serial_number, description, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 0.0, ?6, ?13, ?14, ?15, ?16)",
        params![
            id, num, body.name, body.asset_type, body.purchase_date, body.purchase_price,
            body.residual_value, body.depreciation_method, body.depreciation_rate, life,
            body.asset_account_code, body.accum_dep_account_code, body.status,
            body.serial_number, body.description, now_iso()
        ],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id, "asset_number": num }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn register_fixed_asset(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let _ = conn.execute("UPDATE fixed_assets SET status = 'REGISTERED', updated_at = ?1 WHERE id = ?2", params![now_iso(), id]);
    (StatusCode::OK, Json(json!({ "ok": true, "status": "REGISTERED" })))
}

#[derive(Deserialize)]
pub struct RunDepreciationInput {
    pub to_date: String,
    #[serde(default = "default_m1")]
    pub months: f64,
}
fn default_m1() -> f64 { 1.0 }

pub async fn run_depreciation(
    State(state): State<AppState>,
    Json(body): Json<RunDepreciationInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT id, asset_number, name, purchase_price, residual_value, depreciation_method, depreciation_rate,
                    accum_dep_account_code, dep_expense_account_code, accumulated_depreciation, book_value
             FROM fixed_assets WHERE status = 'REGISTERED' AND depreciation_method != 'NO_DEPRECIATION'",
        )
        .unwrap();
    let assets: Vec<(String, String, String, f64, f64, String, f64, String, String, f64, f64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut jlines = Vec::new();
    let mut total_dep = 0.0;
    let mut count = 0;

    for (id, num, name, cost, resid, method, rate, accum_acc, exp_acc, accum, bv) in assets {
        let depreciable_remaining = (bv - resid).max(0.0);
        if depreciable_remaining < 0.01 { continue; }
        let annual = if method == "DIMINISHING_VALUE" {
            bv * (rate / 100.0)
        } else {
            (cost - resid).max(0.0) * (rate / 100.0)
        };
        let period_dep = round2((annual * (body.months / 12.0)).min(depreciable_remaining));
        if period_dep <= 0.0 { continue; }

        let new_accum = round2(accum + period_dep);
        let new_bv = round2((cost - new_accum).max(resid));
        let _ = conn.execute(
            "UPDATE fixed_assets SET accumulated_depreciation = ?1, book_value = ?2, last_depreciation_date = ?3, updated_at = ?4 WHERE id = ?5",
            params![new_accum, new_bv, body.to_date, now_iso(), id],
        );

        jlines.push(PendingJournalLine {
            account_code: exp_acc,
            description: format!("Depreciation {num} - {name}"),
            debit: period_dep,
            credit: 0.0,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });
        jlines.push(PendingJournalLine {
            account_code: accum_acc,
            description: format!("Accumulated Depreciation {num} - {name}"),
            debit: 0.0,
            credit: period_dep,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });
        total_dep = round2(total_dep + period_dep);
        count += 1;
    }

    if jlines.is_empty() {
        return (StatusCode::OK, Json(json!({ "depreciated_assets": 0, "total_depreciation": 0.0 })));
    }

    match post_journal(&conn, &body.to_date, "DEPRECIATION", "DEP-RUN", "DEP", &format!("Fixed Asset Depreciation Run ({count} assets)"), &jlines) {
        Ok(jid) => {
            record_history(&conn, "FIXED_ASSET", &jid, "DEPRECIATION", &format!("Depreciated {count} assets totaling {total_dep:.2}"));
            (StatusCode::OK, Json(json!({ "depreciated_assets": count, "total_depreciation": total_dep, "journal_id": jid })))
        }
        Err(e) => api_err(StatusCode::BAD_REQUEST, e),
    }
}

// ==================== PROJECTS ====================

pub async fn list_projects(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.name, p.contact_id, COALESCE(c.name, ''), p.status, p.estimate_amount, p.deadline,
                    p.currency_code, p.total_invoiced, p.notes, p.updated_at
             FROM projects p LEFT JOIN contacts c ON c.id = p.contact_id ORDER BY p.updated_at DESC",
        )
        .unwrap();
    let rows: Vec<(String, String, Option<String>, String, String, f64, String, String, f64, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut out = Vec::new();
    for (id, name, cid, cname, status, est, dl, curr, invd, notes, upd) in rows {
        let (mins, time_amt): (i64, f64) = conn
            .query_row(
                "SELECT COALESCE(SUM(te.duration_minutes), 0), COALESCE(SUM((te.duration_minutes / 60.0) * pt.rate), 0.0)
                 FROM project_time_entries te JOIN project_tasks pt ON pt.id = te.task_id
                 WHERE te.project_id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or((0, 0.0));
        let exp_amt: f64 = conn
            .query_row("SELECT COALESCE(SUM(charge_amount), 0.0) FROM project_expenses WHERE project_id = ?1", params![id], |r| r.get(0))
            .unwrap_or(0.0);
        out.push(Project {
            id,
            name,
            contact_id: cid,
            contact_name: cname,
            status,
            estimate_amount: round2(est),
            deadline: dl,
            currency_code: curr,
            total_invoiced: round2(invd),
            total_time_minutes: mins,
            total_time_amount: round2(time_amt),
            total_expense_amount: round2(exp_amt),
            notes,
            updated_at: upd,
        });
    }
    (StatusCode::OK, Json(json!(out)))
}

#[derive(Deserialize)]
pub struct CreateProjectInput {
    pub name: String,
    pub contact_id: Option<String>,
    #[serde(default)]
    pub estimate_amount: f64,
    #[serde(default)]
    pub deadline: String,
    #[serde(default)]
    pub notes: String,
}

pub async fn create_project(
    State(state): State<AppState>,
    Json(body): Json<CreateProjectInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute(
        "INSERT INTO projects (id, name, contact_id, estimate_amount, deadline, notes, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, body.name, body.contact_id, body.estimate_amount, body.deadline, body.notes, now_iso()],
    ) {
        Ok(_) => {
            // Create default billable task
            let _ = conn.execute(
                "INSERT INTO project_tasks (id, project_id, name, charge_type, rate, estimated_minutes) VALUES (?1, ?2, 'General Services', 'TIME', 150.0, 600)",
                params![Uuid::new_v4().to_string(), id],
            );
            (StatusCode::CREATED, Json(json!({ "id": id })))
        }
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn get_project_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut tstmt = conn
        .prepare(
            "SELECT t.id, t.project_id, t.name, t.charge_type, t.rate, t.estimated_minutes, t.status,
                    COALESCE((SELECT SUM(duration_minutes) FROM project_time_entries WHERE task_id = t.id), 0)
             FROM project_tasks t WHERE t.project_id = ?1",
        )
        .unwrap();
    let tasks: Vec<ProjectTask> = tstmt
        .query_map(params![id], |r| {
            Ok(ProjectTask {
                id: r.get(0)?,
                project_id: r.get(1)?,
                name: r.get(2)?,
                charge_type: r.get(3)?,
                rate: r.get(4)?,
                estimated_minutes: r.get(5)?,
                status: r.get(6)?,
                logged_minutes: r.get(7)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut testmt = conn
        .prepare(
            "SELECT te.id, te.project_id, te.task_id, pt.name, te.user_name, te.date, te.duration_minutes, te.description, te.status, te.invoice_id
             FROM project_time_entries te JOIN project_tasks pt ON pt.id = te.task_id
             WHERE te.project_id = ?1 ORDER BY te.date DESC",
        )
        .unwrap();
    let time_entries: Vec<ProjectTimeEntry> = testmt
        .query_map(params![id], |r| {
            Ok(ProjectTimeEntry {
                id: r.get(0)?,
                project_id: r.get(1)?,
                task_id: r.get(2)?,
                task_name: r.get(3)?,
                user_name: r.get(4)?,
                date: r.get(5)?,
                duration_minutes: r.get(6)?,
                description: r.get(7)?,
                status: r.get(8)?,
                invoice_id: r.get(9)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut estmt = conn
        .prepare("SELECT id, project_id, description, date, cost_amount, charge_amount, status, invoice_id FROM project_expenses WHERE project_id = ?1 ORDER BY date DESC")
        .unwrap();
    let expenses: Vec<ProjectExpense> = estmt
        .query_map(params![id], |r| {
            Ok(ProjectExpense {
                id: r.get(0)?,
                project_id: r.get(1)?,
                description: r.get(2)?,
                date: r.get(3)?,
                cost_amount: round2(r.get(4)?),
                charge_amount: round2(r.get(5)?),
                status: r.get(6)?,
                invoice_id: r.get(7)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    (StatusCode::OK, Json(json!({ "tasks": tasks, "time_entries": time_entries, "expenses": expenses })))
}

#[derive(Deserialize)]
pub struct CreateTaskInput {
    pub name: String,
    #[serde(default = "default_time_ct")]
    pub charge_type: String,
    pub rate: f64,
    #[serde(default)]
    pub estimated_minutes: i32,
}
fn default_time_ct() -> String { "TIME".into() }

pub async fn create_project_task(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    Json(body): Json<CreateTaskInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute(
        "INSERT INTO project_tasks (id, project_id, name, charge_type, rate, estimated_minutes) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, project_id, body.name, body.charge_type, body.rate, body.estimated_minutes],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct CreateTimeEntryInput {
    pub task_id: String,
    #[serde(default = "default_user")]
    pub user_name: String,
    pub date: String,
    pub duration_minutes: i32,
    #[serde(default)]
    pub description: String,
}
fn default_user() -> String { "Demo User".into() }

pub async fn create_project_time(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    Json(body): Json<CreateTimeEntryInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute(
        "INSERT INTO project_time_entries (id, project_id, task_id, user_name, date, duration_minutes, description) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, project_id, body.task_id, body.user_name, body.date, body.duration_minutes, body.description],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct CreateProjectExpenseInput {
    pub description: String,
    pub date: String,
    pub cost_amount: f64,
    pub charge_amount: f64,
}

pub async fn create_project_expense(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    Json(body): Json<CreateProjectExpenseInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute(
        "INSERT INTO project_expenses (id, project_id, description, date, cost_amount, charge_amount) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, project_id, body.description, body.date, body.cost_amount, body.charge_amount],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn invoice_project(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let prow: Option<(String, Option<String>)> = conn
        .query_row("SELECT name, contact_id FROM projects WHERE id = ?1", params![project_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .unwrap_or(None);
    let Some((pname, opt_cid)) = prow else {
        return api_err(StatusCode::NOT_FOUND, "Project not found");
    };
    let cid = match opt_cid {
        Some(c) => c,
        None => return api_err(StatusCode::BAD_REQUEST, "Project has no linked customer contact"),
    };

    let mut lines = Vec::new();
    let mut tstmt = conn
        .prepare(
            "SELECT te.id, pt.name, te.duration_minutes, pt.rate, te.description
             FROM project_time_entries te JOIN project_tasks pt ON pt.id = te.task_id
             WHERE te.project_id = ?1 AND te.status = 'ACTIVE'",
        )
        .unwrap();
    let time_rows: Vec<(String, String, i32, f64, String)> = tstmt
        .query_map(params![project_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    for (_tid, tname, mins, rate, desc) in &time_rows {
        let hrs = round2(*mins as f64 / 60.0);
        lines.push(DocumentLineInput {
            item_code: String::new(),
            description: format!("{pname} - {tname}: {desc}"),
            quantity: hrs,
            unit_amount: *rate,
            discount_rate: 0.0,
            account_code: "200".into(),
            tax_type: "OUTPUT2".into(),
            tracking_option_id: String::new(),
        });
    }

    let mut estmt = conn
        .prepare("SELECT id, description, charge_amount FROM project_expenses WHERE project_id = ?1 AND status = 'ACTIVE'")
        .unwrap();
    let exp_rows: Vec<(String, String, f64)> = estmt
        .query_map(params![project_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    for (_eid, desc, chg) in &exp_rows {
        lines.push(DocumentLineInput {
            item_code: String::new(),
            description: format!("{pname} Expense: {desc}"),
            quantity: 1.0,
            unit_amount: *chg,
            discount_rate: 0.0,
            account_code: "200".into(),
            tax_type: "OUTPUT2".into(),
            tracking_option_id: String::new(),
        });
    }

    if lines.is_empty() {
        return api_err(StatusCode::BAD_REQUEST, "No unbilled time or expenses to invoice on this project");
    }

    let today = Utc::now().date_naive();
    let inv = match create_invoice_inner(
        &conn,
        CreateInvoiceInput {
            invoice_type: "ACCREC".into(),
            invoice_number: String::new(),
            reference: pname.clone(),
            contact_id: cid,
            date: today.format("%Y-%m-%d").to_string(),
            due_date: (today + Duration::days(20)).format("%Y-%m-%d").to_string(),
            status: "DRAFT".into(),
            line_amount_types: "Exclusive".into(),
            currency_code: "NZD".into(),
            notes: format!("Generated from Project: {pname}"),
            lines,
        },
    ) {
        Ok(i) => i,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };

    for (tid, _, _, _, _) in time_rows {
        let _ = conn.execute("UPDATE project_time_entries SET status = 'INVOICED', invoice_id = ?1 WHERE id = ?2", params![inv.id, tid]);
    }
    for (eid, _, _) in exp_rows {
        let _ = conn.execute("UPDATE project_expenses SET status = 'INVOICED', invoice_id = ?1 WHERE id = ?2", params![inv.id, eid]);
    }
    let _ = conn.execute("UPDATE projects SET total_invoiced = total_invoiced + ?1, updated_at = ?2 WHERE id = ?3", params![inv.sub_total, now_iso(), project_id]);
    (StatusCode::CREATED, Json(json!(inv)))
}

// ==================== PAYROLL (NZ) ====================

pub async fn list_employees(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT id, first_name, last_name, email, phone, job_title, start_date, tax_code, ird_number,
                    bank_account, pay_frequency, salary_annual, hourly_rate, hours_per_week,
                    kiwisaver_employee_rate, kiwisaver_employer_rate, annual_leave_balance_hours,
                    sick_leave_balance_hours, status, updated_at
             FROM employees ORDER BY first_name, last_name",
        )
        .unwrap();
    let list: Vec<Employee> = stmt
        .query_map([], |r| {
            Ok(Employee {
                id: r.get(0)?,
                first_name: r.get(1)?,
                last_name: r.get(2)?,
                email: r.get(3)?,
                phone: r.get(4)?,
                job_title: r.get(5)?,
                start_date: r.get(6)?,
                tax_code: r.get(7)?,
                ird_number: r.get(8)?,
                bank_account: r.get(9)?,
                pay_frequency: r.get(10)?,
                salary_annual: round2(r.get(11)?),
                hourly_rate: round2(r.get(12)?),
                hours_per_week: r.get(13)?,
                kiwisaver_employee_rate: r.get(14)?,
                kiwisaver_employer_rate: r.get(15)?,
                annual_leave_balance_hours: round2(r.get(16)?),
                sick_leave_balance_hours: round2(r.get(17)?),
                status: r.get(18)?,
                updated_at: r.get(19)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateEmployeeInput {
    pub first_name: String,
    pub last_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub job_title: String,
    pub start_date: String,
    #[serde(default = "default_m_tc")]
    pub tax_code: String,
    #[serde(default)]
    pub ird_number: String,
    #[serde(default = "default_fort")]
    pub pay_frequency: String,
    #[serde(default)]
    pub salary_annual: f64,
    #[serde(default)]
    pub hourly_rate: f64,
    #[serde(default = "default_3")]
    pub kiwisaver_employee_rate: f64,
}
fn default_m_tc() -> String { "M".into() }
fn default_fort() -> String { "FORTNIGHTLY".into() }
fn default_3() -> f64 { 3.0 }

pub async fn create_employee(
    State(state): State<AppState>,
    Json(body): Json<CreateEmployeeInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let hr = if body.hourly_rate > 0.0 { body.hourly_rate } else { round2(body.salary_annual / 2080.0) };
    match conn.execute(
        "INSERT INTO employees (id, first_name, last_name, email, job_title, start_date, tax_code, ird_number, pay_frequency, salary_annual, hourly_rate, kiwisaver_employee_rate, kiwisaver_employer_rate, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 3.0, ?13)",
        params![id, body.first_name, body.last_name, body.email, body.job_title, body.start_date, body.tax_code, body.ird_number, body.pay_frequency, body.salary_annual, hr, body.kiwisaver_employee_rate, now_iso()],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn list_pay_runs(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, pay_frequency, period_start, period_end, payment_date, status, total_gross, total_paye, total_kiwisaver_emp, total_kiwisaver_er, total_net, journal_id, updated_at FROM pay_runs ORDER BY payment_date DESC")
        .unwrap();
    let runs: Vec<PayRun> = stmt
        .query_map([], |r| {
            Ok(PayRun {
                id: r.get(0)?,
                pay_frequency: r.get(1)?,
                period_start: r.get(2)?,
                period_end: r.get(3)?,
                payment_date: r.get(4)?,
                status: r.get(5)?,
                total_gross: round2(r.get(6)?),
                total_paye: round2(r.get(7)?),
                total_kiwisaver_emp: round2(r.get(8)?),
                total_kiwisaver_er: round2(r.get(9)?),
                total_net: round2(r.get(10)?),
                journal_id: r.get(11)?,
                payslips: Vec::new(),
                updated_at: r.get(12)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut out = Vec::new();
    for mut pr in runs {
        let mut pstmt = conn
            .prepare("SELECT id, pay_run_id, employee_id, employee_name, ordinary_hours, gross_earnings, paye_tax, acc_levy, kiwisaver_employee, kiwisaver_employer, other_deductions, reimbursements, net_pay, notes FROM payslips WHERE pay_run_id = ?1")
            .unwrap();
        pr.payslips = pstmt
            .query_map(params![pr.id], |r| {
                Ok(Payslip {
                    id: r.get(0)?,
                    pay_run_id: r.get(1)?,
                    employee_id: r.get(2)?,
                    employee_name: r.get(3)?,
                    ordinary_hours: round2(r.get(4)?),
                    gross_earnings: round2(r.get(5)?),
                    paye_tax: round2(r.get(6)?),
                    acc_levy: round2(r.get(7)?),
                    kiwisaver_employee: round2(r.get(8)?),
                    kiwisaver_employer: round2(r.get(9)?),
                    other_deductions: round2(r.get(10)?),
                    reimbursements: round2(r.get(11)?),
                    net_pay: round2(r.get(12)?),
                    notes: r.get(13)?,
                })
            })
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        out.push(pr);
    }
    (StatusCode::OK, Json(json!(out)))
}

#[derive(Deserialize)]
pub struct CreatePayRunInput {
    #[serde(default = "default_fort")]
    pub pay_frequency: String,
    pub period_start: String,
    pub period_end: String,
    pub payment_date: String,
}

pub async fn create_pay_run_handler(
    State(state): State<AppState>,
    Json(body): Json<CreatePayRunInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match create_draft_pay_run(&conn, &body.pay_frequency, &body.period_start, &body.period_end, &body.payment_date) {
        Ok(id) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e),
    }
}

pub async fn post_pay_run_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match post_pay_run(&conn, &id, "090") {
        Ok(jid) => (StatusCode::OK, Json(json!({ "ok": true, "journal_id": jid, "status": "POSTED" }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e),
    }
}

pub async fn list_leave_requests(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT l.id, l.employee_id, e.first_name || ' ' || e.last_name, l.leave_type, l.start_date, l.end_date, l.hours, l.status, l.description, l.created_at FROM leave_requests l JOIN employees e ON e.id = l.employee_id ORDER BY l.start_date DESC")
        .unwrap();
    let list: Vec<LeaveRequest> = stmt
        .query_map([], |r| {
            Ok(LeaveRequest {
                id: r.get(0)?,
                employee_id: r.get(1)?,
                employee_name: r.get(2)?,
                leave_type: r.get(3)?,
                start_date: r.get(4)?,
                end_date: r.get(5)?,
                hours: r.get(6)?,
                status: r.get(7)?,
                description: r.get(8)?,
                created_at: r.get(9)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateLeaveInput {
    pub employee_id: String,
    pub leave_type: String,
    pub start_date: String,
    pub end_date: String,
    pub hours: f64,
    #[serde(default)]
    pub description: String,
}

pub async fn create_leave_request(
    State(state): State<AppState>,
    Json(body): Json<CreateLeaveInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute(
        "INSERT INTO leave_requests (id, employee_id, leave_type, start_date, end_date, hours, description, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, body.employee_id, body.leave_type, body.start_date, body.end_date, body.hours, body.description, now_iso()],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct LeaveStatusInput {
    pub status: String,
}

pub async fn update_leave_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<LeaveStatusInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    if body.status == "APPROVED" {
        if let Ok((emp_id, ltype, hrs)) = conn.query_row(
            "SELECT employee_id, leave_type, hours FROM leave_requests WHERE id = ?1",
            params![id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?)),
        ) {
            if ltype == "Annual Leave" {
                let _ = conn.execute("UPDATE employees SET annual_leave_balance_hours = MAX(0, annual_leave_balance_hours - ?1) WHERE id = ?2", params![hrs, emp_id]);
            } else if ltype == "Sick Leave" {
                let _ = conn.execute("UPDATE employees SET sick_leave_balance_hours = MAX(0, sick_leave_balance_hours - ?1) WHERE id = ?2", params![hrs, emp_id]);
            }
        }
    }
    let _ = conn.execute("UPDATE leave_requests SET status = ?1 WHERE id = ?2", params![body.status, id]);
    (StatusCode::OK, Json(json!({ "ok": true })))
}

// ==================== FILES LIBRARY ====================

pub async fn list_files_and_folders(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut fstmt = conn
        .prepare("SELECT f.id, f.name, f.is_inbox, f.created_at, COUNT(fi.id) FROM folders f LEFT JOIN files fi ON fi.folder_id = f.id GROUP BY f.id ORDER BY f.is_inbox DESC, f.name")
        .unwrap();
    let folders: Vec<FileFolder> = fstmt
        .query_map([], |r| {
            Ok(FileFolder {
                id: r.get(0)?,
                name: r.get(1)?,
                is_inbox: r.get::<_, i32>(2)? == 1,
                created_at: r.get(3)?,
                file_count: r.get(4)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut stmt = conn
        .prepare("SELECT id, folder_id, name, mime_type, size_bytes, linked_entity_type, linked_entity_id, created_at FROM files ORDER BY created_at DESC")
        .unwrap();
    let files: Vec<StoredFile> = stmt
        .query_map([], |r| {
            Ok(StoredFile {
                id: r.get(0)?,
                folder_id: r.get(1)?,
                name: r.get(2)?,
                mime_type: r.get(3)?,
                size_bytes: r.get(4)?,
                linked_entity_type: r.get(5)?,
                linked_entity_id: r.get(6)?,
                created_at: r.get(7)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    (StatusCode::OK, Json(json!({ "folders": folders, "files": files })))
}

pub async fn upload_file(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    let mut folder_id = String::new();
    let mut linked_type = String::new();
    let mut linked_id = String::new();
    let mut file_name = String::new();
    let mut mime = String::from("application/octet-stream");
    let mut bytes_data: Vec<u8> = Vec::new();

    while let Ok(Some(field)) = multipart.next_field().await {
        let name = field.name().unwrap_or("").to_string();
        if name == "folder_id" {
            folder_id = field.text().await.unwrap_or_default();
        } else if name == "linked_entity_type" {
            linked_type = field.text().await.unwrap_or_default();
        } else if name == "linked_entity_id" {
            linked_id = field.text().await.unwrap_or_default();
        } else if name == "file" {
            file_name = field.file_name().unwrap_or("upload.bin").to_string();
            mime = field.content_type().unwrap_or("application/octet-stream").to_string();
            bytes_data = field.bytes().await.map(|b| b.to_vec()).unwrap_or_default();
        }
    }

    if file_name.is_empty() {
        return api_err(StatusCode::BAD_REQUEST, "No file field provided");
    }

    let id = Uuid::new_v4().to_string();
    let storage_name = format!("{id}_{}", file_name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_"));
    let dest = state.files_dir.join(&storage_name);
    if let Err(e) = std::fs::write(&dest, &bytes_data) {
        return api_err(StatusCode::INTERNAL_SERVER_ERROR, format!("Disk write error: {e}"));
    }

    let conn = state.db.lock().unwrap();
    if folder_id.is_empty() {
        folder_id = conn
            .query_row("SELECT id FROM folders WHERE is_inbox = 1 LIMIT 1", [], |r| r.get(0))
            .unwrap_or_default();
    }
    let _ = conn.execute(
        "INSERT INTO files (id, folder_id, name, mime_type, size_bytes, storage_name, linked_entity_type, linked_entity_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![id, folder_id, file_name, mime, bytes_data.len() as i64, storage_name, linked_type, linked_id, now_iso()],
    );
    (StatusCode::CREATED, Json(json!({ "id": id, "name": file_name, "size_bytes": bytes_data.len() })))
}

pub async fn download_file(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, String, String)> = conn
        .query_row("SELECT name, mime_type, storage_name FROM files WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .unwrap_or(None);
    let Some((name, mime, sname)) = row else {
        return (StatusCode::NOT_FOUND, "File not found").into_response();
    };
    let path = state.files_dir.join(sname);
    match std::fs::read(&path) {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime)
            .header(header::CONTENT_DISPOSITION, format!("inline; filename=\"{name}\""))
            .body(Body::from(bytes))
            .unwrap(),
        Err(_) => (StatusCode::NOT_FOUND, "File missing on disk").into_response(),
    }
}

// ==================== GLOBAL SEARCH & JAX LOCAL AI ASSISTANT ====================

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: String,
}

pub async fn global_search(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let pat = format!("%{}%", q.q.trim());

    let mut contacts = Vec::new();
    if let Ok(mut s) = conn.prepare("SELECT id, name, email FROM contacts WHERE name LIKE ?1 OR email LIKE ?1 LIMIT 8") {
        if let Ok(rows) = s.query_map(params![pat], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "email": r.get::<_, String>(2)? }))) {
            contacts = rows.filter_map(|r| r.ok()).collect();
        }
    }

    let mut invoices = Vec::new();
    if let Ok(mut s) = conn.prepare("SELECT i.id, i.invoice_type, i.invoice_number, c.name, i.total, i.status FROM invoices i JOIN contacts c ON c.id = i.contact_id WHERE i.invoice_number LIKE ?1 OR i.reference LIKE ?1 OR c.name LIKE ?1 LIMIT 10") {
        if let Ok(rows) = s.query_map(params![pat], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "type": r.get::<_, String>(1)?, "number": r.get::<_, String>(2)?, "contact": r.get::<_, String>(3)?, "total": round2(r.get(4)?), "status": r.get::<_, String>(5)? }))) {
            invoices = rows.filter_map(|r| r.ok()).collect();
        }
    }

    let mut accounts = Vec::new();
    if let Ok(mut s) = conn.prepare("SELECT code, name, account_type FROM accounts WHERE code LIKE ?1 OR name LIKE ?1 LIMIT 8") {
        if let Ok(rows) = s.query_map(params![pat], |r| Ok(json!({ "code": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "type": r.get::<_, String>(2)? }))) {
            accounts = rows.filter_map(|r| r.ok()).collect();
        }
    }

    (StatusCode::OK, Json(json!({ "contacts": contacts, "invoices": invoices, "accounts": accounts })))
}

#[derive(Deserialize)]
pub struct JaxQueryInput {
    pub prompt: String,
}

pub async fn jax_assistant(
    State(state): State<AppState>,
    Json(body): Json<JaxQueryInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let q = body.prompt.to_lowercase();
    let today = today_str();
    let year_start = format!("{}-01-01", &today[0..4]);

    let (answer, data, suggested_route) = if q.contains("overdue") || q.contains("owe") || q.contains("unpaid") {
        let mut s = conn.prepare("SELECT i.invoice_number, c.name, i.due_date, i.amount_due FROM invoices i JOIN contacts c ON c.id = i.contact_id WHERE i.invoice_type = 'ACCREC' AND i.status = 'AUTHORISED' AND i.due_date < ?1 ORDER BY i.due_date").unwrap();
        let rows: Vec<Value> = s.query_map(params![today], |r| Ok(json!({ "invoice": r.get::<_, String>(0)?, "customer": r.get::<_, String>(1)?, "due_date": r.get::<_, String>(2)?, "amount_due": round2(r.get(3)?) }))).unwrap().filter_map(|r| r.ok()).collect();
        let sum: f64 = rows.iter().filter_map(|r| r["amount_due"].as_f64()).sum();
        (format!("You have {} overdue customer invoice(s) totaling NZD ${:.2}.", rows.len(), sum), json!(rows), "invoices")
    } else if q.contains("cash") || q.contains("bank") || q.contains("balance") {
        let b090 = account_balance(&conn, "090", None);
        let b091 = account_balance(&conn, "091", None);
        let unrec: i64 = conn.query_row("SELECT COUNT(*) FROM bank_statement_lines WHERE status = 'UNRECONCILED'", [], |r| r.get(0)).unwrap_or(0);
        (format!("Total cash across bank accounts is NZD ${:.2} (Business Bank: ${:.2}, Savings: ${:.2}). There are {} unreconciled statement line(s).", round2(b090 + b091), b090, b091, unrec), json!({ "business_bank": b090, "savings": b091, "unreconciled": unrec }), "banking")
    } else if q.contains("profit") || q.contains("revenue") || q.contains("income") || q.contains("p&l") {
        let pnl = profit_and_loss(&conn, &year_start, &today).unwrap_or(json!({}));
        let rev = pnl["total_trading_income"].as_f64().unwrap_or(0.0);
        let net = pnl["net_profit"].as_f64().unwrap_or(0.0);
        (format!("Year-to-date Trading Income is NZD ${rev:.2} with a Net Profit of NZD ${net:.2}."), pnl, "reports")
    } else if q.contains("gst") || q.contains("tax") {
        let gst = gst_return_preview(&conn, &year_start, &today).unwrap_or(json!({}));
        let net = gst["box15_net_gst"].as_f64().unwrap_or(0.0);
        let dir = if net >= 0.0 { "to pay" } else { "refund" };
        (format!("Current YTD GST summary: Collected ${:.2}, Credits ${:.2} -> Net GST {dir}: NZD ${:.2}.", gst["box8_gst_collected"].as_f64().unwrap_or(0.0), gst["box13_gst_credit"].as_f64().unwrap_or(0.0), net.abs()), gst, "gst")
    } else if q.contains("payroll") || q.contains("employee") || q.contains("staff") {
        let cnt: i64 = conn.query_row("SELECT COUNT(*) FROM employees WHERE status = 'ACTIVE'", [], |r| r.get(0)).unwrap_or(0);
        let draft: i64 = conn.query_row("SELECT COUNT(*) FROM pay_runs WHERE status = 'DRAFT'", [], |r| r.get(0)).unwrap_or(0);
        (format!("You have {cnt} active employees on NZ payroll and {draft} draft pay run(s) ready to review & post."), json!({ "active_employees": cnt, "draft_pay_runs": draft }), "payroll")
    } else {
        let b090 = account_balance(&conn, "090", None);
        let ar: f64 = conn.query_row("SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'AUTHORISED'", [], |r| r.get(0)).unwrap_or(0.0);
        let ap: f64 = conn.query_row("SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'AUTHORISED'", [], |r| r.get(0)).unwrap_or(0.0);
        (format!("JAX Local Finance Summary: Main Bank Balance is NZD ${b090:.2}, Receivables owed to you: ${ar:.2}, Bills to pay: ${ap:.2}. Try asking me about 'overdue invoices', 'cash balance', 'profit & loss', 'GST due', or 'payroll'."), json!({ "bank": b090, "ar": ar, "ap": ap }), "dashboard")
    };

    (StatusCode::OK, Json(json!({ "assistant": "JAX (Local Rust Engine)", "answer": answer, "data": data, "suggested_route": suggested_route })))
}
