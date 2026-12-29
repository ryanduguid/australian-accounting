// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Read the contract CSV and the optional heading map, as `wiptally.csv_io` did.

use std::collections::HashMap;

use crate::csvread::{ReadError, Reader};
use crate::decimal::{Decimal, Signal};
use crate::engine::{
    ContractInput, PROGRESS_COST_TO_COST, PROGRESS_METHODS, RETENTION_CLASSES, RETENTION_REVIEW,
};
use crate::money::{AmountError, d, parse_bool, parse_money, parse_ratio};
use crate::py::{self, OsStyle, PyPath};
use crate::pyjson::{self, Json};
use crate::pytext;

pub const CANONICAL_FIELDS: [&str; 27] = [
    "contract_id",
    "customer",
    "description",
    "original_contract_sum",
    "approved_variations",
    "unapproved_variations_estimate",
    "constraint_include_ratio",
    "costs_incurred",
    "inefficiency_rework_wastage",
    "uninstalled_materials",
    "estimated_cost_to_complete",
    "certified_billings",
    "uncertified_claims",
    "retention_withheld",
    "retention_classification",
    "committed_outstanding",
    "outcome_reasonably_measurable",
    "recoverable_costs",
    "progress_method",
    "output_percent",
    "prior_transaction_price",
    "prior_estimated_cost_at_completion",
    "prior_costs_incurred",
    "prior_estimated_cost_to_complete",
    "prior_revenue_to_date",
    "gst_rate",
    "assets_used_carrying",
];

const REQUIRED_FIELDS: [&str; 5] = [
    "contract_id",
    "original_contract_sum",
    "costs_incurred",
    "estimated_cost_to_complete",
    "certified_billings",
];

/// A run that cannot produce a schedule: the one-line `error:` message, or a
/// decimal signal the Python code raised uncaught.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Message(String),
    Decimal(Signal),
}

impl From<Signal> for Failure {
    fn from(signal: Signal) -> Self {
        Failure::Decimal(signal)
    }
}

impl From<AmountError> for Failure {
    fn from(error: AmountError) -> Self {
        match error {
            AmountError::Message(m) => Failure::Message(m),
            AmountError::Decimal(s) => Failure::Decimal(s),
        }
    }
}

impl From<crate::engine::ScheduleError> for Failure {
    fn from(error: crate::engine::ScheduleError) -> Self {
        match error {
            crate::engine::ScheduleError::Message(m) => Failure::Message(m),
            crate::engine::ScheduleError::Decimal(s) => Failure::Decimal(s),
        }
    }
}

fn fail<T>(message: String) -> Result<T, Failure> {
    Err(Failure::Message(message))
}

/// Canonical field to source heading, in canonical order.
pub type Mapping = Vec<(&'static str, String)>;

pub fn heading<'m>(mapping: &'m Mapping, field: &str) -> &'m str {
    &mapping
        .iter()
        .find(|(f, _)| *f == field)
        .expect("canonical field")
        .1
}

/// `load_mapping`: canonical field to source heading, defaulting to identity.
pub fn load_mapping(path: Option<&PyPath>) -> Result<Mapping, Failure> {
    let mut mapping: Mapping = CANONICAL_FIELDS
        .iter()
        .map(|f| (*f, f.to_string()))
        .collect();
    let Some(path) = path else {
        return Ok(mapping);
    };
    let shown = path.display();
    let text = match py::read_text(&path.fs()) {
        Ok(text) => text,
        Err(py::ReadError::Os(e)) => {
            return fail(format!(
                "cannot read mapping file {shown}: {}",
                py::oserror_str(&e, &shown, OsStyle::Errno)
            ));
        }
        Err(py::ReadError::Decode(e)) => {
            return fail(format!("mapping file {shown} is not UTF-8: {e}"));
        }
    };
    let payload = match pyjson::loads(&text) {
        Ok(payload) => payload,
        Err(e) => return fail(format!("mapping file {shown} is not JSON: {e}")),
    };
    let Json::Object(pairs) = payload else {
        return fail(format!("mapping file {shown} must be a JSON object"));
    };
    for (key, value) in pairs {
        let Some(slot) = mapping.iter_mut().find(|(f, _)| *f == key) else {
            return fail(format!(
                "mapping file names unknown field {}",
                pytext::repr(&key)
            ));
        };
        let heading = match &value {
            Json::Str(s) if !pytext::strip(s).is_empty() => pytext::strip(s).to_string(),
            _ => {
                return fail(format!(
                    "mapping for {key} must be a non-empty column heading"
                ));
            }
        };
        slot.1 = heading;
    }
    Ok(mapping)
}

