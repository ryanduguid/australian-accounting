// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! BAS preparation checklist for one 2026-27 period: the labels, checks and
//! records that apply, each with its source, and the period's due date from
//! `due-dates`. It takes no client name, ABN or figure.
use super::{choice, due_dates, repr};
use crate::holidays::parse_date;
use crate::{VERSION, data};
use jiff::civil::Date;
use serde_json::{Value, json};

/// The date every source below was read.
pub const READ: &str = "2026-11-29";
pub const SCHEMA: &str = "bas-checklist/1";

/// Obligations a BAS can carry besides GST, in checklist order.
pub const OBLIGATIONS: [&str; 6] = [
    "payg_withholding",
    "payg_instalments",
    "fbt_instalments",
    "fuel_tax_credits",
    "wine_equalisation_tax",
    "luxury_car_tax",
];
const FIELDS: [&str; 9] = [
    "period_end",
    "reporting_cycle",
    "accounting_basis",
    "gst_reporting_method",
    "obligations",
    "payg_instalment_method",
    "entity_type",
    "channel",
    "facts",
];

struct Source {
    url: &'static str,
    section: &'static str,
    updated: &'static str,
}

const ATO: &str = "https://www.ato.gov.au/businesses-and-organisations/";
const BAS: &str = "preparing-lodging-and-paying/business-activity-statements-bas/";
const GST_BAS: &str = "gst-excise-and-indirect-taxes/gst/completing-your-bas-for-gst/";

const METHODS: Source = Source {
    url: "goods-and-services-tax-gst/gst-reporting-methods",
    section: "Simpler BAS; Full reporting method ($10 million or more)",
    updated: "15 April 2021",
};
const FULL: Source = Source {
    url: "choose-a-method-to-complete-your-bas",
    section: "Calculation worksheet method; Accounts method",
    updated: "14 September 2026",
};
const BASIS: Source = Source {
    url: "identify-your-accounting-basis",
    section: "Accounting on a cash basis; Accounting on a non-cash basis (accruals)",
    updated: "14 September 2026",
};
const SUMMARY: Source = Source {
    url: "complete-your-bas/step-5-summary",
    section: "1A GST on sales or GST instalment; 1B GST on purchases",
    updated: "9 September 2026",
};
const CHECK: Source = Source {
    url: "complete-your-bas/step-6-check",
    section: "Check your BAS before lodging; Record keeping",
    updated: "9 September 2026",
};
const PAYGW: Source = Source {
    url: "pay-as-you-go-payg-withholding",
    section: "How to complete your activity statement labels",
    updated: "1 May 2025",
};
const PAYGI: Source = Source {
    url: "https://www.ato.gov.au/forms-and-instructions/payg-instalments-how-to-complete-your-activity-statement",
    section: "Completing the instalment amount (option 1); Completing the instalment rate (option 2)",
    updated: "9 January 2023",
};
const FBT: Source = Source {
    url: "fringe-benefits-tax-fbt-instalment",
    section: "F1 – ATO instalment amount; F2, F3, F4 – Varying your instalment amount; 6A; 6B",
    updated: "1 May 2025",
};
const FUEL: Source = Source {
    url: "fuel-tax-credits/how-to-complete-your-activity-statement-labels",
    section: "7D – Fuel tax credit",
    updated: "1 May 2025",
};
const LCT: Source = Source {
    url: "luxury-car-tax-lct",
    section: "How to complete your activity statement labels",
    updated: "1 May 2025",
};
const WET: Source = Source {
    url: "wine-equalisation-tax-wet",
    section: "How to complete your activity statement labels",
    updated: "1 May 2025",
};
const WEEKEND: Source = Source {
    url: "https://www.ato.gov.au/tax-and-super-professionals/for-tax-professionals/prepare-and-lodge/registered-agent-lodgment-program/lodgment-and-payment-dates-on-weekends-or-public-holidays",
    section: "Approach to weekends and public holidays",
    updated: "1 July 2026",
};
const AIA: Source = Source {
    url: "https://www.legislation.gov.au/C1901A00002/latest/text",
    section: "Acts Interpretation Act 1901, section 36(2) and (3)",
    updated: "Compilation No. 39, compilation date 28 March 2026",
};

