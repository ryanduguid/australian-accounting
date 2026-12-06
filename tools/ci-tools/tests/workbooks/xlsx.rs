// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Minimal XLSX/OOXML reader, decimal normaliser and CSV parser for the
//! workbook tests, built only on std and the workspace crates already locked in
//! Cargo.lock.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use chrono::{Days, NaiveDate};
use flate2::Crc;
use flate2::read::DeflateDecoder;
use regex::Regex;

/// Canonical decimal representation matching Python `Decimal` equality.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal {
    canonical: String,
}

impl Decimal {
    pub fn parse(raw: &str) -> Self {
        let s = raw.trim();
        let (neg, rest) = match s.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, s.strip_prefix('+').unwrap_or(s)),
        };
        let (mantissa, exp) = match rest.find(['e', 'E']) {
            Some(i) => (
                &rest[..i],
                rest[i + 1..].parse::<isize>().expect("valid exponent"),
            ),
            None => (rest, 0),
        };
        let (int_part, frac_part) = match mantissa.split_once('.') {
            Some((a, b)) => (a, b),
            None => (mantissa, ""),
        };
        assert!(
            !int_part.is_empty() || !frac_part.is_empty(),
            "empty decimal {raw:?}"
        );
        assert!(
            int_part.bytes().all(|b| b.is_ascii_digit())
                && frac_part.bytes().all(|b| b.is_ascii_digit()),
            "invalid decimal {raw:?}"
        );
        let digits = format!("{int_part}{frac_part}");
        let pos = int_part.len() as isize + exp;
        let (raw_int, raw_frac) = if pos <= 0 {
            (
                String::new(),
                format!("{}{digits}", "0".repeat((-pos) as usize)),
            )
        } else if (pos as usize) >= digits.len() {
            (
                format!("{digits}{}", "0".repeat(pos as usize - digits.len())),
                String::new(),
            )
        } else {
            let (a, b) = digits.split_at(pos as usize);
            (a.to_owned(), b.to_owned())
        };
        Self::from_parts(neg, &raw_int, &raw_frac)
    }

    fn from_parts(neg: bool, raw_int: &str, raw_frac: &str) -> Self {
        let int = raw_int.trim_start_matches('0');
        let frac = raw_frac.trim_end_matches('0');
        if int.is_empty() && frac.is_empty() {
            return Self {
                canonical: "0".into(),
            };
        }
        let sign = if neg { "-" } else { "" };
        let int = if int.is_empty() { "0" } else { int };
        let canonical = if frac.is_empty() {
            format!("{sign}{int}")
        } else {
            format!("{sign}{int}.{frac}")
        };
        Self { canonical }
    }

    pub fn from_excel_num(raw: &str) -> Self {
        let trimmed = raw.trim();
        if !trimmed.contains(['.', 'e', 'E']) {
            return Self::parse(trimmed);
        }
        let val: f64 = trimmed
            .parse()
            .unwrap_or_else(|e| panic!("invalid float {trimmed:?}: {e}"));
        Self::parse(&val.to_string())
    }

    /// Round half-to-even to 4 decimal places, matching `Decimal.quantize(Decimal("0.0001"))`.
    pub fn quantize_4dp(&self) -> Self {
        let (neg, rest) = match self.canonical.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, self.canonical.as_str()),
        };
        let (int_part, frac_part) = rest.split_once('.').unwrap_or((rest, ""));
        if frac_part.len() <= 4 {
            return self.clone();
        }
        let (kept, tail) = frac_part.split_at(4);
        let first_drop = tail.as_bytes()[0];
        let rest_nonzero = tail.as_bytes()[1..].iter().any(|&b| b != b'0');
        let last_kept_odd = (kept.as_bytes()[3] - b'0') % 2 == 1;
        let round_up = first_drop > b'5' || (first_drop == b'5' && (rest_nonzero || last_kept_odd));
        let mut digits: Vec<u8> = format!("{int_part}{kept}").into_bytes();
        if round_up {
            let mut carry = 1u8;
            for b in digits.iter_mut().rev() {
                let sum = (*b - b'0') + carry;
                *b = b'0' + (sum % 10);
                carry = sum / 10;
                if carry == 0 {
                    break;
                }
            }
            if carry > 0 {
                digits.insert(0, b'0' + carry);
            }
        }
        let combined = String::from_utf8(digits).unwrap();
        let split = combined.len() - 4;
        Self::from_parts(neg, &combined[..split], &combined[split..])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CellKind {
    Empty,
    Str(String),
    Num(String),
    Bool(bool),
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub kind: CellKind,
    pub formula: Option<String>,
    pub number_format: String,
}

