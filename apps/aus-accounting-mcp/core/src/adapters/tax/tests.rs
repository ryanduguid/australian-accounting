use serde_json::{Value, json};

/// The advertised entries of the kinds with typed facts, whose periods, scopes and
/// optional inputs the input schema narrows.
fn typed_worksheets() -> Value {
    let spec = crate::contracts::tool("calculate_tax_worksheet").unwrap();
    let mapping = &spec["inputSchema"]["properties"]["facts"]["discriminator"]["mapping"];
    let mut catalogue = super::advertised_worksheets().unwrap();
    let kinds = catalogue.as_object_mut().unwrap();
    kinds.retain(|kind, _| mapping.get(kind).is_some());
    assert_eq!(kinds.len(), 14);
    catalogue
}

fn year(date: &Value) -> u32 {
    date.as_str().unwrap()[..4].parse().unwrap()
}

/// The years from `first` on that a text names. Earlier years name legislation or
/// history, such as ITAA 1997 or assets first held from 10 May 2006, not periods.
fn named_years(text: &str, first: u32) -> Vec<u32> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| word.len() == 4)
        .filter_map(|word| word.parse().ok())
        .filter(|named| *named >= first)
        .collect()
}

/// Every year a served worksheet scope names falls in one of the worksheet's
/// advertised periods, in the scope resource and in each period's result.
#[test]
fn every_year_a_scope_names_is_an_advertised_period() {
    let catalogue = typed_worksheets();
    let catalogue = catalogue.as_object().unwrap();
    let periods = |entry: &Value| entry["supported_periods"].as_array().unwrap().clone();
    let first = catalogue
        .values()
        .flat_map(periods)
        .map(|period| year(&period["start"]))
        .min()
        .unwrap();
    for (kind, entry) in catalogue {
        let periods = periods(entry);
        let mut scopes = vec![entry["scope"].clone()];
        for period in &periods {
            let mut facts = entry["example"]["facts"].clone();
            let arguments = period["arguments"].as_object().unwrap();
            facts.as_object_mut().unwrap().extend(arguments.clone());
            let result = super::calculate(&json!({ "facts": facts })).unwrap();
            scopes.push(result["scope"].clone());
        }
        for scope in &scopes {
            let scope = scope.as_str().unwrap();
            for named in named_years(scope, first) {
                assert!(
                    periods.iter().any(|period| {
                        (year(&period["start"])..=year(&period["end"])).contains(&named)
                    }),
                    "{kind} names {named}, outside its advertised periods: {scope}"
                );
            }
        }
    }
}

/// The served Medicare levy scope excludes part-year residence exactly when the
/// published facts cannot give a part-year resident's `non_resident_days`, and the
/// engine's own scope, which takes them, no longer does: each narrowing matches.
#[test]
fn the_medicare_levy_scope_excludes_part_year_residence_only_without_its_days() {
    let engine =
        australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    let served = super::advertised_worksheets().unwrap();
    for catalogue in [&engine, &served] {
        let entry = &catalogue["medicare_levy"];
        let takes_days = entry["optional_inputs"].get("non_resident_days").is_some();
        let scope = entry["scope"].as_str().unwrap();
        assert_eq!(
            scope.contains("part-year residence."),
            !takes_days,
            "{scope}"
        );
    }
    assert!(engine["medicare_levy"]["optional_inputs"]["non_resident_days"].is_string());
}

/// Each narrowing still finds its words in the engine's scope, so an engine change
/// that rewords a narrowed scope fails here instead of serving the wider words.
#[test]
fn every_narrowed_scope_is_in_the_engines_words() {
    let catalogue =
        australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    for (kind, wide, _) in super::NARROWED_SCOPE {
        let scope = catalogue[kind]["scope"].as_str().unwrap();
        assert!(scope.contains(wide), "{kind}: {wide}");
    }
}

