use crate::ledger::{PendingJournalLine, now_iso, post_journal, record_history, round2};
use rusqlite::{Connection, params};
use uuid::Uuid;

pub struct PayCalculation {
    pub ordinary_hours: f64,
    pub gross_earnings: f64,
    pub paye_tax: f64,
    pub acc_levy: f64,
    pub kiwisaver_employee: f64,
    pub kiwisaver_employer: f64,
    pub net_pay: f64,
}

/// NZ IRD progressive income tax brackets (2025/2026 rates)
/// - $0 - $15,600: 10.5%
/// - $15,601 - $53,500: 17.5%
/// - $53,501 - $78,100: 30.0%
/// - $78,101 - $180,000: 33.0%
/// - $180,001+: 39.0%
pub fn annual_nz_income_tax(annual_income: f64) -> f64 {
    let mut tax = 0.0;
    let brackets = [
        (15600.0, 0.105),
        (53500.0, 0.175),
        (78100.0, 0.30),
        (180000.0, 0.33),
        (f64::INFINITY, 0.39),
    ];
    let mut prev = 0.0;
    for (limit, rate) in brackets {
        if annual_income <= prev {
            break;
        }
        let taxable = (annual_income.min(limit) - prev).max(0.0);
        tax += taxable * rate;
        prev = limit;
    }
    round2(tax)
}

pub fn periods_per_year(pay_frequency: &str) -> f64 {
    match pay_frequency {
        "WEEKLY" => 52.0,
        "MONTHLY" => 12.0,
        _ => 26.0, // FORTNIGHTLY
    }
}

pub fn calculate_employee_pay(
    pay_frequency: &str,
    tax_code: &str,
    salary_annual: f64,
    hourly_rate: f64,
    hours_per_week: f64,
    ks_emp_rate: f64,
    ks_er_rate: f64,
    override_hours: Option<f64>,
) -> PayCalculation {
    let periods = periods_per_year(pay_frequency);
    let default_hours = match pay_frequency {
        "WEEKLY" => hours_per_week,
        "MONTHLY" => round2(hours_per_week * 52.0 / 12.0),
        _ => hours_per_week * 2.0,
    };
    let ordinary_hours = override_hours.unwrap_or(default_hours);

    let gross = if salary_annual > 0.0 && override_hours.is_none() {
        round2(salary_annual / periods)
    } else if hourly_rate > 0.0 {
        round2(hourly_rate * ordinary_hours)
    } else {
        round2(salary_annual / periods)
    };

    let annualised = gross * periods;
    let paye_tax = match tax_code {
        "S" => round2(gross * 0.175),
        "SH" => round2(gross * 0.30),
        "ST" => round2(gross * 0.33),
        "SA" => round2(gross * 0.39),
        _ => round2(annual_nz_income_tax(annualised) / periods),
    };

    // NZ ACC Earner Levy (1.60% up to cap $142,283/yr)
    let acc_cap_period = 142283.0 / periods;
    let acc_levy = round2(gross.min(acc_cap_period) * 0.016);

    let ks_emp = round2(gross * (ks_emp_rate / 100.0));
    let ks_er = round2(gross * (ks_er_rate / 100.0));

    let net_pay = round2(gross - paye_tax - acc_levy - ks_emp);

    PayCalculation {
        ordinary_hours,
        gross_earnings: gross,
        paye_tax,
        acc_levy,
        kiwisaver_employee: ks_emp,
        kiwisaver_employer: ks_er,
        net_pay,
    }
}

pub fn create_draft_pay_run(
    conn: &Connection,
    pay_frequency: &str,
    period_start: &str,
    period_end: &str,
    payment_date: &str,
) -> Result<String, String> {
    let pr_id = Uuid::new_v4().to_string();
    let ts = now_iso();

    let mut stmt = conn
        .prepare(
            "SELECT id, first_name, last_name, tax_code, salary_annual, hourly_rate, hours_per_week, kiwisaver_employee_rate, kiwisaver_employer_rate
             FROM employees WHERE status = 'ACTIVE'",
        )
        .map_err(|e| e.to_string())?;

    let emps: Vec<(String, String, String, String, f64, f64, f64, f64, f64)> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    conn.execute(
        "INSERT INTO pay_runs (id, pay_frequency, period_start, period_end, payment_date, status, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'DRAFT', ?6)",
        params![pr_id, pay_frequency, period_start, period_end, payment_date, ts],
    )
    .map_err(|e| e.to_string())?;

    let mut t_gross = 0.0;
    let mut t_paye = 0.0;
    let mut t_ks_emp = 0.0;
    let mut t_ks_er = 0.0;
    let mut t_net = 0.0;

    for (emp_id, fname, lname, tax_code, sal, hr, hpw, ks_e, ks_r) in emps {
        let calc = calculate_employee_pay(pay_frequency, &tax_code, sal, hr, hpw, ks_e, ks_r, None);
        let full_name = format!("{fname} {lname}");
        conn.execute(
            "INSERT INTO payslips (id, pay_run_id, employee_id, employee_name, ordinary_hours, gross_earnings, paye_tax, acc_levy, kiwisaver_employee, kiwisaver_employer, other_deductions, reimbursements, net_pay, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0.0, 0.0, ?11, '')",
            params![
                Uuid::new_v4().to_string(),
                pr_id,
                emp_id,
                full_name,
                calc.ordinary_hours,
                calc.gross_earnings,
                calc.paye_tax,
                calc.acc_levy,
                calc.kiwisaver_employee,
                calc.kiwisaver_employer,
                calc.net_pay,
            ],
        )
        .map_err(|e| e.to_string())?;

        t_gross = round2(t_gross + calc.gross_earnings);
        t_paye = round2(t_paye + calc.paye_tax + calc.acc_levy);
        t_ks_emp = round2(t_ks_emp + calc.kiwisaver_employee);
        t_ks_er = round2(t_ks_er + calc.kiwisaver_employer);
        t_net = round2(t_net + calc.net_pay);
    }

    conn.execute(
        "UPDATE pay_runs SET total_gross = ?1, total_paye = ?2, total_kiwisaver_emp = ?3, total_kiwisaver_er = ?4, total_net = ?5 WHERE id = ?6",
        params![t_gross, t_paye, t_ks_emp, t_ks_er, t_net, pr_id],
    )
    .map_err(|e| e.to_string())?;

    record_history(
        conn,
        "PAYRUN",
        &pr_id,
        "CREATED",
        &format!("Draft pay run created for {period_start} to {period_end}"),
    );
    Ok(pr_id)
}