pub struct TableColumn {
    pub calculated_formula: Option<String>,
}

pub struct Table {
    pub reference: String,
    pub columns: Vec<TableColumn>,
}

impl Table {
    pub fn last_row(&self) -> usize {
        let digits: String = self
            .reference
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        digits
            .parse()
            .unwrap_or_else(|_| panic!("table ref missing trailing row: {:?}", self.reference))
    }
}

pub struct Worksheet {
    cells: BTreeMap<(usize, usize), Cell>,
    max_row: usize,
    protected: bool,
    hidden_cols: Vec<(usize, usize)>,
    validations: Vec<(String, Vec<String>)>,
    tables: BTreeMap<String, Table>,
}

impl Worksheet {
    pub fn cell(&self, row: usize, col: usize) -> Option<&Cell> {
        self.cells.get(&(row, col))
    }

    pub fn at(&self, coord: &str) -> Option<&Cell> {
        let (row, col) =
            parse_cell_coord(coord).unwrap_or_else(|| panic!("invalid cell coordinate {coord:?}"));
        self.cell(row, col)
    }

    pub fn max_row(&self) -> usize {
        self.max_row
    }

    pub fn titles(&self) -> Vec<String> {
        let max_col = self
            .cells
            .keys()
            .filter(|(r, _)| *r == 1)
            .map(|(_, c)| *c)
            .max()
            .unwrap_or(0);
        (1..=max_col)
            .map(|col| str_or_empty(self.cell(1, col)).to_owned())
            .collect()
    }

    pub fn col_index(&self, title: &str) -> usize {
        self.titles()
            .iter()
            .position(|t| t == title)
            .unwrap_or_else(|| panic!("missing column {title:?}"))
    }

    pub fn named_rows(&self) -> Vec<BTreeMap<String, Option<&Cell>>> {
        let titles = self.titles();
        (2..=self.max_row)
            .filter(|&row| opt_str(self.cell(row, 1)).is_some())
            .map(|row| {
                titles
                    .iter()
                    .enumerate()
                    .map(|(idx, title)| (title.clone(), self.cell(row, idx + 1)))
                    .collect()
            })
            .collect()
    }

    pub fn is_protected(&self) -> bool {
        self.protected
    }

    pub fn hidden_col_ranges(&self) -> &[(usize, usize)] {
        &self.hidden_cols
    }

    pub fn data_validations(&self) -> &[(String, Vec<String>)] {
        &self.validations
    }

    pub fn table(&self, name: &str) -> &Table {
        self.tables
            .get(name)
            .unwrap_or_else(|| panic!("missing table {name:?}"))
    }
}

pub struct Workbook {
    names: Vec<String>,
    entries: BTreeMap<String, Vec<u8>>,
    sheet_order: Vec<String>,
    sheets: BTreeMap<String, Worksheet>,
    defined_names: BTreeMap<String, String>,
}

