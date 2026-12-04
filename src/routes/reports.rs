use crate::db::AppState;
use crate::reports::{
    aged_report, balance_sheet, bank_summary, budget_variance, cashflow_analytics,
    executive_summary, file_gst_return, general_ledger, gst_return_preview, profit_and_loss,
    today_str, trial_balance,
};
use crate::routes::accounting::api_err;
use axum::{
    Json,
    body::Body,
    extract::{Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{Datelike, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
pub struct DateRangeQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub as_of: Option<String>,
    pub account_code: Option<String>,
    pub year: Option<i32>,
    pub report: Option<String>,
}

fn default_from() -> String {
    format!("{}-01-01", Utc::now().year())
}

pub async fn get_profit_and_loss(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let from = q.from.unwrap_or_else(default_from);
    let to = q.to.unwrap_or_else(today_str);
    match profit_and_loss(&conn, &from, &to) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_balance_sheet(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let as_of = q.as_of.or(q.to).unwrap_or_else(today_str);
    match balance_sheet(&conn, &as_of) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_trial_balance(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let as_of = q.as_of.or(q.to).unwrap_or_else(today_str);
    match trial_balance(&conn, &as_of) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_general_ledger(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let from = q.from.unwrap_or_else(default_from);
    let to = q.to.unwrap_or_else(today_str);
    match general_ledger(&conn, &from, &to, q.account_code.as_deref()) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_aged_receivables(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let as_of = q.as_of.or(q.to).unwrap_or_else(today_str);
    match aged_report(&conn, "ACCREC", &as_of) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_aged_payables(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let as_of = q.as_of.or(q.to).unwrap_or_else(today_str);
    match aged_report(&conn, "ACCPAY", &as_of) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_bank_summary(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let from = q.from.unwrap_or_else(default_from);
    let to = q.to.unwrap_or_else(today_str);
    match bank_summary(&conn, &from, &to) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_executive_summary(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let as_of = q.as_of.or(q.to).unwrap_or_else(today_str);
    match executive_summary(&conn, &as_of) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_analytics(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match cashflow_analytics(&conn) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_budget_variance(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let year = q.year.unwrap_or_else(|| Utc::now().year());
    match budget_variance(&conn, year) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn get_gst_preview(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let from = q.from.unwrap_or_else(default_from);
    let to = q.to.unwrap_or_else(today_str);
    match gst_return_preview(&conn, &from, &to) {
        Ok(v) => (StatusCode::OK, Json(v)),
        Err(e) => api_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
pub struct FileGstInput {
    pub period_start: String,
    pub period_end: String,
    pub due_date: String,
}

pub async fn post_file_gst(
    State(state): State<AppState>,
    Json(body): Json<FileGstInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    match file_gst_return(&conn, &body.period_start, &body.period_end, &body.due_date) {
        Ok(v) => (StatusCode::CREATED, Json(v)),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e),
    }
}

pub async fn list_filed_gst(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, period_start, period_end, due_date, box5_total_sales, box6_zero_rated, box7_net_sales, box8_gst_collected, box11_total_purchases, box13_gst_credit, box15_net_gst, status, filed_at FROM gst_returns ORDER BY period_end DESC")
        .unwrap();
    let list: Vec<Value> = stmt
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "period_start": r.get::<_, String>(1)?,
                "period_end": r.get::<_, String>(2)?,
                "due_date": r.get::<_, String>(3)?,
                "box5_total_sales": r.get::<_, f64>(4)?,
                "box6_zero_rated": r.get::<_, f64>(5)?,
                "box7_net_sales": r.get::<_, f64>(6)?,
                "box8_gst_collected": r.get::<_, f64>(7)?,
                "box11_total_purchases": r.get::<_, f64>(8)?,
                "box13_gst_credit": r.get::<_, f64>(9)?,
                "box15_net_gst": r.get::<_, f64>(10)?,
                "status": r.get::<_, String>(11)?,
                "filed_at": r.get::<_, Option<String>>(12)?,
            }))
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

pub async fn export_report_csv(
    State(state): State<AppState>,
    Query(q): Query<DateRangeQuery>,
) -> Response {
    let conn = state.db.lock().unwrap();
    let rname = q.report.as_deref().unwrap_or("trial-balance");
    let from = q.from.unwrap_or_else(default_from);
    let to = q.to.unwrap_or_else(today_str);

    let mut csv_out = String::new();
    match rname {
        "profit-and-loss" => {
            csv_out.push_str("Section,Code,Account,Amount\n");
            if let Ok(v) = profit_and_loss(&conn, &from, &to) {
                for (sec, key) in [
                    ("Trading Income", "trading_income"),
                    ("Cost of Sales", "cost_of_sales"),
                    ("Other Income", "other_income"),
                    ("Operating Expenses", "operating_expenses"),
                ] {
                    if let Some(arr) = v[key].as_array() {
                        for row in arr {
                            csv_out.push_str(&format!(
                                "{},{},\"{}\",{:.2}\n",
                                sec,
                                row["code"].as_str().unwrap_or(""),
                                row["name"].as_str().unwrap_or(""),
                                row["amount"].as_f64().unwrap_or(0.0)
                            ));
                        }
                    }
                }
                csv_out.push_str(&format!("Summary,,Net Profit,{:.2}\n", v["net_profit"].as_f64().unwrap_or(0.0)));
            }
        }
        "balance-sheet" => {
            csv_out.push_str("Section,Code,Account,Amount\n");
            if let Ok(v) = balance_sheet(&conn, &to) {
                for (sec, key) in [
                    ("Bank", "bank"),
                    ("Current Assets", "current_assets"),
                    ("Fixed Assets", "fixed_assets"),
                    ("Current Liabilities", "current_liabilities"),
                    ("Non-Current Liabilities", "non_current_liabilities"),
                    ("Equity", "equity"),
                ] {
                    if let Some(arr) = v[key].as_array() {
                        for row in arr {
                            csv_out.push_str(&format!(
                                "{},{},\"{}\",{:.2}\n",
                                sec,
                                row["code"].as_str().unwrap_or(""),
                                row["name"].as_str().unwrap_or(""),
                                row["amount"].as_f64().unwrap_or(0.0)
                            ));
                        }
                    }
                }
            }
        }
        _ => {
            csv_out.push_str("Code,Account,Type,YTD Debit,YTD Credit\n");
            if let Ok(v) = trial_balance(&conn, &to) {
                if let Some(arr) = v["rows"].as_array() {
                    for row in arr {
                        csv_out.push_str(&format!(
                            "{},\"{}\",{},{:.2},{:.2}\n",
                            row["code"].as_str().unwrap_or(""),
                            row["name"].as_str().unwrap_or(""),
                            row["account_type"].as_str().unwrap_or(""),
                            row["ytd_debit"].as_f64().unwrap_or(0.0),
                            row["ytd_credit"].as_f64().unwrap_or(0.0)
                        ));
                    }
                }
            }
        }
    }

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{rname}-{to}.csv\""))
        .body(Body::from(csv_out))
        .unwrap()
}