/// The ATO pages a `Source` names by a short path sit under one of 3 roots.
fn url(source: &Source) -> String {
    let path = source.url;
    if path.starts_with("https://") {
        path.into()
    } else if [FULL.url, BASIS.url, SUMMARY.url, CHECK.url].contains(&path) {
        format!("{ATO}{GST_BAS}{path}")
    } else {
        format!("{ATO}{BAS}{path}")
    }
}

fn cite(source: &Source) -> Value {
    json!({"url":url(source),"section":source.section,"page_updated":source.updated,"read":READ})
}

/// One checklist row: id, obligation, step, labels, text and source.
type Item = (
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static Source,
);

const SIMPLER: Item = (
    "GST-LABELS-SIMPLER",
    "gst",
    "labels",
    &["G1", "1A", "1B"],
    "Simpler BAS: report G1 total sales, 1A GST on sales and 1B GST on purchases. No GST calculation worksheet is needed.",
    &METHODS,
);
const FULL_LABELS: [Item; 2] = [
    (
        "GST-LABELS-FULL",
        "gst",
        "labels",
        &["G1", "G2", "G3", "G10", "G11", "1A", "1B"],
        "Full reporting: report G1 total sales, G2 export sales, G3 other GST-free sales, G10 capital purchases, G11 non-capital purchases, 1A GST on sales and 1B GST on purchases.",
        &METHODS,
    ),
    (
        "GST-FULL-METHOD",
        "gst",
        "labels",
        &["G1"],
        "Use the calculation worksheet method or the accounts method. Mark under G1 whether amounts include GST, and complete every other GST label on that same basis.",
        &FULL,
    ),
];
const CASH: Item = (
    "GST-BASIS-CASH",
    "gst",
    "reconcile",
    &["G1", "1A", "1B"],
    "Cash basis: include GST, GST credits, sales, purchases and importations in the period in which payment or part payment was received or made.",
    &BASIS,
);
const ACCRUALS: Item = (
    "GST-BASIS-ACCRUALS",
    "gst",
    "reconcile",
    &["G1", "1A", "1B"],
    "Accruals basis: include GST, GST credits, sales, purchases and importations in the earlier of the period in which any payment was received or made and the period in which an invoice was issued or received.",
    &BASIS,
);
const GST_CHECKS: [Item; 3] = [
    (
        "GST-RECONCILE-1A",
        "gst",
        "reconcile",
        &["1A"],
        "Agree 1A to the GST on sales, including adjustments, in the records for the period. Enter 0 if there is none.",
        &SUMMARY,
    ),
    (
        "GST-RECONCILE-1B",
        "gst",
        "reconcile",
        &["1B"],
        "Agree 1B to the GST credits, including adjustments, in the records for the period. Leave out GST a purchaser withheld at a property settlement, which goes to the GST property credits account. Enter 0 if there is none.",
        &SUMMARY,
    ),
    (
        "GST-CHECK",
        "gst",
        "reconcile",
        &[],
        "Before lodging: fill in the GST labels that apply, check the calculations, check amounts were transferred correctly from the records and carry every other section's totals to the summary.",
        &CHECK,
    ),
];
const WITHHOLDING: [Item; 3] = [
    (
        "PAYGW-LABELS",
        "payg_withholding",
        "labels",
        &["W1", "W2", "W3", "W4", "W5"],
        "Report W1 total salary, wages and other payments, W2 amounts withheld from them, W4 amounts withheld where no ABN was quoted, W3 other amounts withheld and W5, their total.",
        &PAYGW,
    ),
    (
        "PAYGW-RECONCILE-W1",
        "payg_withholding",
        "reconcile",
        &["W1", "W2"],
        "Agree W1 to the gross payments subject to withholding in the payroll records, including payments from which nothing was withheld, and W2 to the amounts withheld from them. Payments withheld from for want of an ABN belong at W4, not W1.",
        &PAYGW,
    ),
    (
        "PAYGW-RECONCILE-W5",
        "payg_withholding",
        "reconcile",
        &["W2", "W3", "W4", "W5"],
        "Check that W5 equals W2 + W4 + W3 and leaves out W1.",
        &PAYGW,
    ),
];
const INSTALMENT_AMOUNT: Item = (
    "PAYGI-AMOUNT",
    "payg_instalments",
    "labels",
    &["T7", "T8", "T9", "T4", "5A", "5B"],
    "Instalment amount option: T7 shows the ATO instalment amount. To vary it, enter T8 estimated tax for the year, T9 the varied amount (0 if nil or negative) and T4 the reason code. 5A is T7, or T9 when varied; a negative varied amount may be claimed at 5B.",
    &PAYGI,
);
const INSTALMENT_RATE: [Item; 2] = [
    (
        "PAYGI-RATE",
        "payg_instalments",
        "labels",
        &["T1", "T2", "T3", "T4", "T11", "5A"],
        "Instalment rate option: enter T1 instalment income (0 if none); T2 shows the rate. Enter T3 and T4 only to vary the rate. T11 is T1 multiplied by T2, or by T3 when varied, and 5A is T11.",
        &PAYGI,
    ),
    (
        "PAYGI-RECONCILE-T1",
        "payg_instalments",
        "reconcile",
        &["T1"],
        "Agree T1 to the gross business and investment income for the period, excluding GST, in the income accounts.",
        &PAYGI,
    ),
];
const FBT_ITEMS: [Item; 2] = [
    (
        "FBT-LABELS",
        "fbt_instalments",
        "labels",
        &["F1", "6A"],
        "Copy the ATO instalment amount at F1 to 6A unless the instalment is varied.",
        &FBT,
    ),
    (
        "FBT-VARY",
        "fbt_instalments",
        "labels",
        &["F2", "F3", "F4", "6A", "6B"],
        "To vary: enter F2 estimated FBT for the year ending 31 March, F3 the varied amount for the quarter and F4 the reason code, then copy F3 to 6A. A negative amount may be claimed at 6B, without a minus sign. Instalments below 90% of the year's actual liability may attract a penalty.",
        &FBT,
    ),
];
const FUEL_LABELS: Item = (
    "FTC-LABELS",
    "fuel_tax_credits",
    "labels",
    &["7D", "7C"],
    "Claim the period's fuel tax credits at 7D, including adjustments that increase the entitlement. Use 7C only to reduce a credit claimed earlier.",
    &FUEL,
);
const FUEL_CASH: Item = (
    "FTC-TIMING-CASH",
    "fuel_tax_credits",
    "reconcile",
    &["7D"],
    "Cash basis: claim fuel tax credits in the BAS period in which the fuel was paid for.",
    &FUEL,
);
const FUEL_ACCRUALS: Item = (
    "FTC-TIMING-ACCRUALS",
    "fuel_tax_credits",
    "reconcile",
    &["7D"],
    "Accruals basis: claim fuel tax credits in the BAS period in which the invoice for the fuel was received.",
    &FUEL,
);
const WET_LABELS: Item = (
    "WET-LABELS",
    "wine_equalisation_tax",
    "labels",
    &["1C", "1D"],
    "Enter at 1C all WET payable for the period and at 1D WET refundable. Enter 0 at both if there is none.",
    &WET,
);
const LCT_LABELS: Item = (
    "LCT-LABELS",
    "luxury_car_tax",
    "labels",
    &["1E", "1F"],
    "Enter at 1E all LCT payable for the period, including increasing adjustments, and at 1F LCT now refundable after a change of circumstances. Leave a label blank if there is nothing to report.",
    &LCT,
);
const CLOSE: [Item; 2] = [
    (
        "RECORDS",
        "all",
        "records",
        &[],
        "Keep a copy of the BAS and the records used to prepare it, including calculation worksheets, for 5 years after they were prepared or obtained or the transactions completed, or the period of review if later. Keep them in writing in English, or readily convertible into English.",
        &CHECK,
    ),
    (
        "LODGE-AND-PAY",
        "all",
        "lodge",
        &[],
        "Lodge the original BAS and pay any amount owing by the due date below.",
        &CHECK,
    ),
];