/// Resolved column position for each canonical field.
#[derive(Clone, Copy)]
struct FieldColumns {
    contract_id: Option<usize>,
    customer: Option<usize>,
    description: Option<usize>,
    original_contract_sum: Option<usize>,
    approved_variations: Option<usize>,
    unapproved_variations_estimate: Option<usize>,
    constraint_include_ratio: Option<usize>,
    costs_incurred: Option<usize>,
    inefficiency_rework_wastage: Option<usize>,
    uninstalled_materials: Option<usize>,
    estimated_cost_to_complete: Option<usize>,
    certified_billings: Option<usize>,
    uncertified_claims: Option<usize>,
    retention_withheld: Option<usize>,
    retention_classification: Option<usize>,
    committed_outstanding: Option<usize>,
    outcome_reasonably_measurable: Option<usize>,
    recoverable_costs: Option<usize>,
    progress_method: Option<usize>,
    output_percent: Option<usize>,
    prior_transaction_price: Option<usize>,
    prior_estimated_cost_at_completion: Option<usize>,
    prior_costs_incurred: Option<usize>,
    prior_estimated_cost_to_complete: Option<usize>,
    prior_revenue_to_date: Option<usize>,
    gst_rate: Option<usize>,
    assets_used_carrying: Option<usize>,
}

impl FieldColumns {
    fn resolve(index: &HashMap<String, usize>, mapping: &Mapping) -> Self {
        let col = |field| lookup(index, heading(mapping, field));
        Self {
            contract_id: col("contract_id"),
            customer: col("customer"),
            description: col("description"),
            original_contract_sum: col("original_contract_sum"),
            approved_variations: col("approved_variations"),
            unapproved_variations_estimate: col("unapproved_variations_estimate"),
            constraint_include_ratio: col("constraint_include_ratio"),
            costs_incurred: col("costs_incurred"),
            inefficiency_rework_wastage: col("inefficiency_rework_wastage"),
            uninstalled_materials: col("uninstalled_materials"),
            estimated_cost_to_complete: col("estimated_cost_to_complete"),
            certified_billings: col("certified_billings"),
            uncertified_claims: col("uncertified_claims"),
            retention_withheld: col("retention_withheld"),
            retention_classification: col("retention_classification"),
            committed_outstanding: col("committed_outstanding"),
            outcome_reasonably_measurable: col("outcome_reasonably_measurable"),
            recoverable_costs: col("recoverable_costs"),
            progress_method: col("progress_method"),
            output_percent: col("output_percent"),
            prior_transaction_price: col("prior_transaction_price"),
            prior_estimated_cost_at_completion: col("prior_estimated_cost_at_completion"),
            prior_costs_incurred: col("prior_costs_incurred"),
            prior_estimated_cost_to_complete: col("prior_estimated_cost_to_complete"),
            prior_revenue_to_date: col("prior_revenue_to_date"),
            gst_rate: col("gst_rate"),
            assets_used_carrying: col("assets_used_carrying"),
        }
    }
}

/// Heading (casefolded) to column position; a repeated heading is refused.
fn heading_index(header: &[String]) -> Result<HashMap<String, usize>, Failure> {
    let mut index: HashMap<String, usize> = HashMap::with_capacity(header.len());
    for (position, raw) in header.iter().enumerate() {
        let name = pytext::strip(raw);
        if name.is_empty() {
            continue;
        }
        let key = py::casefold(name);
        if index.contains_key(&key) {
            return fail(format!("duplicated column heading {}", pytext::repr(name)));
        }
        index.insert(key, position);
    }
    Ok(index)
}

