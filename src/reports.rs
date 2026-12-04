use crate::ledger::{now_iso, round2};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;

pub fn today_str() -> String {
    Utc::now().format("%Y-%m-%d").to_string()
}

pub fn profit_and_loss(conn: &Connection, from_date: &str, to_date: &str) -> Result<Value, String> {
    let mut stmt = conn
        .prepare(
            "SELECT a.code, a.name, a.account_type, a.account_class,
                    COALESCE(SUM(jl.debit), 0.0) AS dr,
                    COALESCE(SUM(jl.credit), 0.0) AS cr
             FROM accounts a
             LEFT JOIN journal_lines jl ON jl.account_code = a.code
             LEFT JOIN journals j ON j.id = jl.journal_id
             WHERE a.account_class IN ('REVENUE', 'EXPENSE')
               AND (j.journal_date IS NULL OR (j.journal_date >= ?1 AND j.journal_date <= ?2))
             GROUP BY a.code, a.name, a.account_type, a.account_class
             ORDER BY a.code",
        )
        .map_err(|e| e.to_string())?;

    let mut trading_income = Vec::new();
    let mut cost_of_sales = Vec::new();
    let mut other_income = Vec::new();
    let mut operating_expenses = Vec::new();

    let mut total_trading_income = 0.0;
    let mut total_cos = 0.0;
    let mut total_other_income = 0.0;
    let mut total_opex = 0.0;

    let rows = stmt
        .query_map(params![from_date, to_date], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows {
        let (code, name, acc_type, acc_class, dr, cr) = row.map_err(|e| e.to_string())?;
        let amount = if acc_class == "REVENUE" {
            round2(cr - dr)
        } else {
            round2(dr - cr)
        };
        if amount == 0.0 {
            continue;
        }
        let item = json!({ "code": code, "name": name, "account_type": acc_type, "amount": amount });
        match acc_type.as_str() {
            "REVENUE" | "SALES" => {
                total_trading_income = round2(total_trading_income + amount);
                trading_income.push(item);
            }
            "OTHERINCOME" => {
                total_other_income = round2(total_other_income + amount);
                other_income.push(item);
            }
            "DIRECTCOSTS" => {
                total_cos = round2(total_cos + amount);
                cost_of_sales.push(item);
            }
            _ => {
                total_opex = round2(total_opex + amount);
                operating_expenses.push(item);
            }
        }
    }

    let gross_profit = round2(total_trading_income - total_cos);
    let net_profit = round2(gross_profit + total_other_income - total_opex);

    Ok(json!({
        "report_name": "Profit and Loss",
        "from_date": from_date,
        "to_date": to_date,
        "trading_income": trading_income,
        "total_trading_income": total_trading_income,
        "cost_of_sales": cost_of_sales,
        "total_cost_of_sales": total_cos,
        "gross_profit": gross_profit,
        "other_income": other_income,
        "total_other_income": total_other_income,
        "operating_expenses": operating_expenses,
        "total_operating_expenses": total_opex,
        "net_profit": net_profit,
    }))
}

pub fn balance_sheet(conn: &Connection, as_of_date: &str) -> Result<Value, String> {
    let mut stmt = conn
        .prepare(
            "SELECT a.code, a.name, a.account_type, a.account_class,
                    COALESCE(SUM(jl.debit), 0.0) AS dr,
                    COALESCE(SUM(jl.credit), 0.0) AS cr
             FROM accounts a
             LEFT JOIN journal_lines jl ON jl.account_code = a.code
             LEFT JOIN journals j ON j.id = jl.journal_id
             WHERE j.journal_date IS NULL OR j.journal_date <= ?1
             GROUP BY a.code, a.name, a.account_type, a.account_class
             ORDER BY a.code",
        )
        .map_err(|e| e.to_string())?;

    let mut bank = Vec::new();
    let mut current_assets = Vec::new();
    let mut fixed_assets = Vec::new();
    let mut current_liabilities = Vec::new();
    let mut non_current_liabilities = Vec::new();
    let mut equity = Vec::new();

    let mut total_bank = 0.0;
    let mut total_current_assets = 0.0;
    let mut total_fixed_assets = 0.0;
    let mut total_current_liab = 0.0;
    let mut total_non_current_liab = 0.0;
    let mut total_equity_accounts = 0.0;
    let mut current_year_earnings = 0.0;

    let rows = stmt
        .query_map(params![as_of_date], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows {
        let (code, name, acc_type, acc_class, dr, cr) = row.map_err(|e| e.to_string())?;
        match acc_class.as_str() {
            "REVENUE" => {
                current_year_earnings = round2(current_year_earnings + (cr - dr));
            }
            "EXPENSE" => {
                current_year_earnings = round2(current_year_earnings - (dr - cr));
            }
            "ASSET" => {
                let bal = round2(dr - cr);
                if bal == 0.0 { continue; }
                let item = json!({ "code": code, "name": name, "account_type": acc_type, "amount": bal });
                match acc_type.as_str() {
                    "BANK" => {
                        total_bank = round2(total_bank + bal);
                        bank.push(item);
                    }
                    "FIXED" | "NONCURRENT" => {
                        total_fixed_assets = round2(total_fixed_assets + bal);
                        fixed_assets.push(item);
                    }
                    _ => {
                        total_current_assets = round2(total_current_assets + bal);
                        current_assets.push(item);
                    }
                }
            }
            "LIABILITY" => {
                let bal = round2(cr - dr);
                if bal == 0.0 { continue; }
                let item = json!({ "code": code, "name": name, "account_type": acc_type, "amount": bal });
                if acc_type == "TERMLIAB" || acc_type == "LIABILITY" {
                    total_non_current_liab = round2(total_non_current_liab + bal);
                    non_current_liabilities.push(item);
                } else {
                    total_current_liab = round2(total_current_liab + bal);
                    current_liabilities.push(item);
                }
            }
            "EQUITY" => {
                let bal = round2(cr - dr);
                if bal == 0.0 { continue; }
                total_equity_accounts = round2(total_equity_accounts + bal);
                equity.push(json!({ "code": code, "name": name, "account_type": acc_type, "amount": bal }));
            }
            _ => {}
        }
    }

    if current_year_earnings != 0.0 {
        equity.push(json!({
            "code": "CYE",
            "name": "Current Year Earnings",
            "account_type": "EQUITY",
            "amount": current_year_earnings
        }));
    }

    let total_assets = round2(total_bank + total_current_assets + total_fixed_assets);
    let total_liabilities = round2(total_current_liab + total_non_current_liab);
    let net_assets = round2(total_assets - total_liabilities);
    let total_equity = round2(total_equity_accounts + current_year_earnings);

    Ok(json!({
        "report_name": "Balance Sheet",
        "as_of_date": as_of_date,
        "bank": bank,
        "total_bank": total_bank,
        "current_assets": current_assets,
        "total_current_assets": total_current_assets,
        "fixed_assets": fixed_assets,
        "total_fixed_assets": total_fixed_assets,
        "total_assets": total_assets,
        "current_liabilities": current_liabilities,
        "total_current_liabilities": total_current_liab,
        "non_current_liabilities": non_current_liabilities,
        "total_non_current_liabilities": total_non_current_liab,
        "total_liabilities": total_liabilities,
        "net_assets": net_assets,
        "equity": equity,
        "total_equity": total_equity,
        "balanced": (net_assets - total_equity).abs() < 0.02,
    }))
}

pub fn trial_balance(conn: &Connection, as_of_date: &str) -> Result<Value, String> {
    let mut stmt = conn
        .prepare(
            "SELECT a.code, a.name, a.account_type, a.account_class,
                    COALESCE(SUM(jl.debit), 0.0) AS dr,
                    COALESCE(SUM(jl.credit), 0.0) AS cr
             FROM accounts a
             JOIN journal_lines jl ON jl.account_code = a.code
             JOIN journals j ON j.id = jl.journal_id
             WHERE j.journal_date <= ?1
             GROUP BY a.code, a.name, a.account_type, a.account_class
             ORDER BY a.code",
        )
        .map_err(|e| e.to_string())?;

    let mut rows_out = Vec::new();
    let mut total_dr = 0.0;
    let mut total_cr = 0.0;

    let rows = stmt
        .query_map(params![as_of_date], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows {
        let (code, name, acc_type, acc_class, dr, cr) = row.map_err(|e| e.to_string())?;
        let net = round2(dr - cr);
        if net == 0.0 && dr == 0.0 && cr == 0.0 {
            continue;
        }
        let ytd_dr = if net > 0.0 { net } else { 0.0 };
        let ytd_cr = if net < 0.0 { -net } else { 0.0 };
        total_dr = round2(total_dr + ytd_dr);
        total_cr = round2(total_cr + ytd_cr);

        rows_out.push(json!({
            "code": code,
            "name": name,
            "account_type": acc_type,
            "account_class": acc_class,
            "period_debit": round2(dr),
            "period_credit": round2(cr),
            "ytd_debit": ytd_dr,
            "ytd_credit": ytd_cr,
        }));
    }

    Ok(json!({
        "report_name": "Trial Balance",
        "as_of_date": as_of_date,
        "rows": rows_out,
        "total_debit": total_dr,
        "total_credit": total_cr,
        "balanced": (total_dr - total_cr).abs() < 0.02,
    }))
}

pub fn general_ledger(
    conn: &Connection,
    from_date: &str,
    to_date: &str,
    account_code: Option<&str>,
) -> Result<Value, String> {
    let sql = if account_code.is_some() {
        "SELECT j.journal_date, j.journal_number, j.source_type, j.reference, j.narration,
                jl.account_code, jl.account_name, jl.description, jl.debit, jl.credit, jl.tax_type
         FROM journal_lines jl
         JOIN journals j ON j.id = jl.journal_id
         WHERE j.journal_date >= ?1 AND j.journal_date <= ?2 AND jl.account_code = ?3
         ORDER BY jl.account_code, j.journal_date, j.journal_number"
    } else {
        "SELECT j.journal_date, j.journal_number, j.source_type, j.reference, j.narration,
                jl.account_code, jl.account_name, jl.description, jl.debit, jl.credit, jl.tax_type
         FROM journal_lines jl
         JOIN journals j ON j.id = jl.journal_id
         WHERE j.journal_date >= ?1 AND j.journal_date <= ?2
         ORDER BY jl.account_code, j.journal_date, j.journal_number"
    };

    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let mut entries = Vec::new();
    let mut running_by_acc: BTreeMap<String, f64> = BTreeMap::new();

    let mapper = |r: &rusqlite::Row| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, f64>(8)?,
            r.get::<_, f64>(9)?,
            r.get::<_, String>(10)?,
        ))
    };

    let rows: Vec<_> = if let Some(ac) = account_code {
        stmt.query_map(params![from_date, to_date, ac], mapper)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    } else {
        stmt.query_map(params![from_date, to_date], mapper)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    for (date, jnum, stype, refr, narr, acode, aname, desc, dr, cr, ttype) in rows {
        let bal = running_by_acc.entry(acode.clone()).or_insert(0.0);
        *bal = round2(*bal + dr - cr);
        entries.push(json!({
            "date": date,
            "journal_number": jnum,
            "source_type": stype,
            "reference": refr,
            "narration": narr,
            "account_code": acode,
            "account_name": aname,
            "description": desc,
            "debit": round2(dr),
            "credit": round2(cr),
            "running_balance": *bal,
            "tax_type": ttype,
        }));
    }

    Ok(json!({
        "report_name": "Account Transactions / General Ledger",
        "from_date": from_date,
        "to_date": to_date,
        "account_code": account_code,
        "entries": entries,
    }))
}

pub fn aged_report(conn: &Connection, invoice_type: &str, as_of_date: &str) -> Result<Value, String> {
    let as_of = NaiveDate::parse_from_str(as_of_date, "%Y-%m-%d")
        .unwrap_or_else(|_| Utc::now().date_naive());

    let mut stmt = conn
        .prepare(
            "SELECT c.id, c.name, i.invoice_number, i.date, i.due_date, i.amount_due
             FROM invoices i
             JOIN contacts c ON c.id = i.contact_id
             WHERE i.invoice_type = ?1
               AND i.status = 'AUTHORISED'
               AND i.amount_due > 0.005
             ORDER BY c.name, i.due_date",
        )
        .map_err(|e| e.to_string())?;

    let mut by_contact: BTreeMap<String, (String, f64, f64, f64, f64, f64, Vec<Value>)> = BTreeMap::new();

    let rows = stmt
        .query_map(params![invoice_type], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, f64>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows {
        let (cid, cname, inum, date, due_str, due_amt) = row.map_err(|e| e.to_string())?;
        let due_d = NaiveDate::parse_from_str(&due_str, "%Y-%m-%d").unwrap_or(as_of);
        let days_overdue = (as_of - due_d).num_days();

        let entry = by_contact
            .entry(cid.clone())
            .or_insert_with(|| (cname.clone(), 0.0, 0.0, 0.0, 0.0, 0.0, Vec::new()));

        if days_overdue <= 0 {
            entry.1 = round2(entry.1 + due_amt);
        } else if days_overdue <= 30 {
            entry.2 = round2(entry.2 + due_amt);
        } else if days_overdue <= 60 {
            entry.3 = round2(entry.3 + due_amt);
        } else if days_overdue <= 90 {
            entry.4 = round2(entry.4 + due_amt);
        } else {
            entry.5 = round2(entry.5 + due_amt);
        }

        entry.6.push(json!({
            "invoice_number": inum,
            "date": date,
            "due_date": due_str,
            "days_overdue": days_overdue.max(0),
            "amount_due": round2(due_amt),
        }));
    }

    let mut contacts_out = Vec::new();
    let (mut t_cur, mut t_30, mut t_60, mut t_90, mut t_90p) = (0.0, 0.0, 0.0, 0.0, 0.0);

    for (cid, (cname, cur, d30, d60, d90, d90p, items)) in by_contact {
        let tot = round2(cur + d30 + d60 + d90 + d90p);
        t_cur = round2(t_cur + cur);
        t_30 = round2(t_30 + d30);
        t_60 = round2(t_60 + d60);
        t_90 = round2(t_90 + d90);
        t_90p = round2(t_90p + d90p);
        contacts_out.push(json!({
            "contact_id": cid,
            "contact_name": cname,
            "current": cur,
            "days_1_30": d30,
            "days_31_60": d60,
            "days_61_90": d90,
            "days_90_plus": d90p,
            "total": tot,
            "invoices": items,
        }));
    }

    Ok(json!({
        "report_name": if invoice_type == "ACCREC" { "Aged Receivables Summary" } else { "Aged Payables Summary" },
        "as_of_date": as_of_date,
        "contacts": contacts_out,
        "totals": {
            "current": t_cur,
            "days_1_30": t_30,
            "days_31_60": t_60,
            "days_61_90": t_90,
            "days_90_plus": t_90p,
            "total": round2(t_cur + t_30 + t_60 + t_90 + t_90p),
        }
    }))
}

pub fn bank_summary(conn: &Connection, from_date: &str, to_date: &str) -> Result<Value, String> {
    let mut stmt = conn
        .prepare("SELECT code, name, bank_account_number FROM accounts WHERE account_type = 'BANK' ORDER BY code")
        .map_err(|e| e.to_string())?;
    let banks: Vec<(String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut accounts_out = Vec::new();
    let mut total_opening = 0.0;
    let mut total_received = 0.0;
    let mut total_spent = 0.0;
    let mut total_closing = 0.0;

    for (code, name, num) in banks {
        let opening: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(jl.debit - jl.credit), 0.0)
                 FROM journal_lines jl JOIN journals j ON j.id = jl.journal_id
                 WHERE jl.account_code = ?1 AND j.journal_date < ?2",
                params![code, from_date],
                |r| r.get(0),
            )
            .unwrap_or(0.0);

        let (received, spent): (f64, f64) = conn
            .query_row(
                "SELECT COALESCE(SUM(jl.debit), 0.0), COALESCE(SUM(jl.credit), 0.0)
                 FROM journal_lines jl JOIN journals j ON j.id = jl.journal_id
                 WHERE jl.account_code = ?1 AND j.journal_date >= ?2 AND j.journal_date <= ?3",
                params![code, from_date, to_date],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or((0.0, 0.0));

        let closing = round2(opening + received - spent);
        let stmt_bal: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(amount), 0.0) FROM bank_statement_lines
                 WHERE bank_account_code = ?1 AND status != 'DELETED' AND date <= ?2",
                params![code, to_date],
                |r| r.get(0),
            )
            .unwrap_or(0.0);
        let unreconciled_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM bank_statement_lines
                 WHERE bank_account_code = ?1 AND status = 'UNRECONCILED'",
                params![code],
                |r| r.get(0),
            )
            .unwrap_or(0);

        total_opening = round2(total_opening + opening);
        total_received = round2(total_received + received);
        total_spent = round2(total_spent + spent);
        total_closing = round2(total_closing + closing);

        accounts_out.push(json!({
            "code": code,
            "name": name,
            "bank_account_number": num,
            "opening_balance": round2(opening),
            "cash_received": round2(received),
            "cash_spent": round2(spent),
            "closing_balance": closing,
            "statement_balance": round2(stmt_bal),
            "unreconciled_count": unreconciled_count,
        }));
    }

    Ok(json!({
        "report_name": "Bank Summary",
        "from_date": from_date,
        "to_date": to_date,
        "accounts": accounts_out,
        "totals": {
            "opening_balance": total_opening,
            "cash_received": total_received,
            "cash_spent": total_spent,
            "closing_balance": total_closing,
        }
    }))
}