impl Workbook {
    pub fn open(path: &Path) -> Self {
        let bytes = std::fs::read(path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        let (names, entries) = read_zip(&bytes);
        let wb_xml = std::str::from_utf8(&entries["xl/workbook.xml"]).unwrap();
        let rels_xml = std::str::from_utf8(&entries["xl/_rels/workbook.xml.rels"]).unwrap();
        let wb_doc = parse_xml(wb_xml);
        let rels_doc = parse_xml(rels_xml);

        let mut wb_rels = BTreeMap::new();
        let mut shared_part = "xl/sharedStrings.xml".to_owned();
        let mut styles_part = "xl/styles.xml".to_owned();
        for rel in rels_doc.descendants("Relationship") {
            let id = rel.attr("Id").unwrap_or_default().to_owned();
            let kind = rel.attr("Type").unwrap_or_default();
            let target = rel.attr("Target").unwrap_or_default();
            let resolved = resolve_rel("xl/workbook.xml", target);
            if kind.ends_with("/sharedStrings") {
                shared_part = resolved.clone();
            } else if kind.ends_with("/styles") {
                styles_part = resolved.clone();
            }
            wb_rels.insert(id, resolved);
        }

        let shared = entries
            .get(&shared_part)
            .map(|b| parse_shared_strings(std::str::from_utf8(b).unwrap()))
            .unwrap_or_default();
        let styles = entries
            .get(&styles_part)
            .map(|b| parse_styles(std::str::from_utf8(b).unwrap()))
            .unwrap_or_default();

        let mut defined_names = BTreeMap::new();
        for dn in wb_doc.descendants("definedName") {
            if let Some(name) = dn.attr("name") {
                defined_names.insert(name.to_owned(), dn.text());
            }
        }

        let mut sheet_order = Vec::new();
        let mut sheets = BTreeMap::new();
        for sheet_el in wb_doc.descendants("sheet") {
            let name = sheet_el.attr("name").unwrap().to_owned();
            let rid = sheet_el.attr("id").unwrap();
            let part = &wb_rels[rid];
            let ws_xml = std::str::from_utf8(&entries[part]).unwrap();
            let rels_path = sheet_rels_path(part);
            let sheet_rels = entries
                .get(&rels_path)
                .map(|b| parse_rels(std::str::from_utf8(b).unwrap(), part))
                .unwrap_or_default();
            let ws = parse_worksheet(ws_xml, &shared, &styles, &sheet_rels, &entries);
            sheet_order.push(name.clone());
            sheets.insert(name, ws);
        }

        Self {
            names,
            entries,
            sheet_order,
            sheets,
            defined_names,
        }
    }

    pub fn entry_names(&self) -> &[String] {
        &self.names
    }

    pub fn read_bytes(&self, name: &str) -> &[u8] {
        &self.entries[name]
    }

    pub fn sheet_names(&self) -> Vec<&str> {
        self.sheet_order.iter().map(String::as_str).collect()
    }

    pub fn defined_name(&self, name: &str) -> Option<&str> {
        self.defined_names.get(name).map(String::as_str)
    }

    pub fn tables_xml_joined(&self) -> String {
        let mut joined = String::new();
        for name in &self.names {
            if name.starts_with("xl/tables/") {
                joined.push_str(std::str::from_utf8(&self.entries[name]).unwrap());
            }
        }
        joined
    }

    pub fn sheet(&self, name: &str) -> &Worksheet {
        self.sheets
            .get(name)
            .unwrap_or_else(|| panic!("missing worksheet {name:?}"))
    }
}

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn assert_clean_workbook(book: &Workbook, expected_sheets: &[&str], table_cols: &[&str]) {
    let bad: Vec<&String> = book
        .entry_names()
        .iter()
        .filter(|n| n.to_ascii_lowercase().contains("vba") || n.ends_with(".bin"))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
    let workbook_xml = book.read_bytes("xl/workbook.xml");
    assert!(!workbook_xml.windows(7).any(|w| w == b"absPath"));
    assert_eq!(book.sheet_names(), expected_sheets);
    assert_calculated_columns(book, table_cols);
}

pub fn assert_calculated_columns(book: &Workbook, columns: &[&str]) {
    if columns.is_empty() {
        return;
    }
    let tables = book.tables_xml_joined();
    for column in columns {
        let pattern = Regex::new(&format!(
            r#"name="{column}"[^>]*>\s*<calculatedColumnFormula>"#
        ))
        .unwrap();
        assert!(pattern.is_match(&tables), "{column}");
    }
}

pub fn opt_str(cell: Option<&Cell>) -> Option<&str> {
    match cell.map(|c| &c.kind) {
        None | Some(CellKind::Empty) => None,
        Some(CellKind::Str(s)) | Some(CellKind::Num(s)) => (!s.is_empty()).then_some(s.as_str()),
        Some(CellKind::Bool(true)) => Some("True"),
        Some(CellKind::Bool(false)) => Some("False"),
    }
}

pub fn str_or_empty(cell: Option<&Cell>) -> &str {
    opt_str(cell).unwrap_or("")
}

pub fn as_decimal(cell: Option<&Cell>) -> Option<Decimal> {
    match cell.map(|c| &c.kind) {
        None | Some(CellKind::Empty) | Some(CellKind::Bool(_)) => None,
        Some(CellKind::Num(raw)) => (!raw.is_empty()).then(|| Decimal::from_excel_num(raw)),
        Some(CellKind::Str(s)) => (!s.is_empty()).then(|| Decimal::parse(s)),
    }
}

pub fn as_i64(cell: Option<&Cell>) -> Option<i64> {
    match cell.map(|c| &c.kind) {
        None | Some(CellKind::Empty) | Some(CellKind::Bool(_)) => None,
        Some(CellKind::Num(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else if let Ok(v) = trimmed.parse::<i64>() {
                Some(v)
            } else {
                let f: f64 = trimmed.parse().ok()?;
                (f.is_finite() && f.fract() == 0.0).then_some(f as i64)
            }
        }
        Some(CellKind::Str(s)) => {
            let trimmed = s.trim();
            (!trimmed.is_empty()).then(|| trimmed.parse().unwrap())
        }
    }
}

pub fn as_date(cell: Option<&Cell>) -> Option<NaiveDate> {
    match cell.map(|c| &c.kind) {
        None | Some(CellKind::Empty) | Some(CellKind::Bool(_)) => None,
        Some(CellKind::Num(raw)) => {
            let f: f64 = raw.trim().parse().ok()?;
            assert!(f.is_finite() && f >= 61.0 && f.fract() == 0.0, "{raw:?}");
            let epoch = NaiveDate::from_ymd_opt(1899, 12, 30).unwrap();
            epoch.checked_add_days(Days::new(f as u64))
        }
        Some(CellKind::Str(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").ok()
            }
        }
    }
}

/// Minimal RFC-4180 CSV reader returning header-keyed rows.
pub fn parse_csv(text: &str, skip_comments: bool) -> Vec<BTreeMap<String, String>> {
    let body = if skip_comments {
        text.lines()
            .filter(|line| !line.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        text.to_owned()
    };
    let records = split_csv_records(&body);
    let Some((headers, rows)) = records.split_first() else {
        return Vec::new();
    };
    rows.iter()
        .map(|row| {
            headers
                .iter()
                .enumerate()
                .map(|(i, key)| (key.clone(), row.get(i).cloned().unwrap_or_default()))
                .collect()
        })
        .collect()
}

fn split_csv_records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => in_quotes = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut row));
            }
            '\n' => {
                row.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut row));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        records.push(row);
    }
    records
}