fn lookup(index: &HashMap<String, usize>, heading: &str) -> Option<usize> {
    index.get(&py::casefold(heading)).copied()
}

/// `_cell`: the stripped value, or None where absent or blank.
fn cell_str(row: &[String], position: Option<usize>) -> Option<&str> {
    let value = pytext::strip(row.get(position?)?);
    (!value.is_empty()).then_some(value)
}

/// `read_contracts`. `shown` is `str(path)`; `bytes` the file or the snapshot.
#[expect(
    clippy::too_many_lines,
    reason = "cohesive CSV contract reader preserving header and row validation order"
)]
pub fn read_contracts(
    shown: &str,
    bytes: &[u8],
    mapping: &Mapping,
) -> Result<Vec<ContractInput>, Failure> {
    let mut reader = Reader::new(bytes);
    let next = |reader: &mut Reader| -> Result<Option<Vec<String>>, Failure> {
        reader.next_row().map_err(|e| {
            Failure::Message(match e {
                ReadError::Decode { start, reason } => format!(
                    "cannot read {shown}: it is not UTF-8 at byte {start} ({reason}); re-export it as UTF-8"
                ),
                ReadError::Csv(message) => format!("cannot read {shown} as CSV: {message}"),
            })
        })
    };
    let Some(header) = next(&mut reader)? else {
        return fail(format!("{shown} is empty"));
    };
    let index = heading_index(&header)?;
    let missing: Vec<&str> = REQUIRED_FIELDS
        .iter()
        .map(|f| heading(mapping, f))
        .filter(|h| lookup(&index, h).is_none())
        .collect();
    if !missing.is_empty() {
        return fail(format!(
            "{shown} is missing required column(s): {}",
            missing.join(", ")
        ));
    }
    let cols = FieldColumns::resolve(&index, mapping);

    let mut contracts: Vec<ContractInput> = Vec::new();
    let mut seen: HashMap<String, i64> = HashMap::new();
    let mut errors: Vec<String> = Vec::new();
    let mut line_number: i64 = 1;
    while let Some(row) = next(&mut reader)? {
        line_number += 1;
        if row.is_empty() || row.iter().all(|c| pytext::strip(c).is_empty()) {
            continue;
        }
        let parsed = if row.len() != header.len() {
            Err(Failure::Message(format!(
                "row {line_number}: has {} field(s) but the header has {}; a short row would \
                 read its missing trailing columns as absent",
                row.len(),
                header.len()
            )))
        } else {
            parse_row(&row, &cols, line_number)
        };
        let contract = match parsed {
            Err(Failure::Message(message)) => {
                errors.push(message);
                // One past the cap, so the "... and more" suffix can fire.
                if errors.len() > 20 {
                    break;
                }
                continue;
            }
            // A decimal signal from a cell needs about a million digits; the
            // reader caps a field at 131,072 characters, so this is always Ok.
            other => other?,
        };
        if let Some(previous) = seen.get(&contract.contract_id) {
            errors.push(format!(
                "row {line_number}: contract_id {} already used on row {previous}",
                pytext::repr(&contract.contract_id)
            ));
            continue;
        }
        seen.insert(contract.contract_id.clone(), line_number);
        contracts.push(contract);
    }

    if !errors.is_empty() {
        let listed = errors[..errors.len().min(20)].join("\n  ");
        let more = if errors.len() <= 20 {
            ""
        } else {
            "\n  ... and more"
        };
        return fail(format!("{shown} has unreadable cells:\n  {listed}{more}"));
    }
    if contracts.is_empty() {
        return fail(format!("{shown} has a header but no contract rows"));
    }
    Ok(contracts)
}

struct RowControls {
    constraint: Option<Decimal>,
    measurable: Option<bool>,
    method: String,
    output_percent: Option<Decimal>,
    retention: String,
    gst_rate: Option<Decimal>,
}

