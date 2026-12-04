use crate::db::AppState;
use crate::ledger::{
    PendingJournalLine, account_balance, compute_lines, now_iso, post_bank_transaction_journal,
    post_journal, record_history, round2,
};
use crate::models::{BankRule, BankStatementLine, BankTransaction, BankTransfer, DocumentLineInput};
use crate::routes::accounting::{api_err, record_payment_inner};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

pub async fn list_bank_accounts(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, code, name, bank_account_number, currency_code FROM accounts WHERE account_type = 'BANK' AND status = 'ACTIVE' ORDER BY code")
        .unwrap();
    let rows: Vec<(String, String, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut out = Vec::new();
    for (id, code, name, num, curr) in rows {
        let xero_balance = account_balance(&conn, &code, None);
        let statement_balance: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(amount), 0.0) FROM bank_statement_lines WHERE bank_account_code = ?1 AND status != 'DELETED'",
                params![code],
                |r| r.get(0),
            )
            .unwrap_or(0.0);
        let unreconciled_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM bank_statement_lines WHERE bank_account_code = ?1 AND status = 'UNRECONCILED'",
                params![code],
                |r| r.get(0),
            )
            .unwrap_or(0);
        out.push(json!({
            "id": id,
            "code": code,
            "name": name,
            "bank_account_number": num,
            "currency_code": curr,
            "balance_in_xero": round2(xero_balance),
            "statement_balance": round2(statement_balance),
            "unreconciled_count": unreconciled_count,
        }));
    }
    (StatusCode::OK, Json(json!(out)))
}