// ---------------------------------------------------------------------------
// ZIP reader (stored & raw-deflate entries using flate2 already in Cargo.lock)
// ---------------------------------------------------------------------------

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn find_eocd(bytes: &[u8]) -> usize {
    assert!(bytes.len() >= 22, "not a zip archive");
    let min_pos = bytes.len().saturating_sub((1 << 16) + 22);
    for pos in (min_pos..=bytes.len() - 22).rev() {
        if &bytes[pos..pos + 4] == b"PK\x05\x06" {
            let comment_len = u16_at(bytes, pos + 20) as usize;
            if pos + 22 + comment_len == bytes.len() {
                return pos;
            }
        }
    }
    panic!("missing zip end of central directory");
}

fn read_zip(bytes: &[u8]) -> (Vec<String>, BTreeMap<String, Vec<u8>>) {
    let eocd = find_eocd(bytes);
    assert!(
        !(eocd >= 20 && &bytes[eocd - 20..eocd - 16] == b"PK\x06\x07"),
        "ZIP64 not supported"
    );
    let cd_size = u32_at(bytes, eocd + 12) as usize;
    let cd_offset = u32_at(bytes, eocd + 16) as usize;
    let mut names = Vec::new();
    let mut entries = BTreeMap::new();
    let mut pos = cd_offset;
    let end = cd_offset + cd_size;
    while pos < end {
        assert_eq!(&bytes[pos..pos + 4], b"PK\x01\x02");
        let flags = u16_at(bytes, pos + 8);
        assert_eq!(flags & 0x01, 0, "encrypted zip entry not supported");
        let method = u16_at(bytes, pos + 10);
        let expected_crc = u32_at(bytes, pos + 16);
        let packed = u32_at(bytes, pos + 20) as usize;
        let size = u32_at(bytes, pos + 24) as usize;
        let name_len = u16_at(bytes, pos + 28) as usize;
        let extra_len = u16_at(bytes, pos + 30) as usize;
        let comment_len = u16_at(bytes, pos + 32) as usize;
        let local_offset = u32_at(bytes, pos + 42) as usize;
        let name = String::from_utf8(bytes[pos + 46..pos + 46 + name_len].to_vec()).unwrap();
        pos += 46 + name_len + extra_len + comment_len;

        assert_eq!(&bytes[local_offset..local_offset + 4], b"PK\x03\x04");
        let l_name_len = u16_at(bytes, local_offset + 26) as usize;
        let l_extra_len = u16_at(bytes, local_offset + 28) as usize;
        let data_start = local_offset + 30 + l_name_len + l_extra_len;
        let compressed = &bytes[data_start..data_start + packed];
        let out = match method {
            0 => compressed.to_vec(),
            8 => {
                let mut dec = DeflateDecoder::new(compressed);
                let mut buf = Vec::with_capacity(size);
                dec.read_to_end(&mut buf).unwrap();
                buf
            }
            other => panic!("unsupported zip method {other} for {name}"),
        };
        assert_eq!(out.len(), size, "size mismatch for {name}");
        let mut crc = Crc::new();
        crc.update(&out);
        assert_eq!(crc.sum(), expected_crc, "CRC mismatch for {name}");
        names.push(name.clone());
        entries.insert(name, out);
    }
    (names, entries)
}

