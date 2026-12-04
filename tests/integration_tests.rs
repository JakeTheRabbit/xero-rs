use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::path::PathBuf;
use tower::ServiceExt;
use xero_rs::db::AppState;
use xero_rs::routes::build_router;
use xero_rs::seed::seed_if_empty;

fn make_test_app() -> axum::Router {
    let tmp = std::env::temp_dir().join(format!("xero_rs_test_{}", uuid::Uuid::new_v4()));
    let state = AppState::new(":memory:", PathBuf::from(tmp)).expect("in-memory db");
    {
        let conn = state.db.lock().unwrap();
        seed_if_empty(&conn).expect("seed");
    }
    build_router(state)
}

async fn req_json(app: &axum::Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let req = if let Some(b) = body {
        builder = builder.header("content-type", "application/json");
        builder.body(Body::from(b.to_string())).unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes).to_string() }));
    (status, val)
}

#[tokio::test]
async fn test_seeded_double_entry_invariants_and_reports() {
    let app = make_test_app();

    // 1. Trial Balance must be strictly balanced (Total Debits == Total Credits)
    let (st, tb) = req_json(&app, "GET", "/api/reports/trial-balance", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tb["balanced"], json!(true), "Trial balance must balance: {tb}");
    assert!((tb["total_debit"].as_f64().unwrap() - tb["total_credit"].as_f64().unwrap()).abs() < 0.02);

    // 2. Balance Sheet must satisfy Assets - Liabilities == Equity (including Current Year Earnings)
    let (st, bs) = req_json(&app, "GET", "/api/reports/balance-sheet", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(bs["balanced"], json!(true), "Balance sheet must balance: {bs}");

    // 3. Profit & Loss has real seeded revenue & expenses
    let (st, pnl) = req_json(&app, "GET", "/api/reports/profit-and-loss", None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(pnl["total_trading_income"].as_f64().unwrap() > 0.0);

    // 4. GST Return calculates non-zero NZ GST
    let (st, gst) = req_json(&app, "GET", "/api/reports/gst-return", None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(gst["box8_gst_collected"].as_f64().unwrap() > 0.0);
    assert!(gst["box13_gst_credit"].as_f64().unwrap() > 0.0);
}

#[tokio::test]
async fn test_invoice_inventory_payment_and_bank_reconciliation() {
    let app = make_test_app();

    // Get first contact & tracked item initial qty
    let (_, contacts) = req_json(&app, "GET", "/api/contacts", None).await;
    let contact_id = contacts[0]["id"].as_str().unwrap().to_string();

    let (_, items_before) = req_json(&app, "GET", "/api/items", None).await;
    let gb_before = items_before
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == "GB1-WHITE")
        .unwrap()["qty_on_hand"]
        .as_f64()
        .unwrap();

    // Create & immediately authorise an invoice selling 10 tracked Golf Balls
    let (st, inv) = req_json(
        &app,
        "POST",
        "/api/invoices",
        Some(json!({
            "invoice_type": "ACCREC",
            "contact_id": contact_id,
            "date": "2026-12-04",
            "due_date": "2026-12-24",
            "status": "AUTHORISED",
            "line_amount_types": "Exclusive",
            "lines": [{
                "item_code": "GB1-WHITE",
                "description": "Golf Balls - White Single",
                "quantity": 10.0,
                "unit_amount": 45.0,
                "account_code": "200",
                "tax_type": "OUTPUT2"
            }]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(inv["sub_total"], json!(450.0));
    assert_eq!(inv["total_tax"], json!(67.5));
    assert_eq!(inv["total"], json!(517.5));

    // Verify tracked inventory decremented by 10
    let (_, items_after) = req_json(&app, "GET", "/api/items", None).await;
    let gb_after = items_after
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == "GB1-WHITE")
        .unwrap()["qty_on_hand"]
        .as_f64()
        .unwrap();
    assert!((gb_before - gb_after - 10.0).abs() < 0.01);

    // Record payment on the invoice
    let inv_id = inv["id"].as_str().unwrap();
    let (st, _) = req_json(
        &app,
        "POST",
        "/api/payments",
        Some(json!({
            "invoice_id": inv_id,
            "bank_account_code": "090",
            "date": "2026-12-04",
            "amount": 517.5,
            "reference": "TEST-PAY"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (_, inv_paid) = req_json(&app, "GET", &format!("/api/invoices/{inv_id}"), None).await;
    assert_eq!(inv_paid["status"], json!("PAID"));
    assert_eq!(inv_paid["amount_due"], json!(0.0));

    // Bank Reconciliation: verify suggested match exists for seeded City Limousines invoice & reconcile it
    let (st, recon) = req_json(&app, "GET", "/api/banking/090/reconcile-items", None).await;
    assert_eq!(st, StatusCode::OK);
    let first_match = recon["unreconciled"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| !r["suggested_match"].is_null())
        .expect("Should find an automatic invoice/bill match");
    let stmt_id = first_match["statement_line"]["id"].as_str().unwrap();
    let matched_inv_id = first_match["suggested_match"]["invoice_id"].as_str().unwrap();

    let (st, _) = req_json(
        &app,
        "POST",
        "/api/banking/reconcile/match",
        Some(json!({ "statement_line_id": stmt_id, "invoice_id": matched_inv_id })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Confirm Trial Balance & Balance Sheet are still 100% balanced after all mutations
    let (_, tb) = req_json(&app, "GET", "/api/reports/trial-balance", None).await;
    assert_eq!(tb["balanced"], json!(true));
    let (_, bs) = req_json(&app, "GET", "/api/reports/balance-sheet", None).await;
    assert_eq!(bs["balanced"], json!(true));
}

#[tokio::test]
async fn test_quotes_assets_projects_payroll_and_xero_openapi_compat() {
    let app = make_test_app();

    // 1. Convert seeded Quote -> Invoice
    let (_, quotes) = req_json(&app, "GET", "/api/quotes", None).await;
    let qid = quotes[0]["id"].as_str().unwrap();
    let (st, conv_inv) = req_json(&app, "POST", &format!("/api/quotes/{qid}/convert"), None).await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(conv_inv["status"], json!("DRAFT"));

    // 2. Run Fixed Asset Monthly Depreciation
    let (st, dep) = req_json(
        &app,
        "POST",
        "/api/fixed-assets/run-depreciation",
        Some(json!({ "to_date": "2026-12-04", "months": 1.0 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(dep["depreciated_assets"].as_i64().unwrap() >= 2);
    assert!(dep["total_depreciation"].as_f64().unwrap() > 0.0);

    // 3. Invoice unbilled work on seeded Project
    let (_, projects) = req_json(&app, "GET", "/api/projects", None).await;
    let pid = projects[0]["id"].as_str().unwrap();
    let (st, pinv) = req_json(&app, "POST", &format!("/api/projects/{pid}/invoice"), None).await;
    assert_eq!(st, StatusCode::CREATED);
    assert!(pinv["total"].as_f64().unwrap() > 0.0);

    // 4. Post the seeded Draft Pay Run (NZ PAYE + ACC + KiwiSaver)
    let (_, pay_runs) = req_json(&app, "GET", "/api/payroll/pay-runs", None).await;
    let draft_pr = pay_runs
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["status"] == "DRAFT")
        .expect("Seeded draft pay run");
    let prid = draft_pr["id"].as_str().unwrap();
    let (st, posted) = req_json(&app, "POST", &format!("/api/payroll/pay-runs/{prid}/post"), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(posted["status"], json!("POSTED"));

    // 5. Verify Xero OpenAPI v2.0 compatibility endpoints return canonical Xero envelopes
    for endpoint in [
        "/api.xro/2.0/Organisation",
        "/api.xro/2.0/Accounts",
        "/api.xro/2.0/Contacts",
        "/api.xro/2.0/Invoices",
        "/api.xro/2.0/Items",
        "/api.xro/2.0/Reports/ProfitAndLoss",
        "/api.xro/2.0/Reports/BalanceSheet",
        "/api.xro/2.0/Reports/TrialBalance",
    ] {
        let (st, body) = req_json(&app, "GET", endpoint, None).await;
        assert_eq!(st, StatusCode::OK, "Failed {endpoint}");
        assert_eq!(body["Status"], json!("OK"), "Bad envelope on {endpoint}");
    }

    // 6. Verify JAX Local Assistant responds cleanly
    let (st, jax) = req_json(&app, "POST", "/api/jax/query", Some(json!({ "prompt": "What is my cash balance?" }))).await;
    assert_eq!(st, StatusCode::OK);
    assert!(jax["answer"].as_str().unwrap().contains("Total cash"));

    // 7. Final Trial Balance & Balance Sheet invariant check
    let (_, tb) = req_json(&app, "GET", "/api/reports/trial-balance", None).await;
    assert_eq!(tb["balanced"], json!(true));
    let (_, bs) = req_json(&app, "GET", "/api/reports/balance-sheet", None).await;
    assert_eq!(bs["balanced"], json!(true));
}