struct CurrentAmounts {
    original_contract_sum: Decimal,
    approved_variations: Decimal,
    unapproved_variations_estimate: Decimal,
    costs_incurred: Decimal,
    inefficiency_rework_wastage: Decimal,
    uninstalled_materials: Decimal,
    estimated_cost_to_complete: Decimal,
    certified_billings: Decimal,
    uncertified_claims: Decimal,
    retention_withheld: Decimal,
    committed_outstanding: Decimal,
    recoverable_costs: Option<Decimal>,
}

struct PriorAmounts {
    transaction_price: Option<Decimal>,
    estimated_cost_at_completion: Option<Decimal>,
    costs_incurred: Option<Decimal>,
    estimated_cost_to_complete: Option<Decimal>,
    revenue_to_date: Option<Decimal>,
}

struct ContractRow<'a> {
    cells: &'a [String],
    id: &'a str,
    line: i64,
}

impl ContractRow<'_> {
    fn get(&self, position: Option<usize>) -> Option<&str> {
        cell_str(self.cells, position)
    }

    fn label(&self, field: &str) -> String {
        format!("row {} ({}): {}", self.line, self.id, field)
    }

    fn parse<T>(
        &self,
        field: &str,
        position: Option<usize>,
        parse: fn(&str, &str) -> Result<T, AmountError>,
    ) -> Result<Option<T>, Failure> {
        self.get(position)
            .map(|raw| parse(raw, &self.label(field)))
            .transpose()
            .map_err(Failure::from)
    }

    fn money(&self, field: &str, position: Option<usize>) -> Result<Option<Decimal>, Failure> {
        self.parse(field, position, parse_money)
    }

    fn required_money(&self, field: &str, position: Option<usize>) -> Result<Decimal, Failure> {
        self.money(field, position)?
            .ok_or_else(|| Failure::Message(format!("{} is blank", self.label(field))))
    }

    fn money_or_zero(&self, field: &str, position: Option<usize>) -> Result<Decimal, Failure> {
        Ok(self.money(field, position)?.unwrap_or_else(|| d("0.00")))
    }

    fn choice(
        &self,
        field: &str,
        position: Option<usize>,
        default: &str,
        allowed: &[&str],
    ) -> Result<String, Failure> {
        let value = py::casefold(self.get(position).unwrap_or(default));
        if !allowed.contains(&value.as_str()) {
            return fail(format!(
                "{} {} is not one of {}",
                self.label(field),
                pytext::repr(&value),
                list_repr(allowed)
            ));
        }
        Ok(value)
    }

    fn controls(&self, cols: &FieldColumns) -> Result<RowControls, Failure> {
        Ok(RowControls {
            constraint: self.parse(
                "constraint_include_ratio",
                cols.constraint_include_ratio,
                parse_ratio,
            )?,
            measurable: self.parse(
                "outcome_reasonably_measurable",
                cols.outcome_reasonably_measurable,
                parse_bool,
            )?,
            method: self.choice(
                "progress_method",
                cols.progress_method,
                PROGRESS_COST_TO_COST,
                &PROGRESS_METHODS,
            )?,
            output_percent: self.parse("output_percent", cols.output_percent, parse_ratio)?,
            retention: self.choice(
                "retention_classification",
                cols.retention_classification,
                RETENTION_REVIEW,
                &RETENTION_CLASSES,
            )?,
            gst_rate: self.parse("gst_rate", cols.gst_rate, parse_ratio)?,
        })
    }

    fn current_amounts(&self, cols: &FieldColumns) -> Result<CurrentAmounts, Failure> {
        Ok(CurrentAmounts {
            original_contract_sum: self
                .required_money("original_contract_sum", cols.original_contract_sum)?,
            approved_variations: self
                .money_or_zero("approved_variations", cols.approved_variations)?,
            unapproved_variations_estimate: self.money_or_zero(
                "unapproved_variations_estimate",
                cols.unapproved_variations_estimate,
            )?,
            costs_incurred: self.required_money("costs_incurred", cols.costs_incurred)?,
            inefficiency_rework_wastage: self.money_or_zero(
                "inefficiency_rework_wastage",
                cols.inefficiency_rework_wastage,
            )?,
            uninstalled_materials: self
                .money_or_zero("uninstalled_materials", cols.uninstalled_materials)?,
            estimated_cost_to_complete: self.required_money(
                "estimated_cost_to_complete",
                cols.estimated_cost_to_complete,
            )?,
            certified_billings: self
                .required_money("certified_billings", cols.certified_billings)?,
            uncertified_claims: self
                .money_or_zero("uncertified_claims", cols.uncertified_claims)?,
            retention_withheld: self
                .money_or_zero("retention_withheld", cols.retention_withheld)?,
            committed_outstanding: self
                .money_or_zero("committed_outstanding", cols.committed_outstanding)?,
            recoverable_costs: self.money("recoverable_costs", cols.recoverable_costs)?,
        })
    }

    fn prior_amounts(&self, cols: &FieldColumns) -> Result<PriorAmounts, Failure> {
        Ok(PriorAmounts {
            transaction_price: self
                .money("prior_transaction_price", cols.prior_transaction_price)?,
            estimated_cost_at_completion: self.money(
                "prior_estimated_cost_at_completion",
                cols.prior_estimated_cost_at_completion,
            )?,
            costs_incurred: self.money("prior_costs_incurred", cols.prior_costs_incurred)?,
            estimated_cost_to_complete: self.money(
                "prior_estimated_cost_to_complete",
                cols.prior_estimated_cost_to_complete,
            )?,
            revenue_to_date: self.money("prior_revenue_to_date", cols.prior_revenue_to_date)?,
        })
    }

    /// Keep the original refusal order when several fields are invalid.
    fn into_contract(self, cols: &FieldColumns) -> Result<ContractInput, Failure> {
        let controls = self.controls(cols)?;
        let current = self.current_amounts(cols)?;
        let prior = self.prior_amounts(cols)?;
        Ok(ContractInput {
            contract_id: self.id.to_string(),
            line_number: self.line.to_string(),
            customer: self.get(cols.customer).unwrap_or_default().to_string(),
            description: self.get(cols.description).unwrap_or_default().to_string(),
            original_contract_sum: current.original_contract_sum,
            approved_variations: current.approved_variations,
            unapproved_variations_estimate: current.unapproved_variations_estimate,
            constraint_include_ratio: controls.constraint.unwrap_or_else(|| d("0")),
            costs_incurred: current.costs_incurred,
            inefficiency_rework_wastage: current.inefficiency_rework_wastage,
            uninstalled_materials: current.uninstalled_materials,
            estimated_cost_to_complete: current.estimated_cost_to_complete,
            certified_billings: current.certified_billings,
            uncertified_claims: current.uncertified_claims,
            retention_withheld: current.retention_withheld,
            retention_classification: controls.retention,
            committed_outstanding: current.committed_outstanding,
            outcome_reasonably_measurable: controls.measurable,
            recoverable_costs: current.recoverable_costs,
            progress_method: controls.method,
            output_percent: controls.output_percent,
            prior_transaction_price: prior.transaction_price,
            prior_estimated_cost_at_completion: prior.estimated_cost_at_completion,
            prior_costs_incurred: prior.costs_incurred,
            prior_estimated_cost_to_complete: prior.estimated_cost_to_complete,
            prior_revenue_to_date: prior.revenue_to_date,
            gst_rate: controls.gst_rate.unwrap_or_else(|| d("0.10")),
            assets_used_carrying: self.money("assets_used_carrying", cols.assets_used_carrying)?,
        })
    }
}

