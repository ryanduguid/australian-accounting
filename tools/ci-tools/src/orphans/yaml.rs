// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The block YAML reader the workflows are read with.

use super::*;

/// Parse the block YAML workflows use into mappings, lists and strings, or say
/// which line is outside the grammar.
pub fn load_yaml(text: &str) -> Result<Node, String> {
    // YAML and bash treat only space, tab, LF and CR as whitespace; Python's str
    // methods, which the check was written with, also treat others as whitespace.
    if let Some((index, odd)) = text
        .char_indices()
        .find(|(_, c)| is_space(*c) && !matches!(c, ' ' | '\t' | '\n' | '\r'))
    {
        let line = text[..index].matches('\n').count() + 1;
        return Err(format!(
            "line {line}: {} is whitespace other than space and tab",
            repr(&odd.to_string())
        ));
    }
    let mut reader = Reader {
        lines: splitlines(text).into_iter().map(String::from).collect(),
        pos: 0,
        terminated: text.ends_with(['\n', '\r']),
    };
    match reader.peek() {
        Some((indent, _)) => reader.mapping(indent).map(Node::Map),
        None => Ok(Node::Map(Vec::new())),
    }
}

pub(super) struct Reader {
    lines: Vec<String>,
    pos: usize,
    terminated: bool,
}

pub(super) fn is_item(body: &str) -> bool {
    body == "-" || body.starts_with("- ")
}

pub(super) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

pub(super) fn blank(line: &str) -> bool {
    strip(line).is_empty()
}

impl Reader {
    fn fail(&self, why: &str) -> String {
        format!("line {}: {why}", self.pos + 1)
    }

    /// The next line with content: its indentation and the rest.
    fn peek(&mut self) -> Option<(usize, String)> {
        while let Some(line) = self.lines.get(self.pos) {
            let body = line.trim_start_matches(' ');
            if !body.is_empty() && !body.starts_with('#') {
                return Some((line.len() - body.len(), body.to_owned()));
            }
            self.pos += 1;
        }
        None
    }

    /// A one-line scalar as YAML 1.2 reads it: between single quotes, '' is ';
    /// between double quotes, a backslash starts an escape, which this reader
    /// does not decode.
    fn unquote(&self, scalar: &str) -> Result<String, String> {
        if let Some(inner) = scalar.strip_prefix('\'') {
            return Ok(inner[..inner.len() - 1].replace("''", "'"));
        }
        if let Some(inner) = scalar.strip_prefix('"') {
            if scalar.contains('\\') {
                return Err(self.fail("an escape in a double-quoted scalar"));
            }
            return Ok(inner[..inner.len() - 1].to_owned());
        }
        Ok(scalar.to_owned())
    }

    fn mapping(&mut self, indent: usize) -> Result<Map, String> {
        let mut found = Map::new();
        let head = loop {
            let head = self.peek();
            let Some((at, body)) = &head else { break head };
            if *at != indent || is_item(body) {
                break head;
            }
            let found_key = KEY.captures(body).ok_or_else(|| self.fail("not a key"))?;
            let key = self.unquote(&found_key["key"])?;
            let rest = found_key
                .name("rest")
                .map_or("", |rest| rest.as_str())
                .to_owned();
            self.pos += 1;
            let value = self.value(indent, &rest)?;
            insert(&mut found, key, value);
        };
        if head.is_some_and(|(at, _)| at > indent) {
            return Err(self.fail("unexpected indentation"));
        }
        Ok(found)
    }

    fn sequence(&mut self, indent: usize) -> Result<Vec<Node>, String> {
        let mut found = Vec::new();
        let head = loop {
            let head = self.peek();
            let Some((at, body)) = &head else { break head };
            if *at != indent || !is_item(body) {
                break head;
            }
            let rest = body[1..].trim_start_matches(' ').to_owned();
            if KEY.is_match(&rest) {
                // "- key: value" starts a mapping at the key's column.
                let column = self.lines[self.pos].len() - rest.len();
                self.lines[self.pos] = format!("{}{rest}", " ".repeat(column));
                found.push(Node::Map(self.mapping(column)?));
            } else {
                self.pos += 1;
                found.push(self.value(indent, &rest)?);
            }
        };
        if head.is_some_and(|(at, _)| at > indent) {
            return Err(self.fail("unexpected indentation"));
        }
        Ok(found)
    }