// ---------------------------------------------------------------------------
// Minimal XML DOM parser & OOXML extractors
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum XmlNode {
    Element(XmlElement),
    Text(String),
}

#[derive(Clone, Debug)]
struct XmlElement {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlNode>,
}

impl XmlElement {
    fn local(&self) -> &str {
        self.name.rsplit(':').next().unwrap_or(&self.name)
    }

    fn attr(&self, local: &str) -> Option<&str> {
        if let Some((_, val)) = self.attrs.iter().find(|(k, _)| k == local) {
            return Some(val.as_str());
        }
        self.attrs
            .iter()
            .find(|(k, _)| !k.starts_with("xmlns") && k.rsplit(':').next() == Some(local))
            .map(|(_, v)| v.as_str())
    }

    fn text(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            if let XmlNode::Text(t) = child {
                out.push_str(t);
            }
        }
        out
    }

    fn child(&self, local: &str) -> Option<&XmlElement> {
        self.children.iter().find_map(|n| match n {
            XmlNode::Element(el) if el.local() == local => Some(el),
            _ => None,
        })
    }

    fn children(&self, local: &str) -> impl Iterator<Item = &XmlElement> {
        self.children.iter().filter_map(move |n| match n {
            XmlNode::Element(el) if el.local() == local => Some(el),
            _ => None,
        })
    }

    fn descendants(&self, local: &str) -> Vec<&XmlElement> {
        let mut found = Vec::new();
        let mut stack = vec![self];
        while let Some(node) = stack.pop() {
            if node.local() == local {
                found.push(node);
            }
            for child in node.children.iter().rev() {
                if let XmlNode::Element(el) = child {
                    stack.push(el);
                }
            }
        }
        found
    }
}

fn unescape_xml(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_owned();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let semi = after.find(';').expect("unterminated XML entity");
        let entity = &after[..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let cp = u32::from_str_radix(&entity[2..], 16).unwrap();
                out.push(char::from_u32(cp).unwrap());
            }
            _ if entity.starts_with('#') => {
                let cp: u32 = entity[1..].parse().unwrap();
                out.push(char::from_u32(cp).unwrap());
            }
            other => panic!("unknown XML entity &{other};"),
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    out
}