const NOT_COVERED: [&str; 8] = [
    "Figures: it takes, computes and checks no amount.",
    "Whether a registration, obligation, reporting method or accounting basis applies: each is taken as given.",
    "Annual GST reporting, the annual GST return and GST instalments.",
    "Activity statements without GST (instalment activity statements).",
    "PAYG or FBT instalments on a monthly BAS, and deferred BAS payers.",
    "Periods outside the 2026-27 program year and substituted accounting periods.",
    "Withholder size and how often a withholder must report, less common GST transactions, and corrections of an earlier BAS.",
    "Lodging or paying.",
];
const PRIVACY: &str =
    "It asks for and stores no client name, ABN, TFN or figure, and contacts no service.";

pub(super) fn bas_checklist(v: &Value) -> Result<Value, String> {
    let object = v.as_object().ok_or("request must be one JSON object")?;
    if let Some(key) = object.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(format!(
            "unknown request field: {}",
            repr(&Value::String(key.clone()))
        ));
    }
    if v["reporting_cycle"] == "annual" {
        return Err("annual GST reporting is not covered: this checklist covers monthly and quarterly BAS only".into());
    }
    let cycle = choice(v, "reporting_cycle", &["monthly", "quarterly"])?;
    let basis = choice(v, "accounting_basis", &["cash", "accruals"])?;
    let method = choice(v, "gst_reporting_method", &["simpler_bas", "full"])?;
    let obligations = obligations(&v["obligations"])?;
    let has = |name: &str| obligations.contains(&name);
    let instalments = has("payg_instalments");
    let instalment_method = if instalments {
        Some(choice(v, "payg_instalment_method", &["amount", "rate"])?)
    } else if v["payg_instalment_method"].is_null() {
        None
    } else {
        return Err("payg_instalment_method applies only with payg_instalments".into());
    };
    if cycle == "monthly" && (instalments || has("fbt_instalments")) {
        return Err(
            "PAYG and FBT instalments on a monthly BAS are not covered: use a quarterly period"
                .into(),
        );
    }
    let period = period(&v["period_end"], cycle)?;
    let calendar = due_dates(&json!({"obligation":"bas","financial_year":"2026-27",
        "entity_type":v["entity_type"],"channel":v["channel"],"reporting_cycle":cycle,"facts":v["facts"]}))?;
    let due: Vec<Value> = calendar["obligations"]
        .as_array()
        .expect("due-dates rows")
        .iter()
        .filter(|row| row["period"] == period)
        .cloned()
        .collect();

    let mut items: Vec<&Item> = vec![];
    if method == "simpler_bas" {
        items.push(&SIMPLER);
    } else {
        items.extend(&FULL_LABELS);
    }
    items.push(if basis == "cash" { &CASH } else { &ACCRUALS });
    items.extend(&GST_CHECKS);
    if has("payg_withholding") {
        items.extend(&WITHHOLDING);
    }
    match instalment_method {
        Some("amount") => items.push(&INSTALMENT_AMOUNT),
        Some(_) => items.extend(&INSTALMENT_RATE),
        None => {}
    }
    if has("fbt_instalments") {
        items.extend(&FBT_ITEMS);
    }
    if has("fuel_tax_credits") {
        items.push(&FUEL_LABELS);
        items.push(if basis == "cash" {
            &FUEL_CASH
        } else {
            &FUEL_ACCRUALS
        });
    }
    if has("wine_equalisation_tax") {
        items.push(&WET_LABELS);
    }
    if has("luxury_car_tax") {
        items.push(&LCT_LABELS);
    }
    items.extend(&CLOSE);

    let ordered: Vec<&str> = OBLIGATIONS.into_iter().filter(|&o| has(o)).collect();
    Ok(
        json!({"ok":true,"engine":"lodgment-calendar","engine_version":VERSION,
        "calendar":"bas_preparation_checklist","schema":SCHEMA,
        "request":{"period_end":v["period_end"],"reporting_cycle":cycle,"accounting_basis":basis,
            "gst_reporting_method":method,"obligations":ordered,"payg_instalment_method":instalment_method,
            "entity_type":calendar["request"]["entity_type"],"channel":calendar["request"]["channel"]},
        "period":period,"facts_used":calendar["facts_used"],"due_dates":due,
        "weekend_and_holiday_rule":{"text":"A due date on a Saturday, Sunday or public holiday moves to the next business day. The ATO treats a public holiday for the whole of any state or territory as moving the date for every taxpayer; the due dates above apply its 2026 and 2027 holiday tables.",
            "sources":[cite(&WEEKEND),cite(&AIA)]},
        "items":items.iter().map(|(id,obligation,step,labels,text,source)|json!({"id":id,"obligation":obligation,
            "step":step,"labels":labels,"text":text,"source":cite(source)})).collect::<Vec<_>>(),
        "not_covered":NOT_COVERED,"privacy":PRIVACY,"warnings":data()["warnings"],"sources_read":READ}),
    )
}