fn parse_row(row: &[String], cols: &FieldColumns, line: i64) -> Result<ContractInput, Failure> {
    let Some(id) = cell_str(row, cols.contract_id) else {
        return fail(format!("row {line}: contract_id is blank"));
    };
    ContractRow {
        cells: row,
        id,
        line,
    }
    .into_contract(cols)
}

/// `repr` of a list of strings.
fn list_repr(items: &[&str]) -> String {
    let parts: Vec<String> = items.iter().map(|s| pytext::repr(s)).collect();
    format!("[{}]", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_past_the_end_of_its_row_reads_as_absent() {
        // read_contracts refuses short rows first; the helper still answers None.
        assert_eq!(cell_str(&["JOB-1".to_string()], Some(3)), None);
    }

    #[test]
    fn rows_report_the_first_invalid_cell_with_the_canonical_field_name() {
        let mut mapping = load_mapping(None).unwrap();
        for (field, source) in &mut mapping {
            if *field == "original_contract_sum" {
                *source = "Price".to_string();
            }
        }
        let csv = "contract_id,Price,costs_incurred,estimated_cost_to_complete,certified_billings,\
            constraint_include_ratio,outcome_reasonably_measurable,progress_method,\
            output_percent,retention_classification,gst_rate\n\
            ,,,,,-1,bad,bad,-1,bad,-1\n\
            A,,,,,-1,bad,bad,-1,bad,-1\n\
            B,,,,,,bad,bad,-1,bad,-1\n\
            C,,,,,,yes,BAD,-1,bad,-1\n\
            D,,,,,,,,-1,bad,-1\n\
            E,,,,,,,,,BAD,-1\n\
            F,,,,,,,,,,-1\n\
            G,,,,,,,,,,\n\
            H,10,,,,,,,,,\n";
        let error = read_contracts("jobs.csv", csv.as_bytes(), &mapping).unwrap_err();
        let expected = [
            "row 2: contract_id is blank",
            "row 3 (A): constraint_include_ratio: '-1' is not between 0 and 1",
            "row 4 (B): outcome_reasonably_measurable: 'bad' is not yes or no",
            "row 5 (C): progress_method 'bad' is not one of ['cost_to_cost', 'output', 'right_to_invoice']",
            "row 6 (D): output_percent: '-1' is not between 0 and 1",
            "row 7 (E): retention_classification 'bad' is not one of ['conditional', 'receivable', 'review']",
            "row 8 (F): gst_rate: '-1' is not between 0 and 1",
            "row 9 (G): original_contract_sum is blank",
            "row 10 (H): costs_incurred is blank",
        ];
        assert_eq!(
            error,
            Failure::Message(format!(
                "jobs.csv has unreadable cells:\n  {}",
                expected.join("\n  ")
            ))
        );
    }

    #[test]
    fn read_contracts_resolves_headings_and_catches_duplicates() {
        let mapping = load_mapping(None).unwrap();
        let header = "CONTRACT_ID,Customer,Description,Original_Contract_Sum,\
            Approved_Variations,Unapproved_Variations_Estimate,Constraint_Include_Ratio,\
            Costs_Incurred,Inefficiency_Rework_Wastage,Uninstalled_Materials,\
            Estimated_Cost_To_Complete,Certified_Billings,Uncertified_Claims,\
            Retention_Withheld,Retention_Classification,Committed_Outstanding,\
            Outcome_Reasonably_Measurable,Recoverable_Costs,Progress_Method,\
            Output_Percent,Prior_Transaction_Price,Prior_Estimated_Cost_At_Completion,\
            Prior_Costs_Incurred,Prior_Estimated_Cost_To_Complete,Prior_Revenue_To_Date,\
            Gst_Rate,Assets_Used_Carrying";
        let row1 = "J1,Acme,Build,1000,0,0,0,400,0,0,600,300,0,0,review,0,yes,,\
            cost_to_cost,,,,,,,0.10,";
        let csv = format!("{header}\n{row1}\n");
        let parsed = read_contracts("jobs.csv", csv.as_bytes(), &mapping).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].contract_id, "J1");
        assert_eq!(parsed[0].customer, "Acme");

        let dup_row = format!("{header}\n{row1}\n{row1}\n");
        let err = read_contracts("jobs.csv", dup_row.as_bytes(), &mapping).unwrap_err();
        assert_eq!(
            err,
            Failure::Message(
                "jobs.csv has unreadable cells:\n  row 3: contract_id 'J1' already used on row 2"
                    .into()
            )
        );

        let dup_hdr = "contract_id,CONTRACT_ID\nJ1,J1\n";
        let err = read_contracts("dup.csv", dup_hdr.as_bytes(), &mapping).unwrap_err();
        assert_eq!(
            err,
            Failure::Message("duplicated column heading 'CONTRACT_ID'".into())
        );
    }
}
