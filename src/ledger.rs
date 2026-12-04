use crate::models::DocumentLineInput;
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

pub fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

#[derive(Debug, Clone)]
pub struct PendingJournalLine {
    pub account_code: String,
    pub description: String,
    pub debit: f64,
    pub credit: f64,
    pub tax_amount: f64,
    pub tax_type: String,
    pub tracking_option_id: String,
}

#[derive(Debug, Clone)]
pub struct ComputedLine {
    pub item_code: String,
    pub description: String,
    pub quantity: f64,
    pub unit_amount: f64,
    pub discount_rate: f64,
    pub account_code: String,
    pub tax_type: String,
    pub line_amount: f64, // Exclusive net amount
    pub tax_amount: f64,
    pub gross_amount: f64,
    pub tracking_option_id: String,
}

pub fn lookup_tax_rate(conn: &Connection, tax_type: &str) -> f64 {
    if tax_type.is_empty() || tax_type == "NONE" || tax_type == "EXEMPT" || tax_type == "ZERORATED" || tax_type == "ZERORATEDOUTPUT" || tax_type == "ZERORATEDINPUT" {
        return 0.0;
    }
    conn.query_row(
        "SELECT rate FROM tax_rates WHERE tax_type = ?1",
        params![tax_type],
        |r| r.get::<_, f64>(0),
    )
    .optional()
    .unwrap_or(None)
    .unwrap_or(0.0)
}

pub fn compute_lines(
    conn: &Connection,
    lines: &[DocumentLineInput],
    line_amount_types: &str,
) -> (Vec<ComputedLine>, f64, f64, f64) {
    let mut out = Vec::with_capacity(lines.len());
    let mut sub_total = 0.0;
    let mut total_tax = 0.0;

    for l in lines {
        let discount_mult = 1.0 - (l.discount_rate.clamp(0.0, 100.0) / 100.0);
        let raw_amount = round2(l.quantity * l.unit_amount * discount_mult);
        let rate = if line_amount_types.eq_ignore_ascii_case("NoTax") {
            0.0
        } else {
            lookup_tax_rate(conn, &l.tax_type)
        };

        let (net, tax, gross) = if line_amount_types.eq_ignore_ascii_case("Inclusive") && rate > 0.0 {
            let net = round2(raw_amount / (1.0 + rate));
            let tax = round2(raw_amount - net);
            (net, tax, raw_amount)
        } else if rate > 0.0 {
            let tax = round2(raw_amount * rate);
            (raw_amount, tax, round2(raw_amount + tax))
        } else {
            (raw_amount, 0.0, raw_amount)
        };

        sub_total = round2(sub_total + net);
        total_tax = round2(total_tax + tax);

        out.push(ComputedLine {
            item_code: l.item_code.clone(),
            description: l.description.clone(),
            quantity: l.quantity,
            unit_amount: l.unit_amount,
            discount_rate: l.discount_rate,
            account_code: l.account_code.clone(),
            tax_type: l.tax_type.clone(),
            line_amount: net,
            tax_amount: tax,
            gross_amount: gross,
            tracking_option_id: l.tracking_option_id.clone(),
        });
    }

    let total = round2(sub_total + total_tax);
    (out, sub_total, total_tax, total)
}

pub fn check_lock_date(conn: &Connection, txn_date: &str) -> Result<(), String> {
    let lock_date: Option<String> = conn
        .query_row("SELECT lock_date FROM organisations LIMIT 1", [], |r| r.get(0))
        .optional()
        .unwrap_or(None)
        .flatten();
    if let Some(ld) = lock_date {
        if !ld.is_empty() && txn_date <= ld.as_str() {
            return Err(format!(
                "Transaction date {txn_date} is on or before lock date {ld}"
            ));
        }
    }
    Ok(())
}

pub fn record_history(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    action: &str,
    details: &str,
) {
    let _ = conn.execute(
        "INSERT INTO history_records (id, entity_type, entity_id, action, details, user_name, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'Demo User', ?6)",
        params![Uuid::new_v4().to_string(), entity_type, entity_id, action, details, now_iso()],
    );
}