fn obligations(value: &Value) -> Result<Vec<&str>, String> {
    let list = value
        .as_array()
        .ok_or("obligations must be a list of names (an empty list for GST only)")?;
    let mut names: Vec<&str> = vec![];
    for item in list {
        let name = item
            .as_str()
            .filter(|n| OBLIGATIONS.contains(n))
            .ok_or_else(|| {
                format!(
                    "obligations may hold only {}; got {}",
                    OBLIGATIONS.join(", "),
                    repr(item)
                )
            })?;
        if names.contains(&name) {
            return Err(format!("obligations lists {name} twice"));
        }
        names.push(name);
    }
    Ok(names)
}

/// The `due-dates` period id for a period ending on `value`.
fn period(value: &Value, cycle: &str) -> Result<String, String> {
    let end = parse_date(value, "period_end")?;
    let first = Date::new(2026, 7, 31).expect("recorded date");
    let last = Date::new(2027, 6, 30).expect("recorded date");
    let month_end = end == end.last_of_month();
    let refuse = || {
        Err(format!(
            "period_end must be the last day of a {} in the 2026-27 program year, the only year recorded; got {}",
            if cycle == "monthly" {
                "month"
            } else {
                "quarter (30 September, 31 December, 31 March or 30 June)"
            },
            repr(value)
        ))
    };
    if !month_end || end < first || end > last {
        return refuse();
    }
    if cycle == "monthly" {
        return Ok(format!("{}-{:02}", end.year(), end.month()));
    }
    if end.month() % 3 != 0 {
        return refuse();
    }
    let quarter = (end.month() as i32 + 5) / 3 % 4 + 1;
    Ok(format!("2026-27 Q{quarter}"))
}

