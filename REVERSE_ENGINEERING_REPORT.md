# Reverse Engineering Report: `xero.com` -> Locally Hosted Rust (`xero-rs`)

This report separates **observed REA runtime/static evidence**, **official published Xero OpenAPI contracts**, **implementation design choices**, and **unresolved unknowns / limitations**.

---

## 1. Observed REA Evidence

Captured using REA CLI v7.0.0 (`rea capture-browser-scenario` launching local Chromium 158.0.8127.108):

| Target URL | REA Evidence ID | Saved Bundle | Key Observations |
| --- | --- | --- | --- |
| `https://www.xero.com/accounting-software/` (redirected to `/nz/accounting-software/`) | `ev_b0dc976c1d0eec6db63dbcb5e907eeb8f36db51a2b6b49a4b4eacc5d39142f79` (summary `ev_5990bdc2f43b185423bc6ea2f09710da00004a29ca1e0f9170743595ff50b66c`) | `rea-evidence/xero-public-bundle.json` | 114 network transactions across 18 origins (`www.xero.com`, `login.xero.com`, `apps.xero.com`, `developer.xero.com`, `central.xero.com`, Stripe, LaunchDarkly, New Relic, OneTrust). Region auto-resolved to New Zealand (NZD). |
| `https://www.xero.com/nz/accounting-software/all-features/` | `ev_27d67391943a3b7a36a0040e3925792e4e38598975436bbdd331ae8ed014706a` | `rea-evidence/xero-features-bundle.json` | Extracted complete official 22-item Xero product feature catalog: Accounting dashboard, Online invoicing, Accept payments, Bank connections, Bank reconciliation, Pay bills, Quotes, Purchase orders, Claim expenses, Manage Xero contacts, Inventory, Reporting, GST returns, Payroll, Track projects, Manage fixed assets, Multi-currency accounting, Online file storage, Analytics, Integrate apps, Jax, and Mobile accounting app. |

### Limitations & Unknowns of Live Capture
- **Authenticated web application (`go.xero.com`)**: Not observed via REA because no authenticated browser session, CDP endpoint, HAR/SAZ capture, or Xero credentials were supplied. Internal undocumented private RPC endpoints behind `go.xero.com` remain **unknown**.
- **Public marketing vs. app runtime**: Live REA captures observed public `www.xero.com` pages and navigation links, not authenticated Xero SPA bundles or internal database schemas.

---

## 2. Official Xero OpenAPI 3.0 Specifications Inspected

To ground exact resource schemas, enums, statuses, and endpoint contracts without guessing, the following official specifications from `XeroAPI/Xero-OpenAPI` were inspected locally in `rea-evidence/openapi/`:

- `xero_accounting.yaml` (138 paths) — Accounts, Invoices, Bills, Contacts, ContactGroups, BankTransactions, BankTransfers, Payments, BatchPayments, CreditNotes, Quotes, PurchaseOrders, RepeatingInvoices, Items, ManualJournals, Journals, ExpenseClaims, TaxRates, TrackingCategories, Currencies, Budgets, BrandingThemes, Organisation, Reports (`ProfitAndLoss`, `BalanceSheet`, `TrialBalance`, `BankSummary`, `AgedReceivablesByContact`, `AgedPayablesByContact`, `ExecutiveSummary`, `BudgetSummary`).
- `xero_assets.yaml` (4 paths) — Fixed Assets, AssetTypes, Depreciation settings.
- `xero-projects.yaml` (7 paths) — Projects, Tasks, Time Entries, Project Users.
- `xero_files.yaml` (11 paths) — Files, Folders, Inbox, Content, Associations.
- `xero-payroll-nz.yaml` (46 paths) — NZ Employees, Tax, Leave, Timesheets, PayRuns, PaySlips, EarningsRates, Superannuations (KiwiSaver).

---

## 3. Locally Hosted Rust Implementation (`xero-rs`) — Design Choices vs. Observed Behavior

Because `xero-rs` is a clean-room locally hosted Rust reconstruction designed to run completely offline with zero cloud dependencies:

- **Backend**: Rust (`axum` 0.8 + `tokio` + bundled `rusqlite` SQLite in WAL mode), single self-contained binary embedding all static SPA assets.
- **Double-Entry General Ledger (`src/ledger.rs`)**: Every financial mutation (Invoices, Bills, Payments, Batch Payments, Credit Notes, Bank Transactions, Bank Transfers, Manual Journals, Expense Claims, Tracked Inventory COGS, Fixed Asset Depreciation, NZ Payroll Runs, Void Reversals) posts a validated balanced double-entry journal (`SUM(debits) == SUM(credits)`). Lock-date enforcement prevents backdated postings on or before the configured lock date.
- **NZ Payroll Engine (`src/payroll.rs`)**: Implements 2025/2026 NZ IRD progressive income tax brackets (`10.5%`, `17.5%`, `30%`, `33%`, `39%`), Secondary tax codes (`S`, `SH`, `ST`, `SA`), NZ ACC Earner Levy (`1.60%` capped at `$142,283/yr`), and KiwiSaver employee/employer contributions.
- **Bank Reconciliation (`src/routes/banking.rs`)**: Live cloud bank feeds (Yodlee/Akahu/direct feeds) are replaced by local CSV bank statement import + a built-in bank feed simulator, paired with Xero's 2-column Match / Create / Transfer / Discuss workbench and automated Bank Rules engine.
- **JAX Assistant (`src/routes/modules.rs`)**: Xero's cloud AI assistant is implemented as a zero-dependency local natural-language query engine running directly against your SQLite general ledger.
- **Xero OpenAPI Compatibility (`src/routes/xero_compat.rs`)**: Exposes PascalCase canonical Xero envelopes under `/api.xro/2.0/*`, `/assets.xro/1.0/*`, `/projects.xro/2.0/*`, `/payroll.xro/2.0/*`, and `/files.xro/1.0/*`.