pub fn emit_webhook_event(
    conn: &Connection,
    category: &str,
    event_type: &str,
    resource_id: &str,
    payload: serde_json::Value,
) {
    let payload_str = payload.to_string();
    let _ = conn.execute(
        "INSERT INTO webhook_events (id, webhook_id, event_category, event_type, resource_id, payload_json, status, created_at)
         VALUES (?1, NULL, ?2, ?3, ?4, ?5, 'RECORDED', ?6)",
        params![
            Uuid::new_v4().to_string(),
            category,
            event_type,
            resource_id,
            payload_str,
            now_iso()
        ],
    );
}

pub fn lookup_account_meta(conn: &Connection, code: &str) -> Result<(String, String), String> {
    conn.query_row(
        "SELECT name, account_type FROM accounts WHERE code = ?1",
        params![code],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    )
    .map_err(|_| format!("Account code '{code}' not found in Chart of Accounts"))
}

/// Posts a guaranteed balanced double-entry journal to the general ledger.
pub fn post_journal(
    conn: &Connection,
    journal_date: &str,
    source_type: &str,
    source_id: &str,
    reference: &str,
    narration: &str,
    lines: &[PendingJournalLine],
) -> Result<String, String> {
    if lines.is_empty() {
        return Err("Cannot post an empty journal".into());
    }
    check_lock_date(conn, journal_date)?;

    let mut total_dr = 0.0;
    let mut total_cr = 0.0;
    for l in lines {
        total_dr = round2(total_dr + round2(l.debit));
        total_cr = round2(total_cr + round2(l.credit));
    }

    if (total_dr - total_cr).abs() > 0.015 {
        return Err(format!(
            "Journal out of balance: debits ({total_dr:.2}) != credits ({total_cr:.2})"
        ));
    }

    let next_num: i64 = conn
        .query_row("SELECT COALESCE(MAX(journal_number), 0) + 1 FROM journals", [], |r| r.get(0))
        .unwrap_or(1);

    let journal_id = Uuid::new_v4().to_string();
    let ts = now_iso();

    conn.execute(
        "INSERT INTO journals (id, journal_number, journal_date, source_type, source_id, reference, narration, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![journal_id, next_num, journal_date, source_type, source_id, reference, narration, ts],
    )
    .map_err(|e| format!("Failed inserting journal: {e}"))?;

    for l in lines {
        let dr = round2(l.debit);
        let cr = round2(l.credit);
        if dr == 0.0 && cr == 0.0 {
            continue;
        }
        let (acc_name, acc_type) = lookup_account_meta(conn, &l.account_code)?;
        let net = round2(dr - cr);
        let gross = round2(net + l.tax_amount);
        conn.execute(
            "INSERT INTO journal_lines (id, journal_id, account_code, account_name, account_type, description, debit, credit, net_amount, gross_amount, tax_amount, tax_type, tracking_option_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                Uuid::new_v4().to_string(),
                journal_id,
                l.account_code,
                acc_name,
                acc_type,
                l.description,
                dr,
                cr,
                net,
                gross,
                round2(l.tax_amount),
                l.tax_type,
                l.tracking_option_id,
            ],
        )
        .map_err(|e| format!("Failed inserting journal line: {e}"))?;
    }

    Ok(journal_id)
}

