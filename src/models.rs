use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Organisation {
    pub id: String,
    pub name: String,
    pub legal_name: String,
    pub short_code: String,
    pub country_code: String,
    pub base_currency: String,
    pub tax_number: String,
    pub registration_number: String,
    pub financial_year_end_day: i32,
    pub financial_year_end_month: i32,
    pub sales_tax_basis: String,
    pub sales_tax_period: String,
    pub line_amount_types: String,
    pub lock_date: Option<String>,
    pub period_lock_date: Option<String>,
    pub address: String,
    pub phone: String,
    pub email: String,
    pub website: String,
    pub is_demo: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub code: String,
    pub name: String,
    pub account_type: String,
    pub account_class: String,
    pub status: String,
    pub description: String,
    pub tax_type: String,
    pub enable_payments: bool,
    pub show_in_expense_claims: bool,
    pub bank_account_number: String,
    pub bank_account_type: String,
    pub currency_code: String,
    pub is_system: bool,
    pub watchlist: bool,
    pub ytd_balance: f64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxRate {
    pub tax_type: String,
    pub name: String,
    pub rate: f64,
    pub status: String,
    pub can_apply_to_assets: bool,
    pub can_apply_to_equity: bool,
    pub can_apply_to_expenses: bool,
    pub can_apply_to_liabilities: bool,
    pub can_apply_to_revenue: bool,
    pub report_tax_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Currency {
    pub code: String,
    pub description: String,
    pub rate_to_base: f64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackingOption {
    pub id: String,
    pub category_id: String,
    pub name: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackingCategory {
    pub id: String,
    pub name: String,
    pub status: String,
    pub options: Vec<TrackingOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contact {
    pub id: String,
    pub contact_number: String,
    pub name: String,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub mobile: String,
    pub website: String,
    pub tax_number: String,
    pub bank_account_details: String,
    pub address_line1: String,
    pub city: String,
    pub region: String,
    pub postal_code: String,
    pub country: String,
    pub is_customer: bool,
    pub is_supplier: bool,
    pub status: String,
    pub default_currency: String,
    pub sales_default_account: String,
    pub purchases_default_account: String,
    pub payment_terms_days: i32,
    pub notes: String,
    pub ar_outstanding: f64,
    pub ar_overdue: f64,
    pub ap_outstanding: f64,
    pub ap_overdue: f64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub code: String,
    pub name: String,
    pub description: String,
    pub purchase_description: String,
    pub is_sold: bool,
    pub is_purchased: bool,
    pub is_tracked: bool,
    pub sale_price: f64,
    pub sale_account_code: String,
    pub sale_tax_type: String,
    pub purchase_price: f64,
    pub purchase_account_code: String,
    pub purchase_tax_type: String,
    pub inventory_asset_account_code: String,
    pub cogs_account_code: String,
    pub qty_on_hand: f64,
    pub total_cost_pool: f64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentLineInput {
    #[serde(default)]
    pub item_code: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_one")]
    pub quantity: f64,
    #[serde(default)]
    pub unit_amount: f64,
    #[serde(default)]
    pub discount_rate: f64,
    #[serde(default = "default_sales_acc")]
    pub account_code: String,
    #[serde(default = "default_tax_type")]
    pub tax_type: String,
    #[serde(default)]
    pub tracking_option_id: String,
}

fn default_one() -> f64 { 1.0 }
fn default_sales_acc() -> String { "200".into() }
fn default_tax_type() -> String { "OUTPUT2".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceLine {
    pub id: String,
    pub invoice_id: String,
    pub sort_order: i32,
    pub item_code: String,
    pub description: String,
    pub quantity: f64,
    pub unit_amount: f64,
    pub discount_rate: f64,
    pub account_code: String,
    pub tax_type: String,
    pub tax_amount: f64,
    pub line_amount: f64,
    pub tracking_option_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invoice {
    pub id: String,
    pub invoice_type: String,
    pub invoice_number: String,
    pub reference: String,
    pub contact_id: String,
    pub contact_name: String,
    pub date: String,
    pub due_date: String,
    pub status: String,
    pub line_amount_types: String,
    pub currency_code: String,
    pub currency_rate: f64,
    pub sub_total: f64,
    pub total_tax: f64,
    pub total: f64,
    pub amount_paid: f64,
    pub amount_credited: f64,
    pub amount_due: f64,
    pub sent_to_contact: bool,
    pub branding_theme_id: String,
    pub journal_id: Option<String>,
    pub notes: String,
    pub lines: Vec<InvoiceLine>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepeatingInvoice {
    pub id: String,
    pub invoice_type: String,
    pub contact_id: String,
    pub contact_name: String,
    pub reference: String,
    pub period_unit: String,
    pub period_interval: i32,
    pub next_scheduled_date: String,
    pub due_date_days: i32,
    pub end_date: Option<String>,
    pub status: String,
    pub line_amount_types: String,
    pub currency_code: String,
    pub lines: Vec<DocumentLineInput>,
    pub total: f64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditNote {
    pub id: String,
    pub credit_note_type: String,
    pub credit_note_number: String,
    pub reference: String,
    pub contact_id: String,
    pub contact_name: String,
    pub date: String,
    pub status: String,
    pub line_amount_types: String,
    pub currency_code: String,
    pub currency_rate: f64,
    pub sub_total: f64,
    pub total_tax: f64,
    pub total: f64,
    pub remaining_credit: f64,
    pub journal_id: Option<String>,
    pub lines: Vec<DocumentLineInput>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quote {
    pub id: String,
    pub quote_number: String,
    pub reference: String,
    pub title: String,
    pub summary: String,
    pub terms: String,
    pub contact_id: String,
    pub contact_name: String,
    pub date: String,
    pub expiry_date: String,
    pub status: String,
    pub line_amount_types: String,
    pub currency_code: String,
    pub sub_total: f64,
    pub total_tax: f64,
    pub total: f64,
    pub lines: Vec<DocumentLineInput>,
    pub converted_invoice_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseOrder {
    pub id: String,
    pub po_number: String,
    pub reference: String,
    pub contact_id: String,
    pub contact_name: String,
    pub date: String,
    pub delivery_date: String,
    pub delivery_address: String,
    pub attention_to: String,
    pub status: String,
    pub line_amount_types: String,
    pub currency_code: String,
    pub sub_total: f64,
    pub total_tax: f64,
    pub total: f64,
    pub lines: Vec<DocumentLineInput>,
    pub converted_bill_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payment {
    pub id: String,
    pub invoice_id: String,
    pub invoice_number: String,
    pub contact_name: String,
    pub bank_account_code: String,
    pub date: String,
    pub amount: f64,
    pub currency_rate: f64,
    pub reference: String,
    pub payment_type: String,
    pub status: String,
    pub batch_payment_id: Option<String>,
    pub is_reconciled: bool,
    pub journal_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankTransaction {
    pub id: String,
    pub transaction_type: String,
    pub bank_account_code: String,
    pub contact_id: Option<String>,
    pub contact_name: String,
    pub date: String,
    pub reference: String,
    pub status: String,
    pub line_amount_types: String,
    pub currency_code: String,
    pub sub_total: f64,
    pub total_tax: f64,
    pub total: f64,
    pub is_reconciled: bool,
    pub lines: Vec<DocumentLineInput>,
    pub journal_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankTransfer {
    pub id: String,
    pub from_bank_account_code: String,
    pub to_bank_account_code: String,
    pub date: String,
    pub amount: f64,
    pub reference: String,
    pub is_reconciled: bool,
    pub journal_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankStatementLine {
    pub id: String,
    pub bank_account_code: String,
    pub date: String,
    pub amount: f64,
    pub payee: String,
    pub description: String,
    pub reference: String,
    pub cheque_number: String,
    pub status: String,
    pub matched_entity_type: Option<String>,
    pub matched_entity_id: Option<String>,
    pub discussion_note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankRule {
    pub id: String,
    pub name: String,
    pub rule_type: String,
    pub bank_account_code: String,
    pub match_field: String,
    pub match_operator: String,
    pub match_value: String,
    pub contact_id: Option<String>,
    pub contact_name: String,
    pub account_code: String,
    pub tax_type: String,
    pub description_template: String,
    pub priority: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalLine {
    pub id: String,
    pub journal_id: String,
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    pub description: String,
    pub debit: f64,
    pub credit: f64,
    pub net_amount: f64,
    pub gross_amount: f64,
    pub tax_amount: f64,
    pub tax_type: String,
    pub tracking_option_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Journal {
    pub id: String,
    pub journal_number: i64,
    pub journal_date: String,
    pub source_type: String,
    pub source_id: String,
    pub reference: String,
    pub narration: String,
    pub lines: Vec<JournalLine>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualJournalLineInput {
    pub account_code: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub debit: f64,
    #[serde(default)]
    pub credit: f64,
    #[serde(default = "default_none_tax")]
    pub tax_type: String,
    #[serde(default)]
    pub tracking_option_id: String,
}

fn default_none_tax() -> String { "NONE".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualJournal {
    pub id: String,
    pub narration: String,
    pub date: String,
    pub status: String,
    pub line_amount_types: String,
    pub show_on_cash_basis: bool,
    pub auto_reverse_date: Option<String>,
    pub lines: Vec<ManualJournalLineInput>,
    pub journal_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenseClaim {
    pub id: String,
    pub claimant_name: String,
    pub contact_id: Option<String>,
    pub date: String,
    pub due_date: String,
    pub description: String,
    pub account_code: String,
    pub tax_type: String,
    pub sub_total: f64,
    pub total_tax: f64,
    pub total: f64,
    pub status: String,
    pub receipt_file_id: Option<String>,
    pub journal_id: Option<String>,
    pub payment_journal_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixedAsset {
    pub id: String,
    pub asset_number: String,
    pub name: String,
    pub asset_type: String,
    pub purchase_date: String,
    pub purchase_price: f64,
    pub residual_value: f64,
    pub depreciation_method: String,
    pub depreciation_rate: f64,
    pub effective_life_years: f64,
    pub asset_account_code: String,
    pub accum_dep_account_code: String,
    pub dep_expense_account_code: String,
    pub accumulated_depreciation: f64,
    pub book_value: f64,
    pub last_depreciation_date: Option<String>,
    pub disposal_date: Option<String>,
    pub disposal_price: Option<f64>,
    pub status: String,
    pub serial_number: String,
    pub warranty_expiry: String,
    pub description: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub contact_id: Option<String>,
    pub contact_name: String,
    pub status: String,
    pub estimate_amount: f64,
    pub deadline: String,
    pub currency_code: String,
    pub total_invoiced: f64,
    pub total_time_minutes: i64,
    pub total_time_amount: f64,
    pub total_expense_amount: f64,
    pub notes: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTask {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub charge_type: String,
    pub rate: f64,
    pub estimated_minutes: i32,
    pub logged_minutes: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTimeEntry {
    pub id: String,
    pub project_id: String,
    pub task_id: String,
    pub task_name: String,
    pub user_name: String,
    pub date: String,
    pub duration_minutes: i32,
    pub description: String,
    pub status: String,
    pub invoice_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectExpense {
    pub id: String,
    pub project_id: String,
    pub description: String,
    pub date: String,
    pub cost_amount: f64,
    pub charge_amount: f64,
    pub status: String,
    pub invoice_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Employee {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub job_title: String,
    pub start_date: String,
    pub tax_code: String,
    pub ird_number: String,
    pub bank_account: String,
    pub pay_frequency: String,
    pub salary_annual: f64,
    pub hourly_rate: f64,
    pub hours_per_week: f64,
    pub kiwisaver_employee_rate: f64,
    pub kiwisaver_employer_rate: f64,
    pub annual_leave_balance_hours: f64,
    pub sick_leave_balance_hours: f64,
    pub status: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payslip {
    pub id: String,
    pub pay_run_id: String,
    pub employee_id: String,
    pub employee_name: String,
    pub ordinary_hours: f64,
    pub gross_earnings: f64,
    pub paye_tax: f64,
    pub acc_levy: f64,
    pub kiwisaver_employee: f64,
    pub kiwisaver_employer: f64,
    pub other_deductions: f64,
    pub reimbursements: f64,
    pub net_pay: f64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayRun {
    pub id: String,
    pub pay_frequency: String,
    pub period_start: String,
    pub period_end: String,
    pub payment_date: String,
    pub status: String,
    pub total_gross: f64,
    pub total_paye: f64,
    pub total_kiwisaver_emp: f64,
    pub total_kiwisaver_er: f64,
    pub total_net: f64,
    pub journal_id: Option<String>,
    pub payslips: Vec<Payslip>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaveRequest {
    pub id: String,
    pub employee_id: String,
    pub employee_name: String,
    pub leave_type: String,
    pub start_date: String,
    pub end_date: String,
    pub hours: f64,
    pub status: String,
    pub description: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timesheet {
    pub id: String,
    pub employee_id: String,
    pub employee_name: String,
    pub period_start: String,
    pub period_end: String,
    pub hours: f64,
    pub status: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GstReturn {
    pub id: String,
    pub period_start: String,
    pub period_end: String,
    pub due_date: String,
    pub box5_total_sales: f64,
    pub box6_zero_rated: f64,
    pub box7_net_sales: f64,
    pub box8_gst_collected: f64,
    pub box11_total_purchases: f64,
    pub box13_gst_credit: f64,
    pub box15_net_gst: f64,
    pub status: String,
    pub filed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileFolder {
    pub id: String,
    pub name: String,
    pub is_inbox: bool,
    pub file_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredFile {
    pub id: String,
    pub folder_id: String,
    pub name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub linked_entity_type: String,
    pub linked_entity_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub action: String,
    pub details: String,
    pub user_name: String,
    pub created_at: String,
}