pub fn gst_return_preview(conn: &Connection, from_date: &str, to_date: &str) -> Result<Value, String> {
    // Compute NZ GST101A boxes directly from posted GL journal lines with tax types
    // Box 5: Total Sales and Income (GST Inclusive)
    // Box 6: Zero-rated supplies
    // Box 7: Box 5 - Box 6
    // Box 8: GST Collected (Box 7 * 3/23 or exact OUTPUT2 tax_amount)
    // Box 11: Total Purchases and Expenses (GST Inclusive)
    // Box 13: GST Credit (INPUT2 tax_amount)
    // Box 15: Net GST to Pay (Box 8 - Box 13; negative = refund)

    let mut stmt = conn
        .prepare(
            "SELECT jl.tax_type, jl.account_code, jl.account_name, j.journal_date, j.reference,
                    jl.description, jl.debit, jl.credit, jl.tax_amount
             FROM journal_lines jl
             JOIN journals j ON j.id = jl.journal_id
             WHERE j.journal_date >= ?1 AND j.journal_date <= ?2
               AND jl.tax_type IN ('OUTPUT2', 'INPUT2', 'ZERORATEDOUTPUT', 'ZERORATEDINPUT', 'ZERORATED')
               AND jl.account_code != '820'
             ORDER BY j.journal_date",
        )
        .map_err(|e| e.to_string())?;

    let mut total_sales_excl = 0.0;
    let mut zero_rated_sales = 0.0;
    let mut gst_collected = 0.0;
    let mut total_purchases_excl = 0.0;
    let mut gst_credit = 0.0;
    let mut audit_lines = Vec::new();

    let rows = stmt
        .query_map(params![from_date, to_date], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, f64>(6)?,
                r.get::<_, f64>(7)?,
                r.get::<_, f64>(8)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows {
        let (ttype, acode, aname, jdate, refr, desc, dr, cr, tax_amt) = row.map_err(|e| e.to_string())?;
        let net_signed = round2(cr - dr); // positive for sales credit, negative for purchase debit
        match ttype.as_str() {
            "OUTPUT2" => {
                total_sales_excl = round2(total_sales_excl + net_signed);
                gst_collected = round2(gst_collected + tax_amt);
            }
            "ZERORATEDOUTPUT" | "ZERORATED" => {
                zero_rated_sales = round2(zero_rated_sales + net_signed);
            }
            "INPUT2" => {
                let purch_net = round2(dr - cr);
                total_purchases_excl = round2(total_purchases_excl + purch_net);
                gst_credit = round2(gst_credit + tax_amt);
            }
            _ => {}
        }
        audit_lines.push(json!({
            "date": jdate,
            "reference": refr,
            "account_code": acode,
            "account_name": aname,
            "description": desc,
            "tax_type": ttype,
            "net_amount": round2(if ttype == "INPUT2" { dr - cr } else { cr - dr }),
            "tax_amount": round2(tax_amt),
        }));
    }

    let box5 = round2(total_sales_excl + gst_collected + zero_rated_sales);
    let box6 = round2(zero_rated_sales);
    let box7 = round2(box5 - box6);
    let box8 = round2(gst_collected);
    let box11 = round2(total_purchases_excl + gst_credit);
    let box13 = round2(gst_credit);
    let box15 = round2(box8 - box13);

    Ok(json!({
        "report_name": "GST Return (NZ IRD GST101A)",
        "period_start": from_date,
        "period_end": to_date,
        "box5_total_sales": box5,
        "box6_zero_rated": box6,
        "box7_net_sales": box7,
        "box8_gst_collected": box8,
        "box11_total_purchases": box11,
        "box13_gst_credit": box13,
        "box15_net_gst": box15,
        "net_direction": if box15 >= 0.0 { "TO_PAY" } else { "REFUND" },
        "audit_lines": audit_lines,
    }))
}

pub fn file_gst_return(conn: &Connection, from_date: &str, to_date: &str, due_date: &str) -> Result<Value, String> {
    let preview = gst_return_preview(conn, from_date, to_date)?;
    let id = Uuid::new_v4().to_string();
    let filed_at = now_iso();
    conn.execute(
        "INSERT INTO gst_returns (id, period_start, period_end, due_date, box5_total_sales, box6_zero_rated, box7_net_sales, box8_gst_collected, box11_total_purchases, box13_gst_credit, box15_net_gst, status, filed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'FILED', ?12)",
        params![
            id,
            from_date,
            to_date,
            due_date,
            preview["box5_total_sales"].as_f64().unwrap_or(0.0),
            preview["box6_zero_rated"].as_f64().unwrap_or(0.0),
            preview["box7_net_sales"].as_f64().unwrap_or(0.0),
            preview["box8_gst_collected"].as_f64().unwrap_or(0.0),
            preview["box11_total_purchases"].as_f64().unwrap_or(0.0),
            preview["box13_gst_credit"].as_f64().unwrap_or(0.0),
            preview["box15_net_gst"].as_f64().unwrap_or(0.0),
            filed_at,
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(json!({ "id": id, "status": "FILED", "filed_at": filed_at, "return": preview }))
}

pub fn executive_summary(conn: &Connection, as_of_date: &str) -> Result<Value, String> {
    let year_start = format!("{}-01-01", &as_of_date[0..4]);
    let pnl = profit_and_loss(conn, &year_start, as_of_date)?;
    let bs = balance_sheet(conn, as_of_date)?;

    let income = pnl["total_trading_income"].as_f64().unwrap_or(0.0);
    let gross_profit = pnl["gross_profit"].as_f64().unwrap_or(0.0);
    let net_profit = pnl["net_profit"].as_f64().unwrap_or(0.0);
    let cash = bs["total_bank"].as_f64().unwrap_or(0.0);
    let current_assets = bs["total_current_assets"].as_f64().unwrap_or(0.0) + cash;
    let current_liab = bs["total_current_liabilities"].as_f64().unwrap_or(0.0);

    let gross_margin_pct = if income > 0.0 { round2(gross_profit / income * 100.0) } else { 0.0 };
    let net_margin_pct = if income > 0.0 { round2(net_profit / income * 100.0) } else { 0.0 };
    let current_ratio = if current_liab > 0.0 { round2(current_assets / current_liab) } else { 0.0 };

    let ar_total: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'AUTHORISED'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    let ap_total: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'AUTHORISED'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    Ok(json!({
        "report_name": "Executive Summary",
        "as_of_date": as_of_date,
        "cash_position": round2(cash),
        "income_ytd": round2(income),
        "gross_profit_ytd": round2(gross_profit),
        "net_profit_ytd": round2(net_profit),
        "gross_profit_margin_pct": gross_margin_pct,
        "net_profit_margin_pct": net_margin_pct,
        "accounts_receivable": round2(ar_total),
        "accounts_payable": round2(ap_total),
        "working_capital": round2(current_assets - current_liab),
        "current_ratio": current_ratio,
        "total_assets": bs["total_assets"],
        "total_liabilities": bs["total_liabilities"],
        "net_assets": bs["net_assets"],
    }))
}

pub fn cashflow_analytics(conn: &Connection) -> Result<Value, String> {
    let today = Utc::now().date_naive();
    let today_s = today.format("%Y-%m-%d").to_string();

    let current_cash: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(jl.debit - jl.credit), 0.0)
             FROM journal_lines jl
             JOIN accounts a ON a.code = jl.account_code
             WHERE a.account_type = 'BANK'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    // Monthly cash in & out over last 6 months
    let mut monthly = Vec::new();
    for offset in (0..6).rev() {
        let target = today - Duration::days(offset * 30);
        let ym = format!("{:04}-{:02}", target.year(), target.month());
        let (cash_in, cash_out): (f64, f64) = conn
            .query_row(
                "SELECT COALESCE(SUM(jl.debit), 0.0), COALESCE(SUM(jl.credit), 0.0)
                 FROM journal_lines jl
                 JOIN journals j ON j.id = jl.journal_id
                 JOIN accounts a ON a.code = jl.account_code
                 WHERE a.account_type = 'BANK' AND substr(j.journal_date, 1, 7) = ?1",
                params![ym],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or((0.0, 0.0));
        monthly.push(json!({
            "month": ym,
            "cash_in": round2(cash_in),
            "cash_out": round2(cash_out),
            "net": round2(cash_in - cash_out),
        }));
    }

    // 30-day & 90-day projected cashflow from unpaid invoices & bills
    let d30 = (today + Duration::days(30)).format("%Y-%m-%d").to_string();
    let d90 = (today + Duration::days(90)).format("%Y-%m-%d").to_string();

    let in_30: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'AUTHORISED' AND due_date <= ?1",
            params![d30],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    let out_30: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'AUTHORISED' AND due_date <= ?1",
            params![d30],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    let in_90: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCREC' AND status = 'AUTHORISED' AND due_date <= ?1",
            params![d90],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    let out_90: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(amount_due), 0.0) FROM invoices WHERE invoice_type = 'ACCPAY' AND status = 'AUTHORISED' AND due_date <= ?1",
            params![d90],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    let exec = executive_summary(conn, &today_s)?;

    Ok(json!({
        "as_of_date": today_s,
        "current_cash": round2(current_cash),
        "projected_30_days": {
            "expected_in": round2(in_30),
            "expected_out": round2(out_30),
            "projected_balance": round2(current_cash + in_30 - out_30),
        },
        "projected_90_days": {
            "expected_in": round2(in_90),
            "expected_out": round2(out_90),
            "projected_balance": round2(current_cash + in_90 - out_90),
        },
        "monthly_cashflow": monthly,
        "snapshot": exec,
    }))
}

pub fn budget_variance(conn: &Connection, year: i32) -> Result<Value, String> {
    let mut stmt = conn
        .prepare(
            "SELECT b.id, b.name, b.account_code, a.name, a.account_class,
                    b.m1+b.m2+b.m3+b.m4+b.m5+b.m6+b.m7+b.m8+b.m9+b.m10+b.m11+b.m12 AS annual_budget
             FROM budgets b
             JOIN accounts a ON a.code = b.account_code
             WHERE b.period_year = ?1
             ORDER BY b.account_code",
        )
        .map_err(|e| e.to_string())?;

    let from_d = format!("{year}-01-01");
    let to_d = format!("{year}-12-31");
    let mut rows_out = Vec::new();

    let rows = stmt
        .query_map(params![year], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, f64>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    for row in rows {
        let (id, bname, acode, aname, aclass, budget_amt) = row.map_err(|e| e.to_string())?;
        let (dr, cr): (f64, f64) = conn
            .query_row(
                "SELECT COALESCE(SUM(jl.debit), 0.0), COALESCE(SUM(jl.credit), 0.0)
                 FROM journal_lines jl JOIN journals j ON j.id = jl.journal_id
                 WHERE jl.account_code = ?1 AND j.journal_date >= ?2 AND j.journal_date <= ?3",
                params![acode, from_d, to_d],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or((0.0, 0.0));
        let actual = if aclass == "REVENUE" { round2(cr - dr) } else { round2(dr - cr) };
        let variance = round2(actual - budget_amt);
        let pct = if budget_amt.abs() > 0.01 { round2(variance / budget_amt * 100.0) } else { 0.0 };
        rows_out.push(json!({
            "id": id,
            "budget_name": bname,
            "account_code": acode,
            "account_name": aname,
            "account_class": aclass,
            "actual": actual,
            "budget": round2(budget_amt),
            "variance": variance,
            "variance_pct": pct,
        }));
    }

    Ok(json!({
        "report_name": "Budget Variance",
        "year": year,
        "rows": rows_out,
    }))
}
