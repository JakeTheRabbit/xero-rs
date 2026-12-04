# `xero-rs` — Locally Hosted Xero Accounting Software in Rust

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![Database: SQLite](https://img.shields.io/badge/Database-Bundled%20SQLite-003B57.svg)](https://sqlite.org/)

A self-contained, zero-cloud-dependency, locally hosted Rust implementation of Xero accounting software featuring a real **double-entry general ledger**, bundled **SQLite (WAL)** persistence, an embedded **Xero XUI-styled web interface**, **NZ Payroll & IRD GST101A returns**, and **Xero OpenAPI v2.0** compatible REST endpoints.

> **Open Source & Clean-Room Notice:** This project is an independent, clean-room open-source local accounting engine built in Rust for self-hosting, development, and offline bookkeeping. "Xero" is a registered trademark of Xero Limited; this project is not affiliated with or endorsed by Xero Limited.

---

## Screenshots

### Accounting Dashboard
Bank account cards (Statement vs Xero balance & unreconciled item counts), Total Cash In/Out chart, Invoices Owed, Bills to Pay, and Account Watchlist.
![Accounting Dashboard](docs/screenshots/01-dashboard.png)

### Bank Reconciliation Workbench
Iconic 2-column Match / Create / Transfer / Discuss workbench with automatic open Invoice/Bill matching (`OK (Match)`), automated **Bank Rules** (`OK (Apply Rule)`), CSV statement import, and bank feed simulation.
![Bank Reconciliation Workbench](docs/screenshots/02-bank-reconciliation.png)

### Online Invoicing & Bills
Multi-line GST (Exclusive / Inclusive / NoTax), Draft / Awaiting Payment / Overdue / Paid / Voided workflows, Payments & Batch Payments, Credit Notes, Quotes, Purchase Orders, and Repeating Invoices.
![Invoices](docs/screenshots/03-invoices.png)

### Financial Reports (Live Double-Entry General Ledger)
11+ live GL-computed financial reports (Profit & Loss, Balance Sheet, Trial Balance, General Ledger, Aged Receivables, Aged Payables, Bank Summary, Executive Summary, Budget Variance) with CSV export and Print/PDF support.
![Balance Sheet Report](docs/screenshots/04-reports-balance-sheet.png)

### NZ GST Returns (IRD GST101A)
Automatic Box 5–15 calculation directly from posted GL tax lines, full GST audit report, and period filing.
![GST Return](docs/screenshots/05-gst-return.png)

### New Zealand Payroll (PAYE, ACC & KiwiSaver)
2025/2026 NZ IRD progressive tax brackets, secondary tax codes, ACC Earner Levy (1.60%), KiwiSaver employee/employer contributions, payslips, leave management, and automatic balanced payroll GL journals.
![NZ Payroll](docs/screenshots/06-payroll-nz.png)

### Projects & Time Tracking
Projects linked to customers, billable tasks, time entries, project expenses, and 1-click invoicing of unbilled work.
![Projects](docs/screenshots/07-projects.png)

### JAX — Local Natural-Language Finance Assistant
Queries your live Rust SQLite general ledger locally with zero external API keys.
![JAX Local Assistant](docs/screenshots/08-jax-assistant.png)

---

## Quick Start

### Prerequisites
- [Rust toolchain](https://rustup.rs/) (`cargo` / `rustc`) — SQLite is statically bundled via `rusqlite`, so **no external database or system libraries are required**.

### Run Locally

```bash
git clone https://github.com/JakeTheRabbit/xero-rs.git
cd xero-rs
cargo run --release
```

Then open **http://127.0.0.1:8080/** in your browser. On first startup, `xero-rs` automatically seeds **Demo Company (NZ)** with realistic contacts, invoices, bills, tracked inventory, bank feeds, bank rules, fixed assets, projects, and NZ payroll employees.

### CLI Flags & Environment Variables

| Flag | Environment Variable | Default | Description |
| --- | --- | --- | --- |
| `--host` | `XERO_HOST` | `127.0.0.1` | Bind host address |
| `--port` | `XERO_PORT` | `8080` | HTTP listen port |
| `--db` | `XERO_DB` | `data/xero_local.db` | SQLite database file path |
| `--files` | `XERO_FILES` | `data/files` | Local storage folder for uploaded files |

---

## Complete Feature Matrix

| Module | Capabilities |
| --- | --- |
| **Double-Entry Ledger** | Strict `SUM(debits) == SUM(credits)` validation on every posting, full NZ Chart of Accounts, Manual Journals, immutable Journal audit trail, Void reversing entries, Lock Date enforcement |
| **Sales & Receivables** | Invoices, Multi-line GST (`Exclusive` / `Inclusive` / `NoTax`), Multi-currency, Quotes (1-click Convert to Invoice), Repeating Invoices, Credit Notes & Allocations, Batch Payments, Printable Tax Invoice view |
| **Purchases & Payables** | Supplier Bills, Purchase Orders (1-click Copy to Bill), Expense Claims (Submit → Approve → Reimburse), Aged Payables |
| **Banking & Reconciliation** | Multiple Bank Accounts, CSV Statement Import, Feed Simulator, 2-column Match / Create / Transfer / Discuss workbench, Bank Rules, Bank Transactions & Transfers |
| **Inventory** | Tracked & Untracked Products/Services, automatic Quantity on Hand & Cost of Goods Sold (COGS) double-entry posting on Invoices/Bills, Stock Adjustments |
| **Financial Reports & Analytics** | Profit & Loss, Balance Sheet (`Assets - Liabilities == Equity`), Trial Balance, General Ledger, Aged Receivables/Payables, Bank Summary, Executive Summary, Budget Variance, Business Snapshot & 30/90-day Cash Flow Projection, CSV Export & Print/PDF |
| **GST Returns (NZ IRD)** | Live GST101A Box 5–15 computation, GST audit trail, Finalise & File returns |
| **Fixed Assets** | Asset Register (`DRAFT` / `REGISTERED` / `DISPOSED`), Straight Line & Diminishing Value methods, Monthly Depreciation GL posting runs |
| **Projects** | Projects, Tasks (Time/Fixed), Time Entries, Expenses, 1-click Invoice unbilled work |
| **Payroll (NZ)** | Employees, 2025/2026 NZ IRD PAYE brackets, Secondary tax codes (`S`, `SH`, `ST`, `SA`), ACC Earner Levy (1.60%), KiwiSaver, Pay Runs, Payslips, Leave Requests & Accruals, automatic GL journal posting |
| **Contacts & Files** | Customers, Suppliers, Contact Groups, live AR/AP balances, Local Files Library (multipart upload & download) |
| **Global Search & JAX** | Instant `Ctrl+K` search across contacts/invoices/accounts + local natural-language JAX ledger assistant |
| **Xero OpenAPI Compatibility** | Canonical PascalCase Xero JSON envelopes under `/api.xro/2.0/*`, `/assets.xro/1.0/*`, `/projects.xro/2.0/*`, `/payroll.xro/2.0/*`, `/files.xro/1.0/*`, plus Webhooks event log |

---

## Xero OpenAPI v2.0 Compatible Endpoints

`xero-rs` serves canonical Xero JSON envelopes (`{ "Id": "...", "Status": "OK", "ProviderName": "xero-rs ...", ... }`) locally for integration testing and tooling:

- `GET /api.xro/2.0/Organisation`
- `GET /api.xro/2.0/Accounts`
- `GET /api.xro/2.0/Contacts`
- `GET /api.xro/2.0/Invoices`
- `GET /api.xro/2.0/Items`
- `GET /api.xro/2.0/Reports/ProfitAndLoss`
- `GET /api.xro/2.0/Reports/BalanceSheet`
- `GET /api.xro/2.0/Reports/TrialBalance`
- `GET /api.xro/2.0/Reports/BankSummary`
- `GET /api.xro/2.0/Reports/AgedReceivablesByContact`
- `GET /api.xro/2.0/Reports/AgedPayablesByContact`
- `GET /api.xro/2.0/Reports/ExecutiveSummary`
- `GET /assets.xro/1.0/Assets`
- `GET /projects.xro/2.0/Projects`
- `GET /payroll.xro/2.0/Employees`
- `GET /payroll.xro/2.0/PayRuns`
- `GET /files.xro/1.0/Files`

---

## Architecture

```text
xero-rs/
├── Cargo.toml
├── src/
│   ├── main.rs            # Axum HTTP server & CLI flags
│   ├── lib.rs             # Library root
│   ├── db.rs              # 35+ SQLite tables (bundled rusqlite WAL)
│   ├── models.rs          # Domain structs aligned with Xero OpenAPI
│   ├── ledger.rs          # Balanced double-entry journal & COGS engine
│   ├── payroll.rs         # NZ IRD PAYE, ACC & KiwiSaver calculator
│   ├── reports.rs         # 11+ financial reports, GST101A & analytics
│   ├── seed.rs            # Demo Company (NZ) balanced seeder
│   └── routes/
│       ├── mod.rs         # Router + embedded static SPA assets
│       ├── accounting.rs  # Core AR/AP/GL/Inventory/Settings routes
│       ├── banking.rs     # Bank feeds, CSV import, rules & reconciliation
│       ├── modules.rs     # Dashboard, Assets, Projects, Payroll, Files, JAX
│       ├── reports.rs     # Reports, GST & CSV export routes
│       └── xero_compat.rs # /api.xro/2.0/* PascalCase compatibility layer
├── static/                # Zero-build-step embedded Xero XUI SPA
├── tests/
│   └── integration_tests.rs
└── docs/screenshots/
```

---

## Testing

```bash
cargo test
```

The integration test suite validates strict double-entry Trial Balance (`Debits == Credits`) and Balance Sheet (`Assets - Liabilities == Equity`) invariants before and after invoicing, tracked inventory COGS, payments, bank reconciliation matching, quote conversion, fixed asset depreciation, project invoicing, NZ payroll runs, JAX queries, and Xero OpenAPI compatibility routes.

See [REVERSE_ENGINEERING_REPORT.md](REVERSE_ENGINEERING_REPORT.md) for architecture notes and clean-room scope documentation.

## License

MIT — see [LICENSE](LICENSE).