/// The checklist as plain text, for a person reading it at a terminal.
pub fn text(document: &Value) -> String {
    let request = &document["request"];
    let mut out = format!(
        "BAS preparation checklist: period ending {}, {} cycle, {} basis, {}\n",
        str_of(&request["period_end"]),
        str_of(&request["reporting_cycle"]),
        str_of(&request["accounting_basis"]),
        str_of(&request["gst_reporting_method"]).replace('_', " "),
    );
    let obligations: Vec<&str> = request["obligations"]
        .as_array()
        .map(|a| a.iter().map(str_of).collect())
        .unwrap_or_default();
    out += &format!(
        "Obligations: GST{}\n\nDue date\n",
        obligations
            .iter()
            .map(|o| format!(", {}", o.replace('_', " ")))
            .collect::<String>()
    );
    for row in document["due_dates"].as_array().into_iter().flatten() {
        out += &format!(
            "- {}: {} {} (rule {}; {})\n",
            str_of(&row["obligation"]),
            str_of(&row["status"]),
            row["due_date"].as_str().unwrap_or("not determined"),
            str_of(&row["rule_id"]),
            str_of(&row["source_url"]),
        );
        for missing in row["missing"].as_array().into_iter().flatten() {
            out += &format!("  needs: {}\n", str_of(missing));
        }
    }
    let rule = &document["weekend_and_holiday_rule"];
    out += &format!("  {}\n", str_of(&rule["text"]));
    for source in rule["sources"].as_array().into_iter().flatten() {
        out += &format!("  {}\n", source_line(source));
    }
    out += "\nChecklist\n";
    for (n, item) in document["items"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let labels: Vec<&str> = item["labels"]
            .as_array()
            .map(|a| a.iter().map(str_of).collect())
            .unwrap_or_default();
        let labels = if labels.is_empty() {
            String::new()
        } else {
            format!(" [{}]", labels.join(", "))
        };
        out += &format!(
            "{}. {} ({}){labels}: {}\n   {}\n",
            n + 1,
            str_of(&item["id"]),
            str_of(&item["step"]),
            str_of(&item["text"]),
            source_line(&item["source"]),
        );
    }
    out += "\nNot covered\n";
    for line in document["not_covered"].as_array().into_iter().flatten() {
        out += &format!("- {}\n", str_of(line));
    }
    out + &format!("\n{}\n", str_of(&document["privacy"]))
}

fn str_of(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn source_line(source: &Value) -> String {
    format!(
        "Source: {}, {} (page updated {}; read {})",
        str_of(&source["url"]),
        str_of(&source["section"]),
        str_of(&source["page_updated"]),
        str_of(&source["read"]),
    )
}