/// The published Medicare levy facts take no exemption days, so the served scope
/// still excludes exemptions, in the catalogue and in a result.
#[test]
fn the_medicare_levy_scope_excludes_the_exemptions_its_facts_cannot_give() {
    let catalogue = super::advertised_worksheets().unwrap();
    let entry = &catalogue["medicare_levy"];
    let mut facts = entry["example"]["facts"].clone();
    let first = entry["supported_periods"][0]["arguments"]
        .as_object()
        .unwrap();
    facts.as_object_mut().unwrap().extend(first.clone());
    let result = super::calculate(&json!({ "facts": facts })).unwrap();
    for scope in [&entry["scope"], &result["scope"]] {
        let scope = scope.as_str().unwrap();
        assert!(scope.contains("not entitled to any full or half Medicare levy exemption"));
        assert!(scope.contains("Excludes exemptions,"), "{scope}");
    }
}

/// The published Medicare levy facts take no SAPTO, spouse or dependant inputs, so the
/// served scope neither asks for them nor describes the reductions they drive.
#[test]
fn the_medicare_levy_scope_names_no_family_inputs_its_facts_cannot_give() {
    let catalogue = super::advertised_worksheets().unwrap();
    let scope = catalogue["medicare_levy"]["scope"].as_str().unwrap();
    for wide in ["SAPTO", "spouse's", "family reduction"] {
        assert!(!scope.contains(wide), "{wide}: {scope}");
    }
}

/// The served catalogue offers no optional input its kind's published facts refuse,
/// such as the contribution caps carry-forward inputs.
#[test]
fn every_served_optional_input_is_a_published_fact() {
    let catalogue = typed_worksheets();
    let spec = crate::contracts::tool("calculate_tax_worksheet").unwrap();
    let schema = &spec["inputSchema"];
    let mapping = &schema["properties"]["facts"]["discriminator"]["mapping"];
    for (kind, entry) in catalogue.as_object().unwrap() {
        let pointer = mapping[kind].as_str().unwrap().strip_prefix('#').unwrap();
        let facts = &schema.pointer(pointer).unwrap()["properties"];
        let optional = entry.get("optional_inputs").and_then(Value::as_object);
        for name in optional.into_iter().flat_map(|names| names.keys()) {
            assert!(facts.get(name).is_some(), "{kind} offers {name}");
        }
    }
    let caps = catalogue["contribution_caps"]["optional_inputs"]
        .as_object()
        .unwrap();
    assert_eq!(
        caps.keys().collect::<Vec<_>>(),
        ["july_2026_transitional_contributions"]
    );
}

/// The published contribution caps facts take only the unused total, so the served
/// scope does not describe the carry-forward by year their schema refuses.
#[test]
fn the_contribution_caps_scope_describes_only_the_supplied_unused_total() {
    let catalogue = super::advertised_worksheets().unwrap();
    let entry = &catalogue["contribution_caps"];
    let mut facts = entry["example"]["facts"].clone();
    let first = entry["supported_periods"][0]["arguments"]
        .as_object()
        .unwrap();
    facts.as_object_mut().unwrap().extend(first.clone());
    let result = super::calculate(&json!({ "facts": facts })).unwrap();
    for scope in [&entry["scope"], &result["scope"]] {
        let scope = scope.as_str().unwrap();
        assert!(scope.contains("Unused concessional cap is the established total"));
        for wide in ["year by year", "proposed", "defined benefit"] {
            assert!(!scope.contains(wide), "{wide}: {scope}");
        }
    }
}

const GST: &str = r#"{"kind":"gst","scope_confirmed":true,"year":"2025-26","amount":"1100","gst_inclusive":true}"#;
const HEADINGS: [&str; 5] = [
    "## Facts relied on",
    "## Calculation",
    "## Assumptions",
    "## Provisions and sources",
    "## Open issues",
];

