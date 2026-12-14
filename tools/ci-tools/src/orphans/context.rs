// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Workflow expressions, conditions, matrices and step settings.

use super::*;

pub(super) fn substitute(text: &str, inputs: &Inputs, matrix: &[(String, String)]) -> String {
    EXPRESSION
        .replace_all(text, |found: &Captures| {
            let value = if &found[1] == "inputs" {
                inputs.get(&found[2])
            } else {
                matrix
                    .iter()
                    .find(|(key, _)| *key == found[2])
                    .map(|(_, value)| value)
            };
            value.map_or_else(|| found[0].to_owned(), Clone::clone)
        })
        .into_owned()
}

/// A sequence of plain values, in block or [a, b] form; None for anything else.
pub(super) fn items(value: Option<&Node>) -> Option<Vec<String>> {
    match value? {
        Node::Str(text) if text.starts_with('[') && text.ends_with(']') && text.len() > 1 => {
            text[1..text.len() - 1].split(',').map(flow_item).collect()
        }
        Node::List(items) if !items.is_empty() => items
            .iter()
            .map(|item| match item {
                Node::Str(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// An item of a [a, b] list: a name, bare or between matching quotes.
pub(super) fn flow_item(item: &str) -> Option<String> {
    let item = strip(item);
    let inner = match item.chars().next() {
        Some(quote @ ('"' | '\'')) if item.len() > 1 && item.ends_with(quote) => {
            &item[1..item.len() - 1]
        }
        _ => item,
    };
    WORDS.is_match(inner).then(|| inner.to_owned())
}

pub(super) fn reusable(flow: &Node) -> bool {
    match at(Some(flow), &["on"]) {
        Some(Node::Str(text)) => text.contains("workflow_call"),
        Some(Node::List(items)) => items.contains(&Node::Str("workflow_call".into())),
        Some(Node::Map(map)) => map.iter().any(|(key, _)| key == "workflow_call"),
        None => false,
    }
}

pub(super) fn needed(job: &Node, where_: &str) -> Result<Vec<String>, Stop> {
    match at(Some(job), &["needs"]) {
        None => Ok(Vec::new()),
        Some(Node::Str(need)) if !need.starts_with('[') => Ok(vec![need.clone()]),
        Some(needs) => items(Some(needs)).ok_or_else(|| {
            Stop::Unreadable(format!(
                "{where_}: needs {} is outside the grammar",
                repr_node(needs)
            ))
        }),
    }
}

pub(super) fn lookup<'a>(map: &'a Map, key: &str) -> Option<&'a Node> {
    map.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

/// The names a job's conditions can test: its call's string inputs;
/// needs.JOB.result for each job it needs, which is success, as a job with no
/// status function in its condition runs only when they succeed; and
/// needs.JOB.outputs.NAME for each output those jobs declare, with its
/// declared expression, as its value is not known.
pub(super) fn context(
    inputs: &Inputs,
    job: &Node,
    jobs: &Map,
    where_: &str,
) -> Result<Names, Stop> {
    let mut names: Names = inputs
        .iter()
        .map(|(key, value)| (format!("inputs.{key}"), value.clone()))
        .collect();
    for need in needed(job, where_)? {
        let Some(needed_job) = lookup(jobs, &need) else {
            return Err(Stop::Unreadable(format!(
                "{where_}: needs {}, which is not a job",
                repr(&need)
            )));
        };
        names.insert(format!("needs.{need}.result"), "success".into());
        if let Some(Node::Map(outputs)) = at(Some(needed_job), &["outputs"]) {
            for (output, expression) in outputs {
                names.insert(format!("needs.{need}.outputs.{output}"), py_str(expression));
            }
        }
    }
    Ok(names)
}

/// Whether a job's or step's condition can hold with the values in names,
/// given the needs outputs in free (None when it cannot run anyway): if so, free
/// with the needs outputs it requires added; if not, None. Either way the
/// condition must fit the grammar. A job runs only with the outputs its
/// condition requires, but a step's condition cannot set one: its job runs and
/// passes either way, so the step may test only an output that free sets.
pub(super) fn holds(
    condition: Option<&Node>,
    where_: &str,
    flow: &str,
    names: &Names,
    free: Option<Needs>,
    step: bool,
) -> Result<Option<Needs>, Stop> {
    let Some(condition) = condition else {
        return Ok(free);
    };
    let text = condition_text(condition);
    let known = free.is_some();
    let (mut possible, mut free) = (known, free.unwrap_or_default());
    for term in text.split(" && ") {
        if let Some(output) = OUTPUT.captures(term) {
            if !names.contains_key(&format!("needs.{}.result", &output["job"])) {
                return Err(Stop::Unreadable(format!(
                    "{where_}: {} names a job it does not need",
                    repr(term)
                )));
            }
            if !names.contains_key(&output["name"]) {
                return Err(Stop::Unreadable(format!(
                    "{where_}: {} names an output its job does not declare",
                    repr(term)
                )));
            }
            let key = (flow.to_owned(), output["name"].to_owned());
            let value = output["value"].to_lowercase();
            if step && known && !free.contains_key(&key) {
                return Err(Stop::Unreadable(format!(
                    "{where_}: {} tests an output its job's condition leaves open",
                    repr(term)
                )));
            }
            possible &= *free.entry(key).or_insert_with(|| value.clone()) == value;
            continue;
        }
        possible &= decides(term, where_, names)?;
    }
    Ok(possible.then_some(free))
}

/// Whether a term other than an output test can hold, from the known names.
pub(super) fn decides(term: &str, where_: &str, names: &Names) -> Result<bool, Stop> {
    let choice = CHOICE.captures(term);
    let parts: Vec<&str> = match &choice {
        Some(choice) => choice
            .get(1)
            .map_or("", |inner| inner.as_str())
            .split(" || ")
            .collect(),
        None => vec![term],
    };
    let tests: Vec<Captures> = parts
        .iter()
        .filter_map(|part| BOUND.captures(part))
        .collect();
    if tests.len() < parts.len() {
        return Err(Stop::Unreadable(format!(
            "{where_}: {} is outside the condition grammar",
            repr(term)
        )));
    }
    for test in &tests {
        if names
            .get(&test["name"])
            .is_none_or(|value| value.contains("${{"))
        {
            return Err(Stop::Unreadable(format!(
                "{where_}: cannot decide {} without a known {}",
                repr(term),
                &test["name"]
            )));
        }
    }
    Ok(tests.iter().any(|test| {
        (names[&test["name"]].to_lowercase() == test["value"].to_lowercase())
            == (&test["op"] == "==")
    }))
}

/// A condition's text with its literals kept, spaces collapsed and any
/// expression braces removed.
pub(super) fn condition_text(condition: &Node) -> String {
    let condition = py_str(condition);
    let text = LITERAL_OR_SPACE.replace_all(&condition, |found: &Captures| {
        found
            .get(1)
            .map_or(" ", |literal| literal.as_str())
            .to_owned()
    });
    let text = strip(&text);
    if text.starts_with("${{") && text.ends_with("}}") {
        strip(&text[3..text.len() - 2]).to_owned()
    } else {
        text.to_owned()
    }
}

/// A step's run setting, else its job's default, else its workflow's.
pub(super) fn setting<'a>(
    flow: &'a Node,
    job: &'a Node,
    step: &'a Node,
    key: &str,
) -> Option<&'a Node> {
    let options = [
        at(Some(step), &[key]),
        at(Some(job), &["defaults", "run", key]),
        at(Some(flow), &["defaults", "run", key]),
    ];
    options
        .into_iter()
        .find(|option| truthy(*option))
        .unwrap_or(options[2])
}

/// The rows of a matrix's include list of string maps.
pub(super) fn include_rows(include: &Node) -> Option<Vec<Row>> {
    match include {
        Node::List(rows) if !rows.is_empty() => rows
            .iter()
            .map(|row| match row {
                Node::Map(row) => row
                    .iter()
                    .map(|(key, value)| match value {
                        Node::Str(value) => Some((key.clone(), value.clone())),
                        _ => None,
                    })
                    .collect(),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// The product of a matrix's axes, in their order.
pub(super) fn product_rows(matrix: &Map) -> Option<Vec<Row>> {
    matrix
        .iter()
        .map(|(_, values)| items(Some(values)))
        .collect::<Option<Vec<_>>>()
        .map(|axes| {
            axes.iter()
                .zip(matrix)
                .fold(vec![Vec::new()], |rows: Vec<Row>, (axis, (key, _))| {
                    rows.iter()
                        .flat_map(|row| {
                            axis.iter().map(move |value| {
                                let mut row = row.clone();
                                row.push((key.clone(), value.clone()));
                                row
                            })
                        })
                        .collect()
                })
        })
}

/// A reusable workflow's string inputs with their defaults.
pub(super) fn input_defaults(flow: Option<&Node>) -> Inputs {
    let mut defaults = Inputs::new();
    if let Some(Node::Map(specs)) = at(flow, &["on", "workflow_call", "inputs"]) {
        for (key, spec) in specs {
            // Conditions compare strings; GitHub compares a boolean or number otherwise.
            if at(Some(spec), &["type"]) == Some(&Node::Str("string".into())) {
                let default = at(Some(spec), &["default"]).filter(|value| truthy(Some(value)));
                defaults.insert(key.clone(), default.map(py_str).unwrap_or_default());
            }
        }
    }
    defaults
}

/// The names a step's condition sees on its runner, refusing several lines
/// off Linux and macOS.
pub(super) fn step_names(
    names: &Names,
    job: &Node,
    inputs: &Inputs,
    row: &Row,
    step: &Step,
) -> Result<Names, Stop> {
    let label = match at(Some(job), &["runs-on"]) {
        Some(Node::Str(label)) => substitute(label, inputs, row),
        _ => String::new(),
    };
    let mut names = names.clone();
    let os = HOSTED
        .iter()
        .find(|(image, _)| *image == label)
        .map(|(_, os)| *os);
    if let Some(os) = os {
        names.insert("runner.os".into(), os.into());
    }
    // Unset off Linux and macOS, the shell is PowerShell, where a failing
    // native command fails the step only if it is the last.
    if step.several && !matches!(os, Some("Linux" | "macOS")) {
        return Err(Stop::Unreadable(format!(
            "{}: several lines on {} need shell: bash",
            step.here,
            repr(&label)
        )));
    }
    Ok(names)
}

/// A step's env over its job's over its workflow's, refused outside the grammar.
pub(super) fn step_env(flow: &Node, job: &Node, step: &Node, here: &str) -> Result<Map, Stop> {
    // A step's env overrides its job's, which overrides its workflow's.
    let mut env = Map::new();
    for variables in [
        at(Some(flow), &["env"]),
        at(Some(job), &["env"]),
        at(Some(step), &["env"]),
    ] {
        let unknown = match variables {
            Some(Node::Map(map)) => {
                let mut unknown: Vec<Node> = map
                    .iter()
                    .filter(|(key, _)| !ENVIRONMENT.contains(&key.as_str()))
                    .map(|(key, _)| Node::Str(key.clone()))
                    .collect();
                unknown.sort_by_key(py_str);
                (!unknown.is_empty()).then_some(Node::List(unknown))
            }
            other => other.filter(|other| truthy(Some(other))).cloned(),
        };
        if let Some(unknown) = unknown {
            return Err(Stop::Unreadable(format!(
                "{here}: env {} is outside the step grammar",
                repr_node(&unknown)
            )));
        }
        if let Some(Node::Map(map)) = variables {
            for (key, value) in map {
                insert(&mut env, key.clone(), value.clone());
            }
        }
    }
    Ok(env)
}