pub fn post_pay_run(conn: &Connection, pay_run_id: &str, bank_account_code: &str) -> Result<String, String> {
    let (status, payment_date, period_start, period_end, t_gross, t_paye, t_ks_emp, t_ks_er, t_net): (
        String,
        String,
        String,
        String,
        f64,
        f64,
        f64,
        f64,
        f64,
    ) = conn
        .query_row(
            "SELECT status, payment_date, period_start, period_end, total_gross, total_paye, total_kiwisaver_emp, total_kiwisaver_er, total_net
             FROM pay_runs WHERE id = ?1",
            params![pay_run_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            },
        )
        .map_err(|_| "Pay run not found".to_string())?;

    if status == "POSTED" {
        return Err("Pay run is already posted".into());
    }

    let total_ks_payable = round2(t_ks_emp + t_ks_er);
    // Double-entry check:
    // DR 477 Wages & Salaries = t_gross
    // DR 478 KiwiSaver Employer = t_ks_er
    // CR 825 PAYE Payable = t_paye (includes ACC)
    // CR 826 KiwiSaver Payable = t_ks_emp + t_ks_er
    // CR Bank (e.g. 090) = t_net
    let total_dr = round2(t_gross + t_ks_er);
    let total_cr = round2(t_paye + total_ks_payable + t_net);
    let rounding = round2(total_dr - total_cr);

    let mut jlines = vec![
        PendingJournalLine {
            account_code: "477".into(),
            description: format!("Gross Wages ({period_start} to {period_end})"),
            debit: t_gross,
            credit: 0.0,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        },
        PendingJournalLine {
            account_code: "478".into(),
            description: format!("Employer KiwiSaver ({period_start} to {period_end})"),
            debit: t_ks_er,
            credit: 0.0,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        },
        PendingJournalLine {
            account_code: "825".into(),
            description: format!("PAYE & ACC Payable ({period_start} to {period_end})"),
            debit: 0.0,
            credit: t_paye,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        },
        PendingJournalLine {
            account_code: "826".into(),
            description: format!("KiwiSaver Payable ({period_start} to {period_end})"),
            debit: 0.0,
            credit: total_ks_payable,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        },
        PendingJournalLine {
            account_code: bank_account_code.into(),
            description: format!("Net Payroll Payment ({period_start} to {period_end})"),
            debit: 0.0,
            credit: t_net,
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        },
    ];

    if rounding.abs() > 0.0 {
        jlines.push(PendingJournalLine {
            account_code: "860".into(),
            description: "Payroll rounding".into(),
            debit: if rounding < 0.0 { -rounding } else { 0.0 },
            credit: if rounding > 0.0 { rounding } else { 0.0 },
            tax_amount: 0.0,
            tax_type: "NONE".into(),
            tracking_option_id: String::new(),
        });
    }

    let jid = post_journal(
        conn,
        &payment_date,
        "PAYRUN",
        pay_run_id,
        &format!("PAY-{period_end}"),
        &format!("Pay Run {period_start} to {period_end}"),
        &jlines,
    )?;

    conn.execute(
        "UPDATE pay_runs SET status = 'POSTED', journal_id = ?1, updated_at = ?2 WHERE id = ?3",
        params![jid, now_iso(), pay_run_id],
    )
    .map_err(|e| e.to_string())?;

    // Accrue annual leave (+6.15 hrs/fortnight ~ 8% of hours) for employees in pay run
    let _ = conn.execute(
        "UPDATE employees SET annual_leave_balance_hours = ROUND(annual_leave_balance_hours + 6.15, 2)
         WHERE id IN (SELECT employee_id FROM payslips WHERE pay_run_id = ?1)",
        params![pay_run_id],
    );

    record_history(
        conn,
        "PAYRUN",
        pay_run_id,
        "POSTED",
        &format!("Pay run posted to GL (Gross: {t_gross:.2}, Net: {t_net:.2})"),
    );

    Ok(jid)
}