/// A worksheet result with its file note taken out.
fn noted(facts: &Value) -> (Value, String) {
    let input = json!({ "facts": facts, "file_note": true });
    let mut result = super::calculate(&input).unwrap();
    let note = result.as_object_mut().unwrap().remove("file_note").unwrap();
    (result, note.as_str().unwrap().to_owned())
}

fn headings(note: &str) -> Vec<&str> {
    note.lines()
        .filter(|line| line.starts_with("## "))
        .collect()
}

/// As the Python server's tests/test_file_note.py has it.
#[test]
fn the_note_is_opt_in_and_leaves_the_result_unchanged() {
    let facts: Value = serde_json::from_str(GST).unwrap();
    let plain = super::calculate(&json!({ "facts": facts })).unwrap();
    assert!(plain.get("file_note").is_none());
    let declined = super::calculate(&json!({ "facts": facts, "file_note": false }));
    assert_eq!(declined.unwrap(), plain);
    assert_eq!(noted(&facts).0, plain);
}

/// The whole note for $1,100 including GST, in the Python server's
/// render_file_note order: GST is 1,100 / 11 = $100.00. The scope, sources,
/// warnings and source passage are the engine's own words.
#[test]
fn a_gst_note_restates_the_facts_figures_scope_sources_and_warnings() {
    let (result, note) = noted(&serde_json::from_str(GST).unwrap());
    let text = |key: &str| result[key].as_str().unwrap().to_owned();
    let list = |key: &str| result[key].as_array().unwrap().iter().map(text_of);
    let catalogue =
        australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    let passage = catalogue["gst"]["source_passage"].as_str().unwrap();
    let mut expected = vec![
        "# File note: gst worksheet, 2025-26".to_owned(),
        String::new(),
        format!(
            "Drafted from the {} {} result, which it restates without adding any figure.",
            text("engine"),
            text("engine_version")
        ),
    ];
    expected.extend(GST_FACTS_AND_TABLES.lines().map(str::to_owned));
    expected.push(text("scope"));
    expected.extend(["", "## Provisions and sources", ""].map(str::to_owned));
    expected.push(format!("The engine's source check covered: {passage}."));
    expected.push(String::new());
    let checked = text("source_checked");
    expected.extend(list("sources").map(|url| format!("- {url} (checked {checked})")));
    expected.extend(["", "## Open issues", ""].map(str::to_owned));
    expected.extend(list("warnings").map(|warning| format!("- {warning}")));
    expected.push(String::new());
    assert_eq!(note, expected.join("\n"));
    assert_eq!(headings(&note), HEADINGS);
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

const GST_FACTS_AND_TABLES: &str = "
## Facts relied on

Established by the operator and not verified by this server.

- `kind`: gst
- `scope_confirmed`: true
- `year`: 2025-26
- `amount`: 1100
- `gst_inclusive`: true

## Calculation

| Amount (AUD) | Value |
| --- | --- |
| `gst` | 100.00 |
| `exclusive` | 1000.00 |
| `inclusive` | 1100.00 |

| Rate | Value |
| --- | --- |
| `gst_rate` | 0.10 |

## Assumptions

The operator confirmed this scope:

";

fn numbers(text: &str) -> std::collections::BTreeSet<String> {
    let number = regex::Regex::new(r"\d+(?:\.\d+)?").unwrap();
    number
        .find_iter(text)
        .map(|m| m.as_str().to_owned())
        .collect()
}

/// Every advertised kind's note has the 5 sections in order and every amount,
/// and states no number beyond the facts, the result and the source passage.
#[test]
fn every_kind_yields_a_note_whose_every_number_comes_from_the_result() {
    let catalogue = typed_worksheets();
    for (kind, entry) in catalogue.as_object().unwrap() {
        let mut facts = entry["example"]["facts"].clone();
        let first = entry["supported_periods"][0]["arguments"]
            .as_object()
            .unwrap();
        facts.as_object_mut().unwrap().extend(first.clone());
        let (result, note) = noted(&facts);
        assert_eq!(headings(&note), HEADINGS, "{kind}");
        for (name, value) in result["amounts"].as_object().unwrap() {
            let row = format!("| `{name}` | {} |", super::shown(value));
            assert!(note.contains(&row), "{kind}: {row}");
        }
        let passage = entry["source_passage"].as_str().unwrap_or_default();
        let stated = numbers(&format!("{facts}{result}{passage}"));
        let invented: Vec<_> = numbers(&note).difference(&stated).cloned().collect();
        assert!(invented.is_empty(), "{kind} states {invented:?}");
    }
}

/// Every served kind's catalogue example calculates through the tool call, with its
/// output checked against the declared output schema.
#[test]
fn every_served_kind_calculates_its_example() {
    let catalogue = super::advertised_worksheets().unwrap();
    let failed: Vec<String> = catalogue
        .as_object()
        .unwrap()
        .iter()
        .filter_map(|(kind, entry)| {
            let facts = &entry["example"]["facts"];
            let reply = crate::call("calculate_tax_worksheet", &json!({ "facts": facts }));
            let text = reply["content"][0]["text"].as_str().unwrap_or_default();
            (reply["isError"] != false).then(|| {
                let text: String = text.chars().take(160).collect();
                format!("{kind}: {text}")
            })
        })
        .collect();
    assert!(
        failed.is_empty(),
        "{}",
        failed.join(
            "
"
        )
    );
}

const RELEASED: &str = include_str!("../../../data/released-worksheets.txt");

/// The served kinds are the pinned released list, each in the input schema, and
/// the linked engine is the release the list names.
#[test]
fn serves_exactly_the_released_kinds() {
    let tag = format!(
        "australian-tax-calculators/v{}",
        australian_tax_calculators::engine::VERSION
    );
    assert!(RELEASED.contains(&tag), "the list does not name {tag}");
    let released: Vec<&str> = RELEASED
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let mut served: Vec<&str> = super::kinds().collect();
    served.sort_unstable();
    let mut expected = released.clone();
    expected.sort_unstable();
    assert_eq!(served, expected);
    let catalogue = super::advertised_worksheets().unwrap();
    assert_eq!(catalogue.as_object().unwrap().len(), released.len());
}

/// Each of the 22 released kinds the list keeps out is an engine kind that both
/// tools refuse, even with its own catalogue example; with the served kinds they
/// make up the whole release.
#[test]
fn refuses_each_unserved_released_kind() {
    let engine =
        australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    let unserved: Vec<&str> = RELEASED
        .lines()
        .filter_map(|line| line.strip_prefix("#   "))
        .collect();
    assert_eq!(unserved.len(), 22);
    assert_eq!(
        super::kinds().count() + unserved.len(),
        engine.as_object().unwrap().len()
    );
    for kind in unserved {
        let facts = &engine[kind]["example"]["facts"];
        assert_eq!(facts["kind"], kind);
        let reply = crate::call("calculate_tax_worksheet", &json!({ "facts": facts }));
        assert_eq!(reply["isError"], true, "{kind}: {reply}");
        let reply = crate::call("describe_tax_worksheet", &json!({ "kind": kind }));
        assert_eq!(reply["isError"], true, "{kind}: {reply}");
    }
}

/// Every served kind refuses its own example when the scope is not confirmed.
#[test]
fn every_served_kind_refuses_an_unconfirmed_scope() {
    let catalogue = super::advertised_worksheets().unwrap();
    for (kind, entry) in catalogue.as_object().unwrap() {
        let mut facts = entry["example"]["facts"].clone();
        facts["scope_confirmed"] = json!(false);
        let reply = crate::call("calculate_tax_worksheet", &json!({ "facts": facts }));
        assert_eq!(reply["isError"], true, "{kind}: {reply}");
    }
}

/// describe_tax_worksheet gives every served kind's advertised entry, through
/// the tool call with its output check, and refuses other kinds.
#[test]
fn describes_each_served_kind_and_refuses_others() {
    let catalogue = super::advertised_worksheets().unwrap();
    for kind in super::kinds() {
        let reply = crate::call("describe_tax_worksheet", &json!({ "kind": kind }));
        assert_eq!(reply["isError"], false, "{reply}");
        assert_eq!(reply["structuredContent"], catalogue[kind]);
    }
    for kind in ["not_a_kind", ""] {
        let reply = crate::call("describe_tax_worksheet", &json!({ "kind": kind }));
        assert_eq!(reply["isError"], true);
        let text = reply["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("is not a worksheet kind"), "{text}");
    }
    let long = "k".repeat(81);
    let reply = crate::call("describe_tax_worksheet", &json!({ "kind": long }));
    assert_eq!(reply["isError"], true);
}

/// The freshness rows come from one parse, and carry each kind's source passage.
#[test]
fn freshness_is_worked_out_once_with_source_passages() {
    let first = super::advertised_freshness().unwrap();
    assert!(std::ptr::eq(first, super::advertised_freshness().unwrap()));
    let worksheets = super::advertised_worksheets().unwrap();
    for (kind, entry) in first.as_object().unwrap() {
        assert_eq!(
            entry["source_passage"], worksheets[kind]["source_passage"],
            "{kind}"
        );
    }
}

#[test]
fn file_note_helpers_handle_null_values_and_empty_tables() {
    assert_eq!(super::shown(&Value::Null), "None");
    assert!(super::table("Rate", &json!({})).is_empty());
    let mut record = json!({});
    super::served_scope("gst", &mut record);
    assert!(record.get("scope").is_none());
}

#[test]
fn other_kinds_refuse_unlisted_inputs_and_non_plain_decimals() {
    let kind = super::other_kinds(super::input_schema().unwrap())
        .next()
        .unwrap();
    let entry = super::entry(kind).unwrap();
    let input = ["required_inputs", "optional_inputs"]
        .iter()
        .find_map(|inputs| entry[*inputs].as_object()?.keys().next().cloned())
        .unwrap();

    let mut unlisted =
        serde_json::Map::from_iter([("zz".to_owned(), json!("1")), ("aa".to_owned(), json!("1"))]);
    assert_eq!(
        super::other_inputs(kind, &mut unlisted).unwrap_err(),
        format!(
            "{kind} does not take aa, zz; describe_tax_worksheet lists its required_inputs and optional_inputs."
        )
    );

    let mut exponent = serde_json::Map::from_iter([(input.clone(), json!({"x": ["1e3"]}))]);
    assert_eq!(
        super::other_inputs(kind, &mut exponent).unwrap_err(),
        format!("{input}.x[0]: '1e3' is not a decimal amount")
    );
}

#[test]
fn withholding_scales_preserve_json_types_in_the_hosted_connector() {
    let catalogue = super::advertised_worksheets().unwrap();
    for kind in ["payg_withholding", "study_loan_withholding"] {
        let mut facts = catalogue[kind]["example"]["facts"].clone();
        let call = |facts: &Value| crate::call("calculate_tax_worksheet", &json!({"facts":facts}));
        assert_eq!(call(&facts)["isError"], false, "{kind}");
        for scale in [
            json!(true),
            json!(false),
            json!(1.0),
            json!(2.0),
            json!(3.0),
            json!(4.0),
            json!(5.0),
            json!(6.0),
            serde_json::from_str("2e0").unwrap(),
            json!(1.5),
            json!("1"),
        ] {
            facts["scale"] = scale;
            let reply = call(&facts);
            assert_eq!(reply["isError"], true, "{kind}: {facts}");
            let message = reply["content"][0]["text"].as_str().unwrap();
            assert!(message.contains("scale"));
            assert_eq!(
                message.contains("JSON integer"),
                facts["scale"].is_f64() && facts["scale"] != json!(1.5),
                "{message}"
            );
        }
    }
}