/// Posts an exact reversing journal for an existing journal_id.
pub fn reverse_journal(conn: &Connection, original_journal_id: &str, reversal_date: &str, narration: &str) -> Result<String, String> {
    let mut stmt = conn
        .prepare(
            "SELECT account_code, description, debit, credit, tax_amount, tax_type, tracking_option_id
             FROM journal_lines WHERE journal_id = ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![original_journal_id], |r| {
            Ok(PendingJournalLine {
                account_code: r.get(0)?,
                description: format!("Reversal: {}", r.get::<_, String>(1)?),
                debit: r.get::<_, f64>(3)?,  // swap debit and credit
                credit: r.get::<_, f64>(2)?,
                tax_amount: -r.get::<_, f64>(4)?,
                tax_type: r.get(5)?,
                tracking_option_id: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut lines = Vec::new();
    for r in rows {
        lines.push(r.map_err(|e| e.to_string())?);
    }
    if lines.is_empty() {
        return Err("Original journal has no lines to reverse".into());
    }
    post_journal(conn, reversal_date, "REVERSAL", original_journal_id, "REV", narration, &lines)
}

/// Post an Invoice (ACCREC) or Bill (ACCPAY) to the General Ledger (including tracked inventory COGS!).
pub fn post_invoice_journal(conn: &Connection, invoice_id: &str) -> Result<String, String> {
    let (inv_type, inv_num, date, currency_rate, total, total_tax, contact_name): (
        String,
        String,
        String,
        f64,
        f64,
        f64,
        String,
    ) = conn
        .query_row(
            "SELECT i.invoice_type, i.invoice_number, i.date, i.currency_rate, i.total, i.total_tax, c.name
             FROM invoices i JOIN contacts c ON c.id = i.contact_id WHERE i.id = ?1",
            params![invoice_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .map_err(|e| format!("Invoice lookup error: {e}"))?;

    let fx = if currency_rate > 0.0 { 1.0 / currency_rate } else { 1.0 };

    let mut stmt = conn
        .prepare(
            "SELECT item_code, description, quantity, account_code, tax_type, line_amount, tax_amount, tracking_option_id
             FROM invoice_lines WHERE invoice_id = ?1 ORDER BY sort_order",
        )
        .map_err(|e| e.to_string())?;

    let lines: Vec<(String, String, f64, String, String, f64, f64, String)> = stmt
        .query_map(params![invoice_id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut jlines = Vec::new();
    let total_base = round2(total * fx);
    let tax_base = round2(total_tax * fx);

    if inv_type == "ACCREC" {
        // DR 610 Accounts Receivable
        jlines.push(PendingJournalLine {
            account_code: "610".into(),
            description: format!("Invoice {inv_num} - {contact_name}"),
            debit: total_base,
            credit: 0.0,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });

        let mut running_cr = 0.0;
        for (item_code, desc, qty, acc_code, tax_type, line_amt, tax_amt, tracking) in &lines {
            let amt_base = round2(line_amt * fx);
            running_cr = round2(running_cr + amt_base);
            jlines.push(PendingJournalLine {
                account_code: acc_code.clone(),
                description: desc.clone(),
                debit: 0.0,
                credit: amt_base,
                tax_amount: round2(tax_amt * fx),
                tax_type: tax_type.clone(),
                tracking_option_id: tracking.clone(),
            });

            // Tracked inventory: decrement qty_on_hand & post COGS
            if !item_code.is_empty() {
                let item_row: Option<(i32, f64, f64, f64, String, String)> = conn
                    .query_row(
                        "SELECT is_tracked, qty_on_hand, total_cost_pool, purchase_price, inventory_asset_account_code, cogs_account_code
                         FROM items WHERE code = ?1",
                        params![item_code],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
                    )
                    .optional()
                    .unwrap_or(None);

                if let Some((is_tracked, qty_on_hand, cost_pool, purch_price, inv_acc, cogs_acc)) = item_row {
                    if is_tracked == 1 && *qty > 0.0 {
                        let unit_cost = if qty_on_hand > 0.0 && cost_pool > 0.0 {
                            cost_pool / qty_on_hand
                        } else {
                            purch_price
                        };
                        let cogs_val = round2(unit_cost * qty);
                        let new_qty = round2(qty_on_hand - qty);
                        let new_pool = round2((cost_pool - cogs_val).max(0.0));
                        let _ = conn.execute(
                            "UPDATE items SET qty_on_hand = ?1, total_cost_pool = ?2, updated_at = ?3 WHERE code = ?4",
                            params![new_qty, new_pool, now_iso(), item_code],
                        );
                        if cogs_val > 0.0 {
                            jlines.push(PendingJournalLine {
                                account_code: cogs_acc,
                                description: format!("COGS for {item_code} ({inv_num})"),
                                debit: cogs_val,
                                credit: 0.0,
                                tax_amount: 0.0,
                                tax_type: "NONE".into(),
                                tracking_option_id: tracking.clone(),
                            });
                            jlines.push(PendingJournalLine {
                                account_code: inv_acc,
                                description: format!("Inventory reduction {item_code} ({inv_num})"),
                                debit: 0.0,
                                credit: cogs_val,
                                tax_amount: 0.0,
                                tax_type: "NONE".into(),
                                tracking_option_id: tracking.clone(),
                            });
                        }
                    }
                }
            }
        }

        // CR 820 GST
        let gst_diff = round2(total_base - running_cr);
        if gst_diff.abs() > 0.0 {
            jlines.push(PendingJournalLine {
                account_code: "820".into(),
                description: format!("GST on Invoice {inv_num}"),
                debit: if gst_diff < 0.0 { -gst_diff } else { 0.0 },
                credit: if gst_diff > 0.0 { gst_diff } else { 0.0 },
                tax_amount: tax_base,
                tax_type: "OUTPUT2".into(),
                tracking_option_id: String::new(),
            });
        }
    } else {
        // ACCPAY (Supplier Bill)
        let mut running_dr = 0.0;
        for (item_code, desc, qty, acc_code, tax_type, line_amt, tax_amt, tracking) in &lines {
            let amt_base = round2(line_amt * fx);
            let mut effective_acc = acc_code.clone();

            // Tracked inventory: increment qty_on_hand & route to inventory asset account
            if !item_code.is_empty() {
                let item_row: Option<(i32, f64, f64, String)> = conn
                    .query_row(
                        "SELECT is_tracked, qty_on_hand, total_cost_pool, inventory_asset_account_code
                         FROM items WHERE code = ?1",
                        params![item_code],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()
                    .unwrap_or(None);

                if let Some((is_tracked, qty_on_hand, cost_pool, inv_acc)) = item_row {
                    if is_tracked == 1 && *qty > 0.0 {
                        effective_acc = inv_acc;
                        let new_qty = round2(qty_on_hand + qty);
                        let new_pool = round2(cost_pool + amt_base);
                        let _ = conn.execute(
                            "UPDATE items SET qty_on_hand = ?1, total_cost_pool = ?2, updated_at = ?3 WHERE code = ?4",
                            params![new_qty, new_pool, now_iso(), item_code],
                        );
                    }
                }
            }

            running_dr = round2(running_dr + amt_base);
            jlines.push(PendingJournalLine {
                account_code: effective_acc,
                description: desc.clone(),
                debit: amt_base,
                credit: 0.0,
                tax_amount: round2(tax_amt * fx),
                tax_type: tax_type.clone(),
                tracking_option_id: tracking.clone(),
            });
        }

        // DR 820 GST (input tax)
        let gst_diff = round2(total_base - running_dr);
        if gst_diff.abs() > 0.0 {
            jlines.push(PendingJournalLine {
                account_code: "820".into(),
                description: format!("GST on Bill {inv_num}"),
                debit: if gst_diff > 0.0 { gst_diff } else { 0.0 },
                credit: if gst_diff < 0.0 { -gst_diff } else { 0.0 },
                tax_amount: tax_base,
                tax_type: "INPUT2".into(),
                tracking_option_id: String::new(),
            });
        }

        // CR 800 Accounts Payable
        jlines.push(PendingJournalLine {
            account_code: "800".into(),
            description: format!("Bill {inv_num} - {contact_name}"),
            debit: 0.0,
            credit: total_base,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });
    }

    let jid = post_journal(
        conn,
        &date,
        &inv_type,
        invoice_id,
        &inv_num,
        &format!("{inv_type} {inv_num} ({contact_name})"),
        &jlines,
    )?;

    conn.execute(
        "UPDATE invoices SET journal_id = ?1 WHERE id = ?2",
        params![jid, invoice_id],
    )
    .map_err(|e| e.to_string())?;

    Ok(jid)
}

pub fn post_payment_journal(
    conn: &Connection,
    payment_id: &str,
    invoice_type: &str,
    invoice_number: &str,
    bank_account_code: &str,
    date: &str,
    amount: f64,
    contact_name: &str,
) -> Result<String, String> {
    let amt = round2(amount);
    let (source_type, jlines) = if invoice_type == "ACCREC" {
        (
            "ACCRECPAYMENT",
            vec![
                PendingJournalLine {
                    account_code: bank_account_code.into(),
                    description: format!("Payment received: {invoice_number} - {contact_name}"),
                    debit: amt,
                    credit: 0.0,
                    tax_amount: 0.0,
                    tax_type: "NONE".into(),
                    tracking_option_id: String::new(),
                },
                PendingJournalLine {
                    account_code: "610".into(),
                    description: format!("Payment received: {invoice_number} - {contact_name}"),
                    debit: 0.0,
                    credit: amt,
                    tax_amount: 0.0,
                    tax_type: "NONE".into(),
                    tracking_option_id: String::new(),
                },
            ],
        )
    } else {
        (
            "ACCPAYPAYMENT",
            vec![
                PendingJournalLine {
                    account_code: "800".into(),
                    description: format!("Bill paid: {invoice_number} - {contact_name}"),
                    debit: amt,
                    credit: 0.0,
                    tax_amount: 0.0,
                    tax_type: "NONE".into(),
                    tracking_option_id: String::new(),
                },
                PendingJournalLine {
                    account_code: bank_account_code.into(),
                    description: format!("Bill paid: {invoice_number} - {contact_name}"),
                    debit: 0.0,
                    credit: amt,
                    tax_amount: 0.0,
                    tax_type: "NONE".into(),
                    tracking_option_id: String::new(),
                },
            ],
        )
    };

    let jid = post_journal(
        conn,
        date,
        source_type,
        payment_id,
        invoice_number,
        &format!("Payment {invoice_number} ({contact_name})"),
        &jlines,
    )?;

    conn.execute(
        "UPDATE payments SET journal_id = ?1 WHERE id = ?2",
        params![jid, payment_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(jid)
}

pub fn post_bank_transaction_journal(
    conn: &Connection,
    txn_id: &str,
    txn_type: &str,
    bank_account_code: &str,
    date: &str,
    reference: &str,
    contact_name: &str,
    lines: &[ComputedLine],
    total: f64,
    total_tax: f64,
) -> Result<String, String> {
    let is_receive = txn_type.starts_with("RECEIVE");
    let mut jlines = Vec::new();
    let total_r = round2(total);

    if is_receive {
        jlines.push(PendingJournalLine {
            account_code: bank_account_code.into(),
            description: format!("Receive Money - {contact_name}"),
            debit: total_r,
            credit: 0.0,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });
        let mut running_cr = 0.0;
        for l in lines {
            running_cr = round2(running_cr + l.line_amount);
            jlines.push(PendingJournalLine {
                account_code: l.account_code.clone(),
                description: l.description.clone(),
                debit: 0.0,
                credit: l.line_amount,
                tax_amount: l.tax_amount,
                tax_type: l.tax_type.clone(),
                tracking_option_id: l.tracking_option_id.clone(),
            });
        }
        let gst_diff = round2(total_r - running_cr);
        if gst_diff.abs() > 0.0 {
            jlines.push(PendingJournalLine {
                account_code: "820".into(),
                description: format!("GST on Receive Money - {contact_name}"),
                debit: if gst_diff < 0.0 { -gst_diff } else { 0.0 },
                credit: if gst_diff > 0.0 { gst_diff } else { 0.0 },
                tax_amount: total_tax,
                tax_type: "OUTPUT2".into(),
                tracking_option_id: String::new(),
            });
        }
    } else {
        let mut running_dr = 0.0;
        for l in lines {
            running_dr = round2(running_dr + l.line_amount);
            jlines.push(PendingJournalLine {
                account_code: l.account_code.clone(),
                description: l.description.clone(),
                debit: l.line_amount,
                credit: 0.0,
                tax_amount: l.tax_amount,
                tax_type: l.tax_type.clone(),
                tracking_option_id: l.tracking_option_id.clone(),
            });
        }
        let gst_diff = round2(total_r - running_dr);
        if gst_diff.abs() > 0.0 {
            jlines.push(PendingJournalLine {
                account_code: "820".into(),
                description: format!("GST on Spend Money - {contact_name}"),
                debit: if gst_diff > 0.0 { gst_diff } else { 0.0 },
                credit: if gst_diff < 0.0 { -gst_diff } else { 0.0 },
                tax_amount: total_tax,
                tax_type: "INPUT2".into(),
                tracking_option_id: String::new(),
            });
        }
        jlines.push(PendingJournalLine {
            account_code: bank_account_code.into(),
            description: format!("Spend Money - {contact_name}"),
            debit: 0.0,
            credit: total_r,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });
    }

    let source_type = if is_receive { "CASHREC" } else { "CASHPAID" };
    let jid = post_journal(
        conn,
        date,
        source_type,
        txn_id,
        reference,
        &format!("{txn_type} ({contact_name})"),
        &jlines,
    )?;

    conn.execute(
        "UPDATE bank_transactions SET journal_id = ?1 WHERE id = ?2",
        params![jid, txn_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(jid)
}

pub fn post_credit_note_journal(
    conn: &Connection,
    cn_id: &str,
    cn_type: &str,
    cn_number: &str,
    date: &str,
    contact_name: &str,
    lines: &[ComputedLine],
    total: f64,
    total_tax: f64,
) -> Result<String, String> {
    let mut jlines = Vec::new();
    let total_r = round2(total);

    if cn_type == "ACCRECCREDIT" {
        let mut running_dr = 0.0;
        for l in lines {
            running_dr = round2(running_dr + l.line_amount);
            jlines.push(PendingJournalLine {
                account_code: l.account_code.clone(),
                description: l.description.clone(),
                debit: l.line_amount,
                credit: 0.0,
                tax_amount: -l.tax_amount,
                tax_type: l.tax_type.clone(),
                tracking_option_id: l.tracking_option_id.clone(),
            });
        }
        let gst_diff = round2(total_r - running_dr);
        if gst_diff.abs() > 0.0 {
            jlines.push(PendingJournalLine {
                account_code: "820".into(),
                description: format!("GST Credit Note {cn_number}"),
                debit: if gst_diff > 0.0 { gst_diff } else { 0.0 },
                credit: if gst_diff < 0.0 { -gst_diff } else { 0.0 },
                tax_amount: -total_tax,
                tax_type: "OUTPUT2".into(),
                tracking_option_id: String::new(),
            });
        }
        jlines.push(PendingJournalLine {
            account_code: "610".into(),
            description: format!("Credit Note {cn_number} - {contact_name}"),
            debit: 0.0,
            credit: total_r,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });
    } else {
        jlines.push(PendingJournalLine {
            account_code: "800".into(),
            description: format!("Supplier Credit Note {cn_number} - {contact_name}"),
            debit: total_r,
            credit: 0.0,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });
        let mut running_cr = 0.0;
        for l in lines {
            running_cr = round2(running_cr + l.line_amount);
            jlines.push(PendingJournalLine {
                account_code: l.account_code.clone(),
                description: l.description.clone(),
                debit: 0.0,
                credit: l.line_amount,
                tax_amount: -l.tax_amount,
                tax_type: l.tax_type.clone(),
                tracking_option_id: l.tracking_option_id.clone(),
            });
        }
        let gst_diff = round2(total_r - running_cr);
        if gst_diff.abs() > 0.0 {
            jlines.push(PendingJournalLine {
                account_code: "820".into(),
                description: format!("GST Supplier Credit Note {cn_number}"),
                debit: if gst_diff < 0.0 { -gst_diff } else { 0.0 },
                credit: if gst_diff > 0.0 { gst_diff } else { 0.0 },
                tax_amount: -total_tax,
                tax_type: "INPUT2".into(),
                tracking_option_id: String::new(),
            });
        }
    }

    let jid = post_journal(
        conn,
        date,
        cn_type,
        cn_id,
        cn_number,
        &format!("Credit Note {cn_number} ({contact_name})"),
        &jlines,
    )?;

    conn.execute(
        "UPDATE credit_notes SET journal_id = ?1 WHERE id = ?2",
        params![jid, cn_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(jid)
}

pub fn account_balance(conn: &Connection, account_code: &str, as_of: Option<&str>) -> f64 {
    let sql = if as_of.is_some() {
        "SELECT COALESCE(SUM(jl.debit - jl.credit), 0.0)
         FROM journal_lines jl
         JOIN journals j ON j.id = jl.journal_id
         WHERE jl.account_code = ?1 AND j.journal_date <= ?2"
    } else {
        "SELECT COALESCE(SUM(debit - credit), 0.0) FROM journal_lines WHERE account_code = ?1"
    };

    let bal: f64 = if let Some(d) = as_of {
        conn.query_row(sql, params![account_code, d], |r| r.get(0)).unwrap_or(0.0)
    } else {
        conn.query_row(sql, params![account_code], |r| r.get(0)).unwrap_or(0.0)
    };
    round2(bal)
}
