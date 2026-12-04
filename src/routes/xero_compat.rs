use crate::db::AppState;
use crate::ledger::now_iso;
use crate::reports::{aged_report, balance_sheet, bank_summary, executive_summary, profit_and_loss, today_str, trial_balance};
use crate::routes::accounting::{list_accounts_inner, list_contacts_inner, list_invoices_inner, list_items_inner};
use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use chrono::Utc;
use serde_json::{Value, json};
use uuid::Uuid;

fn xero_envelope(resource_key: &str, data: Value) -> (StatusCode, Json<Value>) {
    (
        StatusCode::OK,
        Json(json!({
            "Id": Uuid::new_v4().to_string(),
            "Status": "OK",
            "ProviderName": "xero-rs (Local Rust Xero Parity)",
            "DateTimeUTC": now_iso(),
            resource_key: data,
        })),
    )
}

pub async fn xero_get_organisation(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let org = conn.query_row(
        "SELECT id, name, legal_name, short_code, country_code, base_currency, tax_number, registration_number, financial_year_end_day, financial_year_end_month, sales_tax_basis, sales_tax_period FROM organisations LIMIT 1",
        [],
        |r| {
            Ok(json!({
                "OrganisationID": r.get::<_, String>(0)?,
                "Name": r.get::<_, String>(1)?,
                "LegalName": r.get::<_, String>(2)?,
                "ShortCode": r.get::<_, String>(3)?,
                "CountryCode": r.get::<_, String>(4)?,
                "BaseCurrency": r.get::<_, String>(5)?,
                "TaxNumber": r.get::<_, String>(6)?,
                "RegistrationNumber": r.get::<_, String>(7)?,
                "FinancialYearEndDay": r.get::<_, i32>(8)?,
                "FinancialYearEndMonth": r.get::<_, i32>(9)?,
                "SalesTaxBasis": r.get::<_, String>(10)?,
                "SalesTaxPeriod": r.get::<_, String>(11)?,
                "OrganisationStatus": "ACTIVE",
                "IsDemoCompany": true
            }))
        },
    ).unwrap_or(json!({}));
    xero_envelope("Organisations", json!([org]))
}

pub async fn xero_get_accounts(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let accs = list_accounts_inner(&conn).unwrap_or_default();
    let mapped: Vec<Value> = accs
        .into_iter()
        .map(|a| {
            json!({
                "AccountID": a.id,
                "Code": a.code,
                "Name": a.name,
                "Type": a.account_type,
                "Class": a.account_class,
                "Status": a.status,
                "Description": a.description,
                "TaxType": a.tax_type,
                "EnablePaymentsToAccount": a.enable_payments,
                "ShowInExpenseClaims": a.show_in_expense_claims,
                "BankAccountNumber": a.bank_account_number,
                "CurrencyCode": a.currency_code,
            })
        })
        .collect();
    xero_envelope("Accounts", json!(mapped))
}

pub async fn xero_get_contacts(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let contacts = list_contacts_inner(&conn, None).unwrap_or_default();
    let mapped: Vec<Value> = contacts
        .into_iter()
        .map(|c| {
            json!({
                "ContactID": c.id,
                "ContactNumber": c.contact_number,
                "ContactStatus": c.status,
                "Name": c.name,
                "FirstName": c.first_name,
                "LastName": c.last_name,
                "EmailAddress": c.email,
                "IsCustomer": c.is_customer,
                "IsSupplier": c.is_supplier,
                "DefaultCurrency": c.default_currency,
                "Balances": {
                    "AccountsReceivable": { "Outstanding": c.ar_outstanding, "Overdue": c.ar_overdue },
                    "AccountsPayable": { "Outstanding": c.ap_outstanding, "Overdue": c.ap_overdue }
                }
            })
        })
        .collect();
    xero_envelope("Contacts", json!(mapped))
}

pub async fn xero_get_invoices(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let invs = list_invoices_inner(&conn, None, None, None).unwrap_or_default();
    let mapped: Vec<Value> = invs
        .into_iter()
        .map(|i| {
            json!({
                "InvoiceID": i.id,
                "Type": i.invoice_type,
                "InvoiceNumber": i.invoice_number,
                "Reference": i.reference,
                "Contact": { "ContactID": i.contact_id, "Name": i.contact_name },
                "DateString": i.date,
                "DueDateString": i.due_date,
                "Status": i.status,
                "LineAmountTypes": i.line_amount_types,
                "CurrencyCode": i.currency_code,
                "SubTotal": i.sub_total,
                "TotalTax": i.total_tax,
                "Total": i.total,
                "AmountDue": i.amount_due,
                "AmountPaid": i.amount_paid,
                "AmountCredited": i.amount_credited,
                "LineItems": i.lines.into_iter().map(|l| json!({
                    "LineItemID": l.id,
                    "ItemCode": l.item_code,
                    "Description": l.description,
                    "Quantity": l.quantity,
                    "UnitAmount": l.unit_amount,
                    "AccountCode": l.account_code,
                    "TaxType": l.tax_type,
                    "TaxAmount": l.tax_amount,
                    "LineAmount": l.line_amount,
                })).collect::<Vec<_>>()
            })
        })
        .collect();
    xero_envelope("Invoices", json!(mapped))
}

pub async fn xero_get_items(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let items = list_items_inner(&conn).unwrap_or_default();
    let mapped: Vec<Value> = items
        .into_iter()
        .map(|i| {
            json!({
                "ItemID": i.id,
                "Code": i.code,
                "Name": i.name,
                "Description": i.description,
                "IsSold": i.is_sold,
                "IsPurchased": i.is_purchased,
                "IsTrackedAsInventory": i.is_tracked,
                "QuantityOnHand": i.qty_on_hand,
                "TotalCostPool": i.total_cost_pool,
                "SalesDetails": { "UnitPrice": i.sale_price, "AccountCode": i.sale_account_code, "TaxType": i.sale_tax_type },
                "PurchaseDetails": { "UnitPrice": i.purchase_price, "AccountCode": i.purchase_account_code, "TaxType": i.purchase_tax_type },
            })
        })
        .collect();
    xero_envelope("Items", json!(mapped))
}

pub async fn xero_get_report_pnl(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let to = today_str();
    let from = format!("{}-01-01", Utc::now().format("%Y"));
    let data = profit_and_loss(&conn, &from, &to).unwrap_or(json!({}));
    xero_envelope("Reports", json!([data]))
}

pub async fn xero_get_report_bs(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let data = balance_sheet(&conn, &today_str()).unwrap_or(json!({}));
    xero_envelope("Reports", json!([data]))
}

pub async fn xero_get_report_tb(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let data = trial_balance(&conn, &today_str()).unwrap_or(json!({}));
    xero_envelope("Reports", json!([data]))
}

pub async fn xero_get_report_bank(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let to = today_str();
    let from = format!("{}-01-01", Utc::now().format("%Y"));
    let data = bank_summary(&conn, &from, &to).unwrap_or(json!({}));
    xero_envelope("Reports", json!([data]))
}

pub async fn xero_get_report_ar(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let data = aged_report(&conn, "ACCREC", &today_str()).unwrap_or(json!({}));
    xero_envelope("Reports", json!([data]))
}

pub async fn xero_get_report_ap(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let data = aged_report(&conn, "ACCPAY", &today_str()).unwrap_or(json!({}));
    xero_envelope("Reports", json!([data]))
}

pub async fn xero_get_report_exec(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let data = executive_summary(&conn, &today_str()).unwrap_or(json!({}));
    xero_envelope("Reports", json!([data]))
}