fn parse_attrs(raw: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let k_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let key = &raw[k_start..i];
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'=') {
            i += 1;
        }
        let quote = bytes[i];
        assert!(quote == b'"' || quote == b'\'', "expected quote in {raw:?}");
        i += 1;
        let v_start = i;
        while bytes[i] != quote {
            i += 1;
        }
        let val = unescape_xml(&raw[v_start..i]);
        i += 1;
        attrs.push((key.to_owned(), val));
    }
    attrs
}

fn parse_xml(input: &str) -> XmlElement {
    let text = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut stack = vec![XmlElement {
        name: String::new(),
        attrs: Vec::new(),
        children: Vec::new(),
    }];
    let mut rest = text;
    while let Some(lt) = rest.find('<') {
        if lt > 0 {
            stack
                .last_mut()
                .unwrap()
                .children
                .push(XmlNode::Text(unescape_xml(&rest[..lt])));
        }
        let after_lt = &rest[lt + 1..];
        if let Some(comment) = after_lt.strip_prefix("!--") {
            let end = comment.find("-->").expect("unterminated XML comment");
            rest = &comment[end + 3..];
        } else if let Some(cdata) = after_lt.strip_prefix("![CDATA[") {
            let end = cdata.find("]]>").expect("unterminated CDATA");
            stack
                .last_mut()
                .unwrap()
                .children
                .push(XmlNode::Text(cdata[..end].to_owned()));
            rest = &cdata[end + 3..];
        } else if after_lt.starts_with('?') {
            let end = after_lt.find("?>").expect("unterminated XML PI");
            rest = &after_lt[end + 2..];
        } else {
            let gt = find_tag_end(after_lt);
            let inside = &after_lt[..gt];
            rest = &after_lt[gt + 1..];
            if let Some(close_name) = inside.strip_prefix('/') {
                let el = stack.pop().unwrap();
                assert_eq!(el.name, close_name.trim());
                stack
                    .last_mut()
                    .unwrap()
                    .children
                    .push(XmlNode::Element(el));
            } else {
                let self_closing = inside.ends_with('/');
                let body = inside.strip_suffix('/').unwrap_or(inside).trim_end();
                let (name, attr_str) = match body.find(|c: char| c.is_ascii_whitespace()) {
                    Some(sp) => (&body[..sp], &body[sp..]),
                    None => (body, ""),
                };
                let el = XmlElement {
                    name: name.to_owned(),
                    attrs: parse_attrs(attr_str),
                    children: Vec::new(),
                };
                if self_closing {
                    stack
                        .last_mut()
                        .unwrap()
                        .children
                        .push(XmlNode::Element(el));
                } else {
                    stack.push(el);
                }
            }
        }
    }
    assert_eq!(stack.len(), 1, "unclosed XML elements");
    match stack
        .pop()
        .unwrap()
        .children
        .into_iter()
        .find_map(|n| match n {
            XmlNode::Element(el) => Some(el),
            XmlNode::Text(_) => None,
        }) {
        Some(root) => root,
        None => panic!("empty XML document"),
    }
}

fn find_tag_end(s: &str) -> usize {
    let mut quote = None;
    for (i, b) in s.bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return i,
            None => {}
        }
    }
    panic!("unterminated XML tag");
}

fn resolve_rel(source: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_owned();
    }
    let mut parts: Vec<&str> = source.split('/').collect();
    parts.pop();
    for seg in target.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            _ => parts.push(seg),
        }
    }
    parts.join("/")
}

fn sheet_rels_path(sheet_part: &str) -> String {
    match sheet_part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{sheet_part}.rels"),
    }
}

fn parse_rels(xml: &str, base: &str) -> BTreeMap<String, String> {
    parse_xml(xml)
        .descendants("Relationship")
        .into_iter()
        .map(|rel| {
            let id = rel.attr("Id").unwrap_or_default().to_owned();
            let target = resolve_rel(base, rel.attr("Target").unwrap_or_default());
            (id, target)
        })
        .collect()
}