pub async fn get_reconcile_items(
    State(state): State<AppState>,
    Path(bank_code): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();

    // Load unreconciled statement lines
    let mut stmt = conn
        .prepare(
            "SELECT id, bank_account_code, date, amount, payee, description, reference, cheque_number, status, matched_entity_type, matched_entity_id, discussion_note, created_at
             FROM bank_statement_lines
             WHERE bank_account_code = ?1 AND status = 'UNRECONCILED'
             ORDER BY date DESC, created_at DESC",
        )
        .unwrap();
    let lines: Vec<BankStatementLine> = stmt
        .query_map(params![bank_code], |r| {
            Ok(BankStatementLine {
                id: r.get(0)?,
                bank_account_code: r.get(1)?,
                date: r.get(2)?,
                amount: round2(r.get(3)?),
                payee: r.get(4)?,
                description: r.get(5)?,
                reference: r.get(6)?,
                cheque_number: r.get(7)?,
                status: r.get(8)?,
                matched_entity_type: r.get(9)?,
                matched_entity_id: r.get(10)?,
                discussion_note: r.get(11)?,
                created_at: r.get(12)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    // Load all open AUTHORISED invoices & bills for smart matching
    let mut istmt = conn
        .prepare(
            "SELECT i.id, i.invoice_type, i.invoice_number, i.reference, i.contact_id, c.name, i.date, i.due_date, i.amount_due
             FROM invoices i JOIN contacts c ON c.id = i.contact_id
             WHERE i.status = 'AUTHORISED' AND i.amount_due > 0.005",
        )
        .unwrap();
    let open_docs: Vec<(String, String, String, String, String, String, String, String, f64)> = istmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, round2(r.get(8)?))))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    // Load bank rules
    let mut rstmt = conn
        .prepare(
            "SELECT r.id, r.name, r.rule_type, r.bank_account_code, r.match_field, r.match_operator, r.match_value,
                    r.contact_id, COALESCE(c.name, ''), r.account_code, r.tax_type, r.description_template, r.priority, r.created_at
             FROM bank_rules r LEFT JOIN contacts c ON c.id = r.contact_id
             ORDER BY r.priority ASC",
        )
        .unwrap();
    let rules: Vec<BankRule> = rstmt
        .query_map([], |r| {
            Ok(BankRule {
                id: r.get(0)?,
                name: r.get(1)?,
                rule_type: r.get(2)?,
                bank_account_code: r.get(3)?,
                match_field: r.get(4)?,
                match_operator: r.get(5)?,
                match_value: r.get(6)?,
                contact_id: r.get(7)?,
                contact_name: r.get(8)?,
                account_code: r.get(9)?,
                tax_type: r.get(10)?,
                description_template: r.get(11)?,
                priority: r.get(12)?,
                created_at: r.get(13)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let mut items_out = Vec::new();
    for line in lines {
        let is_receive = line.amount > 0.0;
        let abs_amt = round2(line.amount.abs());

        // Find matching open invoices/bills
        let mut suggested_match: Option<Value> = None;
        for (iid, itype, inum, iref, cid, cname, idate, idue, idue_amt) in &open_docs {
            let dir_matches = (is_receive && itype == "ACCREC") || (!is_receive && itype == "ACCPAY");
            if !dir_matches { continue; }
            let exact_amt = (idue_amt - abs_amt).abs() < 0.02;
            let name_hit = line.payee.to_lowercase().contains(&cname.to_lowercase())
                || line.reference.to_lowercase().contains(&inum.to_lowercase())
                || line.description.to_lowercase().contains(&inum.to_lowercase());
            if exact_amt || (name_hit && (idue_amt - abs_amt).abs() < 5.0) {
                suggested_match = Some(json!({
                    "invoice_id": iid,
                    "invoice_type": itype,
                    "invoice_number": inum,
                    "reference": iref,
                    "contact_id": cid,
                    "contact_name": cname,
                    "date": idate,
                    "due_date": idue,
                    "amount_due": idue_amt,
                    "exact_amount": exact_amt,
                }));
                break;
            }
        }

        // Find matching bank rule
        let mut suggested_rule: Option<Value> = None;
        if suggested_match.is_none() {
            for rule in &rules {
                if !rule.bank_account_code.is_empty() && rule.bank_account_code != line.bank_account_code {
                    continue;
                }
                let dir_ok = (is_receive && rule.rule_type == "RECEIVE") || (!is_receive && rule.rule_type == "SPEND");
                if !dir_ok { continue; }
                let hay = match rule.match_field.as_str() {
                    "PAYEE" => line.payee.to_lowercase(),
                    "DESCRIPTION" => line.description.to_lowercase(),
                    "REFERENCE" => line.reference.to_lowercase(),
                    _ => format!("{} {} {}", line.payee, line.description, line.reference).to_lowercase(),
                };
                let needle = rule.match_value.to_lowercase();
                let matched = match rule.match_operator.as_str() {
                    "EQUALS" => hay == needle,
                    "STARTS_WITH" => hay.starts_with(&needle),
                    _ => hay.contains(&needle),
                };
                if matched {
                    suggested_rule = Some(json!(rule));
                    break;
                }
            }
        }

        items_out.push(json!({
            "statement_line": line,
            "suggested_match": suggested_match,
            "suggested_rule": suggested_rule,
        }));
    }

    // Also return reconciled lines for Account Transactions tab
    let mut rlines_stmt = conn
        .prepare("SELECT id, bank_account_code, date, amount, payee, description, reference, cheque_number, status, matched_entity_type, matched_entity_id, discussion_note, created_at FROM bank_statement_lines WHERE bank_account_code = ?1 AND status = 'RECONCILED' ORDER BY date DESC LIMIT 50")
        .unwrap();
    let reconciled: Vec<BankStatementLine> = rlines_stmt
        .query_map(params![bank_code], |r| {
            Ok(BankStatementLine {
                id: r.get(0)?,
                bank_account_code: r.get(1)?,
                date: r.get(2)?,
                amount: round2(r.get(3)?),
                payee: r.get(4)?,
                description: r.get(5)?,
                reference: r.get(6)?,
                cheque_number: r.get(7)?,
                status: r.get(8)?,
                matched_entity_type: r.get(9)?,
                matched_entity_id: r.get(10)?,
                discussion_note: r.get(11)?,
                created_at: r.get(12)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();

    let xero_balance = account_balance(&conn, &bank_code, None);
    let statement_balance: f64 = conn
        .query_row("SELECT COALESCE(SUM(amount), 0.0) FROM bank_statement_lines WHERE bank_account_code = ?1 AND status != 'DELETED'", params![bank_code], |r| r.get(0))
        .unwrap_or(0.0);

    (
        StatusCode::OK,
        Json(json!({
            "bank_account_code": bank_code,
            "balance_in_xero": round2(xero_balance),
            "statement_balance": round2(statement_balance),
            "unreconciled": items_out,
            "reconciled": reconciled,
            "open_documents": open_docs.into_iter().map(|(id, t, num, refr, cid, cname, dt, dd, due)| json!({
                "invoice_id": id, "invoice_type": t, "invoice_number": num, "reference": refr,
                "contact_id": cid, "contact_name": cname, "date": dt, "due_date": dd, "amount_due": due
            })).collect::<Vec<_>>(),
        })),
    )
}

#[derive(Deserialize)]
pub struct ReconcileMatchInput {
    pub statement_line_id: String,
    pub invoice_id: String,
}

pub async fn reconcile_match(
    State(state): State<AppState>,
    Json(body): Json<ReconcileMatchInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let line_row: Option<(String, String, f64, String, String)> = conn
        .query_row(
            "SELECT bank_account_code, date, amount, reference, status FROM bank_statement_lines WHERE id = ?1",
            params![body.statement_line_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .unwrap_or(None);
    let Some((bcode, dt, amt, refr, status)) = line_row else {
        return api_err(StatusCode::NOT_FOUND, "Bank statement line not found");
    };
    if status == "RECONCILED" {
        return api_err(StatusCode::BAD_REQUEST, "Statement line is already reconciled");
    }
    let pay_id = match record_payment_inner(&conn, &body.invoice_id, &bcode, &dt, amt.abs(), &refr, None, true) {
        Ok(id) => id,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };
    let _ = conn.execute(
        "UPDATE bank_statement_lines SET status = 'RECONCILED', matched_entity_type = 'PAYMENT', matched_entity_id = ?1 WHERE id = ?2",
        params![pay_id, body.statement_line_id],
    );
    (StatusCode::OK, Json(json!({ "ok": true, "payment_id": pay_id })))
}

#[derive(Deserialize)]
pub struct ReconcileCreateInput {
    pub statement_line_id: String,
    pub contact_id: Option<String>,
    pub contact_name: Option<String>,
    pub account_code: String,
    pub tax_type: String,
    pub description: String,
    #[serde(default)]
    pub reference: String,
}

pub async fn reconcile_create(
    State(state): State<AppState>,
    Json(body): Json<ReconcileCreateInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let line_row: Option<(String, String, f64, String, String, String)> = conn
        .query_row(
            "SELECT bank_account_code, date, amount, payee, reference, status FROM bank_statement_lines WHERE id = ?1",
            params![body.statement_line_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .unwrap_or(None);
    let Some((bcode, dt, amt, payee, line_ref, status)) = line_row else {
        return api_err(StatusCode::NOT_FOUND, "Statement line not found");
    };
    if status == "RECONCILED" {
        return api_err(StatusCode::BAD_REQUEST, "Already reconciled");
    }

    let txn_type = if amt >= 0.0 { "RECEIVE" } else { "SPEND" };
    let abs_amt = round2(amt.abs());
    let cname = if let Some(cid) = &body.contact_id {
        conn.query_row("SELECT name FROM contacts WHERE id = ?1", params![cid], |r| r.get(0))
            .unwrap_or_else(|_| payee.clone())
    } else {
        body.contact_name.clone().unwrap_or(payee)
    };

    let line_inputs = vec![DocumentLineInput {
        item_code: String::new(),
        description: body.description.clone(),
        quantity: 1.0,
        unit_amount: abs_amt,
        discount_rate: 0.0,
        account_code: body.account_code.clone(),
        tax_type: body.tax_type.clone(),
        tracking_option_id: String::new(),
    }];
    let (comp, sub, tax, tot) = compute_lines(&conn, &line_inputs, "Inclusive");
    let txn_id = Uuid::new_v4().to_string();
    let refr = if body.reference.is_empty() { line_ref } else { body.reference };

    if let Err(e) = conn.execute(
        "INSERT INTO bank_transactions (id, transaction_type, bank_account_code, contact_id, date, reference, status, line_amount_types, sub_total, total_tax, total, is_reconciled, lines_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'AUTHORISED', 'Inclusive', ?7, ?8, ?9, 1, ?10, ?11)",
        params![txn_id, txn_type, bcode, body.contact_id, dt, refr, sub, tax, tot, serde_json::to_string(&line_inputs).unwrap(), now_iso()],
    ) {
        return api_err(StatusCode::BAD_REQUEST, e.to_string());
    }
    if let Err(e) = post_bank_transaction_journal(&conn, &txn_id, txn_type, &bcode, &dt, &refr, &cname, &comp, tot, tax) {
        return api_err(StatusCode::BAD_REQUEST, e);
    }
    let _ = conn.execute(
        "UPDATE bank_statement_lines SET status = 'RECONCILED', matched_entity_type = 'BANK_TRANSACTION', matched_entity_id = ?1 WHERE id = ?2",
        params![txn_id, body.statement_line_id],
    );
    record_history(&conn, "BANK_TRANSACTION", &txn_id, "RECONCILED", &format!("{txn_type} {tot:.2} reconciled on {bcode}"));
    (StatusCode::OK, Json(json!({ "ok": true, "bank_transaction_id": txn_id })))
}

#[derive(Deserialize)]
pub struct ReconcileTransferInput {
    pub statement_line_id: String,
    pub other_bank_account_code: String,
    #[serde(default)]
    pub reference: String,
}

pub async fn reconcile_transfer(
    State(state): State<AppState>,
    Json(body): Json<ReconcileTransferInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let row: Option<(String, String, f64, String)> = conn
        .query_row("SELECT bank_account_code, date, amount, status FROM bank_statement_lines WHERE id = ?1", params![body.statement_line_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()
        .unwrap_or(None);
    let Some((bcode, dt, amt, status)) = row else {
        return api_err(StatusCode::NOT_FOUND, "Statement line not found");
    };
    if status == "RECONCILED" {
        return api_err(StatusCode::BAD_REQUEST, "Already reconciled");
    }
    let (from_code, to_code) = if amt < 0.0 {
        (bcode.clone(), body.other_bank_account_code.clone())
    } else {
        (body.other_bank_account_code.clone(), bcode.clone())
    };
    let abs_amt = round2(amt.abs());
    let tid = Uuid::new_v4().to_string();
    let jid = match post_journal(
        &conn,
        &dt,
        "TRANSFER",
        &tid,
        &body.reference,
        &format!("Bank Transfer {from_code} -> {to_code}"),
        &[
            PendingJournalLine { account_code: to_code.clone(), description: format!("Transfer from {from_code}"), debit: abs_amt, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: from_code.clone(), description: format!("Transfer to {to_code}"), debit: 0.0, credit: abs_amt, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
        ],
    ) {
        Ok(j) => j,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };
    let _ = conn.execute(
        "INSERT INTO bank_transfers (id, from_bank_account_code, to_bank_account_code, date, amount, reference, is_reconciled, journal_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8)",
        params![tid, from_code, to_code, dt, abs_amt, body.reference, jid, now_iso()],
    );
    let _ = conn.execute(
        "UPDATE bank_statement_lines SET status = 'RECONCILED', matched_entity_type = 'BANK_TRANSFER', matched_entity_id = ?1 WHERE id = ?2",
        params![tid, body.statement_line_id],
    );
    (StatusCode::OK, Json(json!({ "ok": true, "bank_transfer_id": tid })))
}

#[derive(Deserialize)]
pub struct DiscussInput {
    pub note: String,
}

pub async fn discuss_statement_line(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<DiscussInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let _ = conn.execute("UPDATE bank_statement_lines SET discussion_note = ?1 WHERE id = ?2", params![body.note, id]);
    (StatusCode::OK, Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct ImportCsvInput {
    pub csv_text: String,
}

pub async fn import_bank_csv(
    State(state): State<AppState>,
    Path(bank_code): Path<String>,
    Json(body): Json<ImportCsvInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(body.csv_text.as_bytes());
    let mut imported = 0;
    let ts = now_iso();
    for rec in rdr.records().flatten() {
        let date = rec.get(0).unwrap_or("").trim();
        let amt_str = rec.get(1).unwrap_or("0").trim().replace(['$', ','], "");
        let amt: f64 = match amt_str.parse() {
            Ok(v) => round2(v),
            Err(_) => continue,
        };
        if date.is_empty() || amt == 0.0 { continue; }
        let payee = rec.get(2).unwrap_or("Imported Transaction").trim();
        let desc = rec.get(3).unwrap_or("").trim();
        let refr = rec.get(4).unwrap_or("").trim();
        let _ = conn.execute(
            "INSERT INTO bank_statement_lines (id, bank_account_code, date, amount, payee, description, reference, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'UNRECONCILED', ?8)",
            params![Uuid::new_v4().to_string(), bank_code, date, amt, payee, desc, refr, ts],
        );
        imported += 1;
    }
    record_history(&conn, "BANK_FEED", &bank_code, "IMPORTED", &format!("Imported {imported} statement lines via CSV"));
    (StatusCode::CREATED, Json(json!({ "imported": imported })))
}

pub async fn simulate_bank_feed(
    State(state): State<AppState>,
    Path(bank_code): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let ts = now_iso();
    let samples = [
        (-48.50, "Countdown Business", "Office pantry supplies", "EFTPOS-881"),
        (-138.00, "Z Energy NZ", "Company vehicle fuel", "FUEL-CARD"),
        (690.00, "Walk-in Consulting Client", "Ad-hoc advisory payment", "DC-9941"),
    ];
    for (amt, payee, desc, refr) in samples {
        let _ = conn.execute(
            "INSERT INTO bank_statement_lines (id, bank_account_code, date, amount, payee, description, reference, status, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'UNRECONCILED', ?8)",
            params![Uuid::new_v4().to_string(), bank_code, today, amt, payee, desc, refr, ts],
        );
    }
    (StatusCode::CREATED, Json(json!({ "imported": samples.len(), "message": "Live bank feed refreshed with 3 new statement lines" })))
}

// ==================== BANK RULES, TRANSACTIONS & TRANSFERS ====================

pub async fn list_bank_rules(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.name, r.rule_type, r.bank_account_code, r.match_field, r.match_operator, r.match_value,
                    r.contact_id, COALESCE(c.name, ''), r.account_code, r.tax_type, r.description_template, r.priority, r.created_at
             FROM bank_rules r LEFT JOIN contacts c ON c.id = r.contact_id ORDER BY r.priority ASC",
        )
        .unwrap();
    let list: Vec<BankRule> = stmt
        .query_map([], |r| {
            Ok(BankRule {
                id: r.get(0)?,
                name: r.get(1)?,
                rule_type: r.get(2)?,
                bank_account_code: r.get(3)?,
                match_field: r.get(4)?,
                match_operator: r.get(5)?,
                match_value: r.get(6)?,
                contact_id: r.get(7)?,
                contact_name: r.get(8)?,
                account_code: r.get(9)?,
                tax_type: r.get(10)?,
                description_template: r.get(11)?,
                priority: r.get(12)?,
                created_at: r.get(13)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateBankRuleInput {
    pub name: String,
    pub rule_type: String,
    #[serde(default)]
    pub bank_account_code: String,
    #[serde(default = "default_payee")]
    pub match_field: String,
    #[serde(default = "default_contains")]
    pub match_operator: String,
    pub match_value: String,
    pub contact_id: Option<String>,
    pub account_code: String,
    pub tax_type: String,
    #[serde(default)]
    pub description_template: String,
}
fn default_payee() -> String { "PAYEE".into() }
fn default_contains() -> String { "CONTAINS".into() }

pub async fn create_bank_rule(
    State(state): State<AppState>,
    Json(body): Json<CreateBankRuleInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    match conn.execute(
        "INSERT INTO bank_rules (id, name, rule_type, bank_account_code, match_field, match_operator, match_value, contact_id, account_code, tax_type, description_template, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            id, body.name, body.rule_type, body.bank_account_code, body.match_field,
            body.match_operator, body.match_value, body.contact_id, body.account_code,
            body.tax_type, body.description_template, now_iso()
        ],
    ) {
        Ok(_) => (StatusCode::CREATED, Json(json!({ "id": id }))),
        Err(e) => api_err(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

pub async fn delete_bank_rule(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let _ = conn.execute("DELETE FROM bank_rules WHERE id = ?1", params![id]);
    (StatusCode::OK, Json(json!({ "ok": true })))
}

pub async fn list_bank_transactions(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT b.id, b.transaction_type, b.bank_account_code, b.contact_id, COALESCE(c.name, ''), b.date,
                    b.reference, b.status, b.line_amount_types, b.currency_code, b.sub_total, b.total_tax,
                    b.total, b.is_reconciled, b.lines_json, b.journal_id, b.updated_at
             FROM bank_transactions b LEFT JOIN contacts c ON c.id = b.contact_id ORDER BY b.date DESC",
        )
        .unwrap();
    let list: Vec<BankTransaction> = stmt
        .query_map([], |r| {
            let ljson: String = r.get(14)?;
            Ok(BankTransaction {
                id: r.get(0)?,
                transaction_type: r.get(1)?,
                bank_account_code: r.get(2)?,
                contact_id: r.get(3)?,
                contact_name: r.get(4)?,
                date: r.get(5)?,
                reference: r.get(6)?,
                status: r.get(7)?,
                line_amount_types: r.get(8)?,
                currency_code: r.get(9)?,
                sub_total: round2(r.get(10)?),
                total_tax: round2(r.get(11)?),
                total: round2(r.get(12)?),
                is_reconciled: r.get::<_, i32>(13)? == 1,
                lines: serde_json::from_str(&ljson).unwrap_or_default(),
                journal_id: r.get(15)?,
                updated_at: r.get(16)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateBankTransactionInput {
    pub transaction_type: String, // RECEIVE or SPEND
    pub bank_account_code: String,
    pub contact_id: Option<String>,
    pub date: String,
    #[serde(default)]
    pub reference: String,
    #[serde(default = "default_excl_str")]
    pub line_amount_types: String,
    pub lines: Vec<DocumentLineInput>,
}
fn default_excl_str() -> String { "Exclusive".into() }

pub async fn create_bank_transaction(
    State(state): State<AppState>,
    Json(body): Json<CreateBankTransactionInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let id = Uuid::new_v4().to_string();
    let cname: String = body
        .contact_id
        .as_deref()
        .and_then(|cid| conn.query_row("SELECT name FROM contacts WHERE id = ?1", params![cid], |r| r.get(0)).ok())
        .unwrap_or_else(|| "Direct Transaction".into());
    let (comp, sub, tax, tot) = compute_lines(&conn, &body.lines, &body.line_amount_types);
    if let Err(e) = conn.execute(
        "INSERT INTO bank_transactions (id, transaction_type, bank_account_code, contact_id, date, reference, status, line_amount_types, sub_total, total_tax, total, lines_json, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'AUTHORISED', ?7, ?8, ?9, ?10, ?11, ?12)",
        params![id, body.transaction_type, body.bank_account_code, body.contact_id, body.date, body.reference, body.line_amount_types, sub, tax, tot, serde_json::to_string(&body.lines).unwrap(), now_iso()],
    ) {
        return api_err(StatusCode::BAD_REQUEST, e.to_string());
    }
    if let Err(e) = post_bank_transaction_journal(&conn, &id, &body.transaction_type, &body.bank_account_code, &body.date, &body.reference, &cname, &comp, tot, tax) {
        return api_err(StatusCode::BAD_REQUEST, e);
    }
    (StatusCode::CREATED, Json(json!({ "id": id, "total": tot })))
}

pub async fn list_bank_transfers(State(state): State<AppState>) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT id, from_bank_account_code, to_bank_account_code, date, amount, reference, is_reconciled, journal_id, updated_at FROM bank_transfers ORDER BY date DESC")
        .unwrap();
    let list: Vec<BankTransfer> = stmt
        .query_map([], |r| {
            Ok(BankTransfer {
                id: r.get(0)?,
                from_bank_account_code: r.get(1)?,
                to_bank_account_code: r.get(2)?,
                date: r.get(3)?,
                amount: round2(r.get(4)?),
                reference: r.get(5)?,
                is_reconciled: r.get::<_, i32>(6)? == 1,
                journal_id: r.get(7)?,
                updated_at: r.get(8)?,
            })
        })
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    (StatusCode::OK, Json(json!(list)))
}

#[derive(Deserialize)]
pub struct CreateBankTransferInput {
    pub from_bank_account_code: String,
    pub to_bank_account_code: String,
    pub date: String,
    pub amount: f64,
    #[serde(default)]
    pub reference: String,
}

pub async fn create_bank_transfer(
    State(state): State<AppState>,
    Json(body): Json<CreateBankTransferInput>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    if body.from_bank_account_code == body.to_bank_account_code {
        return api_err(StatusCode::BAD_REQUEST, "From and To bank accounts must differ");
    }
    let amt = round2(body.amount);
    if amt <= 0.0 {
        return api_err(StatusCode::BAD_REQUEST, "Amount must be positive");
    }
    let id = Uuid::new_v4().to_string();
    let jid = match post_journal(
        &conn,
        &body.date,
        "TRANSFER",
        &id,
        &body.reference,
        &format!("Bank Transfer {} -> {}", body.from_bank_account_code, body.to_bank_account_code),
        &[
            PendingJournalLine { account_code: body.to_bank_account_code.clone(), description: format!("Transfer from {}", body.from_bank_account_code), debit: amt, credit: 0.0, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
            PendingJournalLine { account_code: body.from_bank_account_code.clone(), description: format!("Transfer to {}", body.to_bank_account_code), debit: 0.0, credit: amt, tax_amount: 0.0, tax_type: "NONE".into(), tracking_option_id: String::new() },
        ],
    ) {
        Ok(j) => j,
        Err(e) => return api_err(StatusCode::BAD_REQUEST, e),
    };
    let _ = conn.execute(
        "INSERT INTO bank_transfers (id, from_bank_account_code, to_bank_account_code, date, amount, reference, journal_id, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, body.from_bank_account_code, body.to_bank_account_code, body.date, amt, body.reference, jid, now_iso()],
    );
    (StatusCode::CREATED, Json(json!({ "id": id, "journal_id": jid })))
}
