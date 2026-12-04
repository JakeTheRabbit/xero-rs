pub mod accounting;
pub mod banking;
pub mod modules;
pub mod reports;
pub mod xero_compat;

use crate::db::AppState;
use axum::{
    Router,
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post, put},
};
use tower_http::cors::CorsLayer;

const INDEX_HTML: &str = include_str!("../../static/index.html");
const STYLES_CSS: &str = include_str!("../../static/styles.css");
const APP_JS: &str = include_str!("../../static/app.js");
const VIEWS_CORE_JS: &str = include_str!("../../static/views-core.js");
const VIEWS_BANKING_JS: &str = include_str!("../../static/views-banking.js");
const VIEWS_MODULES_JS: &str = include_str!("../../static/views-modules.js");

async fn serve_index() -> impl IntoResponse {
    Html(INDEX_HTML)
}

async fn serve_asset(content: &'static str, mime: &'static str) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .body(axum::body::Body::from(content))
        .unwrap()
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        // Embedded Frontend SPA
        .route("/", get(serve_index))
        .route("/styles.css", get(|| serve_asset(STYLES_CSS, "text/css; charset=utf-8")))
        .route("/app.js", get(|| serve_asset(APP_JS, "application/javascript; charset=utf-8")))
        .route("/views-core.js", get(|| serve_asset(VIEWS_CORE_JS, "application/javascript; charset=utf-8")))
        .route("/views-banking.js", get(|| serve_asset(VIEWS_BANKING_JS, "application/javascript; charset=utf-8")))
        .route("/views-modules.js", get(|| serve_asset(VIEWS_MODULES_JS, "application/javascript; charset=utf-8")))
        // Dashboard, Search & JAX Assistant
        .route("/api/dashboard", get(modules::get_dashboard))
        .route("/api/search", get(modules::global_search))
        .route("/api/jax/query", post(modules::jax_assistant))
        // Organisation & Settings
        .route("/api/organisation", get(accounting::get_organisation).put(accounting::update_organisation))
        .route("/api/demo/reset", post(accounting::reset_demo_company))
        .route("/api/accounts", get(accounting::list_accounts).post(accounting::create_account))
        .route("/api/accounts/{id}", put(accounting::update_account))
        .route("/api/tax-rates", get(accounting::list_tax_rates).post(accounting::create_tax_rate))
        .route("/api/currencies", get(accounting::list_currencies).post(accounting::upsert_currency))
        .route("/api/tracking-categories", get(accounting::list_tracking_categories).post(accounting::create_tracking_category))
        .route("/api/tracking-categories/{id}/options", post(accounting::create_tracking_option))
        .route("/api/branding-themes", get(accounting::list_branding_themes))
        .route("/api/budgets", post(accounting::upsert_budget))
        .route("/api/history", get(accounting::list_history))
        .route("/api/webhooks", get(accounting::list_webhooks).post(accounting::create_webhook))
        // Contacts & Items
        .route("/api/contacts", get(accounting::list_contacts).post(accounting::create_contact))
        .route("/api/contacts/{id}", get(accounting::get_contact_detail))
        .route("/api/contact-groups", get(accounting::list_contact_groups).post(accounting::create_contact_group))
        .route("/api/items", get(accounting::list_items).post(accounting::create_item))
        .route("/api/items/{id}/adjust", post(accounting::adjust_inventory))
        // Invoices, Bills, Payments, Credit Notes, Quotes, Purchase Orders, Repeating
        .route("/api/invoices", get(accounting::list_invoices).post(accounting::create_invoice))
        .route("/api/invoices/{id}", get(accounting::get_invoice))
        .route("/api/invoices/{id}/authorise", post(accounting::authorise_invoice))
        .route("/api/invoices/{id}/void", post(accounting::void_invoice))
        .route("/api/invoices/{id}/send", post(accounting::mark_invoice_sent))
        .route("/api/payments", get(accounting::list_payments).post(accounting::create_payment))
        .route("/api/batch-payments", post(accounting::create_batch_payment))
        .route("/api/credit-notes", get(accounting::list_credit_notes).post(accounting::create_credit_note))
        .route("/api/credit-notes/{id}/allocate", post(accounting::allocate_credit_note))
        .route("/api/quotes", get(accounting::list_quotes).post(accounting::create_quote))
        .route("/api/quotes/{id}/status", put(accounting::update_quote_status))
        .route("/api/quotes/{id}/convert", post(accounting::convert_quote_to_invoice))
        .route("/api/purchase-orders", get(accounting::list_purchase_orders).post(accounting::create_purchase_order))
        .route("/api/purchase-orders/{id}/convert", post(accounting::convert_po_to_bill))
        .route("/api/repeating-invoices", get(accounting::list_repeating_invoices).post(accounting::create_repeating_invoice))
        .route("/api/repeating-invoices/{id}/generate", post(accounting::generate_from_repeating))
        // Journals & Expense Claims
        .route("/api/manual-journals", get(accounting::list_manual_journals).post(accounting::create_manual_journal))
        .route("/api/journals", get(accounting::list_journals))
        .route("/api/expense-claims", get(accounting::list_expense_claims).post(accounting::create_expense_claim))
        .route("/api/expense-claims/{id}/approve", post(accounting::approve_expense_claim))
        .route("/api/expense-claims/{id}/pay", post(accounting::pay_expense_claim))
        // Banking & Reconciliation
        .route("/api/banking/accounts", get(banking::list_bank_accounts))
        .route("/api/banking/{code}/reconcile-items", get(banking::get_reconcile_items))
        .route("/api/banking/{code}/import-csv", post(banking::import_bank_csv))
        .route("/api/banking/{code}/simulate-feed", post(banking::simulate_bank_feed))
        .route("/api/banking/reconcile/match", post(banking::reconcile_match))
        .route("/api/banking/reconcile/create", post(banking::reconcile_create))
        .route("/api/banking/reconcile/transfer", post(banking::reconcile_transfer))
        .route("/api/banking/statements/{id}/discuss", post(banking::discuss_statement_line))
        .route("/api/bank-rules", get(banking::list_bank_rules).post(banking::create_bank_rule))
        .route("/api/bank-rules/{id}", delete(banking::delete_bank_rule))
        .route("/api/bank-transactions", get(banking::list_bank_transactions).post(banking::create_bank_transaction))
        .route("/api/bank-transfers", get(banking::list_bank_transfers).post(banking::create_bank_transfer))
        // Fixed Assets
        .route("/api/fixed-assets", get(modules::list_fixed_assets).post(modules::create_fixed_asset))
        .route("/api/fixed-assets/{id}/register", post(modules::register_fixed_asset))
        .route("/api/fixed-assets/run-depreciation", post(modules::run_depreciation))
        // Projects
        .route("/api/projects", get(modules::list_projects).post(modules::create_project))
        .route("/api/projects/{id}", get(modules::get_project_detail))
        .route("/api/projects/{id}/tasks", post(modules::create_project_task))
        .route("/api/projects/{id}/time", post(modules::create_project_time))
        .route("/api/projects/{id}/expenses", post(modules::create_project_expense))
        .route("/api/projects/{id}/invoice", post(modules::invoice_project))
        // Payroll (NZ)
        .route("/api/payroll/employees", get(modules::list_employees).post(modules::create_employee))
        .route("/api/payroll/pay-runs", get(modules::list_pay_runs).post(modules::create_pay_run_handler))
        .route("/api/payroll/pay-runs/{id}/post", post(modules::post_pay_run_handler))
        .route("/api/payroll/leave", get(modules::list_leave_requests).post(modules::create_leave_request))
        .route("/api/payroll/leave/{id}/status", put(modules::update_leave_status))
        // Files Library
        .route("/api/files", get(modules::list_files_and_folders).post(modules::upload_file))
        .route("/api/files/{id}/content", get(modules::download_file))
        // Reports & GST
        .route("/api/reports/profit-and-loss", get(reports::get_profit_and_loss))
        .route("/api/reports/balance-sheet", get(reports::get_balance_sheet))
        .route("/api/reports/trial-balance", get(reports::get_trial_balance))
        .route("/api/reports/general-ledger", get(reports::get_general_ledger))
        .route("/api/reports/aged-receivables", get(reports::get_aged_receivables))
        .route("/api/reports/aged-payables", get(reports::get_aged_payables))
        .route("/api/reports/bank-summary", get(reports::get_bank_summary))
        .route("/api/reports/executive-summary", get(reports::get_executive_summary))
        .route("/api/reports/analytics", get(reports::get_analytics))
        .route("/api/reports/budget-variance", get(reports::get_budget_variance))
        .route("/api/reports/gst-return", get(reports::get_gst_preview))
        .route("/api/reports/gst-return/file", post(reports::post_file_gst))
        .route("/api/gst-returns", get(reports::list_filed_gst))
        .route("/api/reports/export-csv", get(reports::export_report_csv))
        // Official Xero OpenAPI Compatibility Layer (/api.xro/2.0/*, /assets.xro/1.0/*, /projects.xro/2.0/*, /payroll.xro/2.0/*, /files.xro/1.0/*)
        .route("/api.xro/2.0/Organisation", get(xero_compat::xero_get_organisation))
        .route("/api.xro/2.0/Accounts", get(xero_compat::xero_get_accounts))
        .route("/api.xro/2.0/Contacts", get(xero_compat::xero_get_contacts))
        .route("/api.xro/2.0/Invoices", get(xero_compat::xero_get_invoices))
        .route("/api.xro/2.0/Items", get(xero_compat::xero_get_items))
        .route("/api.xro/2.0/Reports/ProfitAndLoss", get(xero_compat::xero_get_report_pnl))
        .route("/api.xro/2.0/Reports/BalanceSheet", get(xero_compat::xero_get_report_bs))
        .route("/api.xro/2.0/Reports/TrialBalance", get(xero_compat::xero_get_report_tb))
        .route("/api.xro/2.0/Reports/BankSummary", get(xero_compat::xero_get_report_bank))
        .route("/api.xro/2.0/Reports/AgedReceivablesByContact", get(xero_compat::xero_get_report_ar))
        .route("/api.xro/2.0/Reports/AgedPayablesByContact", get(xero_compat::xero_get_report_ap))
        .route("/api.xro/2.0/Reports/ExecutiveSummary", get(xero_compat::xero_get_report_exec))
        .route("/assets.xro/1.0/Assets", get(modules::list_fixed_assets))
        .route("/projects.xro/2.0/Projects", get(modules::list_projects))
        .route("/payroll.xro/2.0/Employees", get(modules::list_employees))
        .route("/payroll.xro/2.0/PayRuns", get(modules::list_pay_runs))
        .route("/files.xro/1.0/Files", get(modules::list_files_and_folders))
        .layer(CorsLayer::permissive())
        .with_state(state)
}