    fn value(&mut self, indent: usize, rest: &str) -> Result<Node, String> {
        if rest.starts_with(['\'', '"']) {
            let quoted = QUOTED
                .captures(rest)
                .ok_or_else(|| self.fail("a quoted scalar over several lines"))?;
            return self.unquote(&quoted[1]).map(Node::Str);
        }
        let comment = [rest.find(" #"), rest.find("\t#")]
            .into_iter()
            .flatten()
            .min();
        let text = rest[..comment.unwrap_or(rest.len())].trim_end_matches(is_space);
        if text.starts_with(['&', '*', '!', '?', '%', '@', '`']) {
            return Err(self.fail("an anchor, alias, tag or reserved indicator"));
        }
        if text.starts_with(['|', '>']) {
            return self.block(indent, text);
        }
        if !text.is_empty() {
            return Ok(Node::Str(text.to_owned()));
        }
        match self.peek() {
            Some((at, body)) if at > indent || (at == indent && is_item(&body)) => {
                if is_item(&body) {
                    self.sequence(at).map(Node::List)
                } else {
                    self.mapping(at).map(Node::Map)
                }
            }
            _ => Ok(Node::Str(String::new())),
        }
    }

    /// A block scalar: the lines indented past `indent`, read by `indicator`.
    fn block(&mut self, indent: usize, indicator: &str) -> Result<Node, String> {
        if !BLOCK_SCALARS.contains(&indicator) {
            return Err(self.fail("a block scalar indicator"));
        }
        let start = self.pos;
        while self
            .lines
            .get(self.pos)
            .is_some_and(|line| blank(line) || indent_of(line) > indent)
        {
            self.pos += 1;
        }
        let body = &self.lines[start..self.pos];
        // Without a line with content, every line is empty.
        let margin = body.iter().find(|line| !blank(line)).map_or_else(
            || body.iter().map(String::len).max().unwrap_or(0),
            |line| indent_of(line),
        );
        let broken = self.pos < self.lines.len() || self.terminated;
        let body: Vec<String> = body
            .iter()
            .map(|line| line.chars().skip(margin).collect())
            .collect();
        Ok(Node::Str(block_scalar(&body, indicator, broken)))
    }
}

/// Python's `"" in " \t"` is true, so an empty line counts as starting blank.
pub(super) fn starts_blank(line: &str) -> bool {
    line.is_empty() || line.starts_with([' ', '\t'])
}

/// A block scalar's value as YAML 1.2 gives it, from its lines without their
/// indentation; broken says whether the last line ends in a line break, as the
/// end of a file may not. Folded (>), the break between 2 lines that start with
/// no space is a space, or dropped when empty lines between them stay as
/// breaks; every other break stays, as in a literal (|) scalar. Then - drops
/// the breaks after the last line with content, + keeps them all and no sign
/// keeps its own, if any.
pub(super) fn block_scalar(body: &[String], indicator: &str, broken: bool) -> String {
    let mut end = body.len();
    while end > 0 && body[end - 1].is_empty() {
        end -= 1;
    }
    let (mut value, mut previous, mut empty) = (String::new(), None::<&str>, 0);
    for line in &body[..end] {
        if line.is_empty() {
            empty += 1;
            continue;
        }
        match previous {
            None => value.push_str(&"\n".repeat(empty)),
            Some(before)
                if indicator.starts_with('>') && !starts_blank(before) && !starts_blank(line) =>
            {
                value.push_str(&if empty > 0 {
                    "\n".repeat(empty)
                } else {
                    " ".into()
                });
            }
            Some(_) => value.push_str(&"\n".repeat(empty + 1)),
        }
        value.push_str(line);
        (previous, empty) = (Some(line.as_str()), 0);
    }
    // The breaks after the last line with content: its own and each empty line's.
    let breaks =
        (body.len() - end + usize::from(previous.is_some())).saturating_sub(usize::from(!broken));
    match &indicator[1..] {
        "+" => value + &"\n".repeat(breaks),
        "" if previous.is_some() && breaks > 0 => value + "\n",
        _ => value,
    }
}

pub(super) fn insert(map: &mut Map, key: String, value: Node) {
    match map.iter_mut().find(|(name, _)| *name == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key, value)),
    }
}

pub(super) fn at<'a>(node: Option<&'a Node>, keys: &[&str]) -> Option<&'a Node> {
    keys.iter().try_fold(node?, |node, key| match node {
        Node::Map(map) => map
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value),
        _ => None,
    })
}

pub(super) fn truthy(node: Option<&Node>) -> bool {
    match node {
        None => false,
        Some(Node::Str(text)) => !text.is_empty(),
        Some(Node::List(items)) => !items.is_empty(),
        Some(Node::Map(map)) => !map.is_empty(),
    }
}

/// Python's str() of a value.
pub(super) fn py_str(node: &Node) -> String {
    match node {
        Node::Str(text) => text.clone(),
        other => repr_node(other),
    }
}

/// Python's repr() of a value.
pub(super) fn repr_node(node: &Node) -> String {
    match node {
        Node::Str(text) => repr(text),
        Node::List(items) => format!(
            "[{}]",
            items.iter().map(repr_node).collect::<Vec<_>>().join(", ")
        ),
        Node::Map(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(key, value)| format!("{}: {}", repr(key), repr_node(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}