fn extract_ooxml_text(node: &XmlElement) -> String {
    let mut out = String::new();
    for child in &node.children {
        if let XmlNode::Element(el) = child {
            if el.local() == "t" {
                out.push_str(&el.text());
            } else if el.local() == "r" {
                for sub in el.children("t") {
                    out.push_str(&sub.text());
                }
            }
        }
    }
    out
}

fn parse_shared_strings(xml: &str) -> Vec<String> {
    parse_xml(xml)
        .descendants("si")
        .into_iter()
        .map(|si| extract_ooxml_text(si).replace("x005F_", ""))
        .collect()
}

fn builtin_format(id: u32) -> String {
    match id {
        0 => "General",
        14 => "mm-dd-yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        22 => "m/d/yy h:mm",
        49 => "@",
        _ => return id.to_string(),
    }
    .to_owned()
}

fn parse_styles(xml: &str) -> Vec<String> {
    let doc = parse_xml(xml);
    let mut custom = BTreeMap::new();
    for nf in doc.descendants("numFmt") {
        if let (Some(id), Some(code)) = (nf.attr("numFmtId"), nf.attr("formatCode")) {
            custom.insert(id.parse::<u32>().unwrap(), code.to_owned());
        }
    }
    doc.child("cellXfs")
        .map(|xfs| {
            xfs.children("xf")
                .map(|xf| {
                    let id: u32 = xf.attr("numFmtId").unwrap_or("0").parse().unwrap();
                    custom
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| builtin_format(id))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_cell_coord(coord: &str) -> Option<(usize, usize)> {
    let split = coord.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = coord.split_at(split);
    if letters.is_empty() {
        return None;
    }
    let mut col = 0usize;
    for b in letters.bytes() {
        if !b.is_ascii_alphabetic() {
            return None;
        }
        col = col
            .checked_mul(26)?
            .checked_add((b.to_ascii_uppercase() - b'A') as usize + 1)?;
    }
    let row: usize = digits.parse().ok()?;
    (row >= 1 && col >= 1).then_some((row, col))
}

fn parse_table(xml: &str) -> (String, Table) {
    let doc = parse_xml(xml);
    let name = doc.attr("name").unwrap().to_owned();
    let reference = doc.attr("ref").unwrap().to_owned();
    let columns = doc
        .descendants("tableColumn")
        .into_iter()
        .map(|col| TableColumn {
            calculated_formula: col.child("calculatedColumnFormula").map(XmlElement::text),
        })
        .collect();
    (name, Table { reference, columns })
}

fn parse_worksheet(
    xml: &str,
    shared: &[String],
    styles: &[String],
    sheet_rels: &BTreeMap<String, String>,
    entries: &BTreeMap<String, Vec<u8>>,
) -> Worksheet {
    let doc = parse_xml(xml);
    let protected = doc
        .child("sheetProtection")
        .is_some_and(|p| matches!(p.attr("sheet"), Some("1" | "true")));
    let hidden_cols = doc
        .child("cols")
        .map(|cols| {
            cols.children("col")
                .filter(|c| matches!(c.attr("hidden"), Some("1" | "true")))
                .map(|c| {
                    (
                        c.attr("min").unwrap().parse().unwrap(),
                        c.attr("max").unwrap().parse().unwrap(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let validations = doc
        .child("dataValidations")
        .map(|dvs| {
            dvs.children("dataValidation")
                .map(|dv| {
                    let sqref = dv.attr("sqref").unwrap_or_default().to_owned();
                    let formulas = dv.children("formula1").map(XmlElement::text).collect();
                    (sqref, formulas)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut tables = BTreeMap::new();
    if let Some(parts) = doc.child("tableParts") {
        for part in parts.children("tablePart") {
            let rid = part.attr("id").unwrap();
            let table_path = &sheet_rels[rid];
            let table_xml = std::str::from_utf8(&entries[table_path]).unwrap();
            let (name, table) = parse_table(table_xml);
            tables.insert(name, table);
        }
    }

    let mut cells = BTreeMap::new();
    let (mut row_counter, mut max_row) = (0usize, 0usize);
    if let Some(data) = doc.child("sheetData") {
        for row_el in data.children("row") {
            row_counter = match row_el.attr("r") {
                Some(r) => r.parse().unwrap(),
                None => row_counter + 1,
            };
            let mut col_counter = 0usize;
            for cell_el in row_el.children("c") {
                let (r, c) = match cell_el.attr("r") {
                    Some(coord) => {
                        let (r, c) = parse_cell_coord(coord).unwrap();
                        col_counter = c;
                        (r, c)
                    }
                    None => {
                        col_counter += 1;
                        (row_counter, col_counter)
                    }
                };
                max_row = max_row.max(r);
                let style_idx: usize = cell_el.attr("s").unwrap_or("0").parse().unwrap();
                let number_format = styles
                    .get(style_idx)
                    .cloned()
                    .unwrap_or_else(|| "General".to_owned());
                let formula = cell_el.child("f").map(XmlElement::text);
                let data_type = cell_el.attr("t").unwrap_or("n");
                let kind = parse_cell_kind(data_type, cell_el, shared);
                cells.insert(
                    (r, c),
                    Cell {
                        kind,
                        formula,
                        number_format,
                    },
                );
            }
        }
    }
    Worksheet {
        cells,
        max_row,
        protected,
        hidden_cols,
        validations,
        tables,
    }
}

fn parse_cell_kind(data_type: &str, cell_el: &XmlElement, shared: &[String]) -> CellKind {
    if data_type == "inlineStr" {
        let text = cell_el
            .child("is")
            .map(extract_ooxml_text)
            .unwrap_or_default();
        return if text.is_empty() {
            CellKind::Empty
        } else {
            CellKind::Str(text)
        };
    }
    let Some(raw) = cell_el
        .child("v")
        .map(XmlElement::text)
        .filter(|s| !s.is_empty())
    else {
        return CellKind::Empty;
    };
    match data_type {
        "n" => CellKind::Num(raw),
        "s" => {
            let idx: usize = raw.trim().parse().unwrap();
            CellKind::Str(shared[idx].clone())
        }
        "b" => CellKind::Bool(raw.trim() != "0"),
        "str" | "e" | "d" => CellKind::Str(raw),
        other => panic!("unsupported cell type {other:?}"),
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn decimal_normalization_and_half_even_quantize() {
        assert_eq!(Decimal::parse("850000.00"), Decimal::parse("850000"));
        assert_eq!(Decimal::parse("0.90"), Decimal::parse("0.9"));
        assert_eq!(Decimal::parse("-0.00"), Decimal::parse("0"));
        assert_eq!(Decimal::parse("8.77E-2"), Decimal::parse("0.0877"));
        assert_eq!(
            Decimal::from_excel_num("0.28999999999999998"),
            Decimal::parse("0.29")
        );
        assert_eq!(
            Decimal::from_excel_num("5.3699999999999998E-2"),
            Decimal::parse("0.0537")
        );
        assert_eq!(
            Decimal::parse("0.12345").quantize_4dp(),
            Decimal::parse("0.1234")
        );
        assert_eq!(
            Decimal::parse("0.12355").quantize_4dp(),
            Decimal::parse("0.1236")
        );
        assert_eq!(
            Decimal::parse("0.99999").quantize_4dp(),
            Decimal::parse("1")
        );
    }

    #[test]
    fn csv_and_xml_helpers() {
        let rows = parse_csv("# comment\na,b\n1,\"hello, \"\"world\"\"\"\n", true);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["a"], "1");
        assert_eq!(rows[0]["b"], "hello, \"world\"");
        let doc = parse_xml("<!-- c --><root k='&amp;&#x27;&#39;'><t><![CDATA[a<b]]></t></root>");
        assert_eq!(doc.attr("k"), Some("&''"));
        assert_eq!(doc.child("t").unwrap().text(), "a<b");
        let cell = Cell {
            kind: CellKind::Bool(true),
            formula: None,
            number_format: "General".into(),
        };
        assert_eq!(opt_str(Some(&cell)), Some("True"));
        assert_eq!(as_date(Some(&cell)), None);
        assert_eq!(as_i64(Some(&cell)), None);
        assert_eq!(as_decimal(Some(&cell)), None);
    }
}
