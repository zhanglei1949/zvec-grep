//! One character budget across targets. A small target releases its share to the others.
use super::{ExploreRelation, ExploreResult, rows, target};
use std::{fmt::Write, path::Path};
use zg_engine::api::relationships::EXPLORE_CHAR_LIMIT;

const NAVIGATION: usize = 3_000;
pub(super) const OMITTED: &str = "\n[Relationships or matches truncated.]";
const UNAVAILABLE: &str = "\n[Indexed source unavailable.]";

#[derive(Default)]
pub(super) struct Shown<'a> {
    file: Option<&'a Path>,
    start: usize,
    end: usize,
}

impl Shown<'_> {
    pub fn contains(&self, file: &Path, line: Option<usize>) -> bool {
        self.file == Some(file) && line.is_some_and(|n| (self.start..=self.end).contains(&n))
    }
}

pub(super) fn allocate(needs: &[usize], mut budget: usize) -> Vec<usize> {
    let mut order: Vec<_> = (0..needs.len()).collect();
    order.sort_by_key(|&i| needs[i]);
    let mut shares = vec![0; needs.len()];
    for (k, i) in order.into_iter().enumerate() {
        shares[i] = needs[i].min(budget / (needs.len() - k));
        budget -= shares[i];
    }
    shares
}

pub(super) fn source(result: &ExploreResult, limit: usize, clipped: bool) -> (String, Shown<'_>) {
    let Some((symbol, body)) = target(result) else {
        return Default::default();
    };
    let Some(body) = body else {
        return (UNAVAILABLE.into(), Shown::default());
    };
    let start = symbol.start_line;
    let mut shown = Shown {
        file: Some(&symbol.file_path),
        start,
        end: start.saturating_sub(1),
    };
    let mut out = String::new();
    let mut used = 0;
    for (i, line) in body.lines().enumerate() {
        let number = start + i;
        let prefix = format!("\n{number}  ");
        let size = prefix.len() + line.chars().count();
        // Keep space for the continuation record, including 64-bit line numbers.
        let reserve = if clipped { 180 } else { 0 };
        if used + size + reserve <= limit {
            out.push_str(&prefix);
            out.push_str(line);
            used += size;
            shown.end = number;
            continue;
        }
        if i == 0 {
            let notice = format!(
                "\n[Source truncated within line {number}. Read lines {number}-{} to continue.]",
                symbol.end_line
            );
            out.push_str(&prefix);
            out.extend(
                line.chars()
                    .take(limit.saturating_sub(prefix.len() + notice.len())),
            );
            out.push_str(&notice);
        } else {
            write!(out, "\n[Source truncated. Showing lines {start}-{} of {start}-{}. Read lines {number}-{} to continue.]", shown.end, symbol.end_line, symbol.end_line).unwrap();
        }
        break;
    }
    (out, shown)
}

pub(super) fn navigation(rows: &[String], truncated: bool, limit: usize) -> String {
    let mut out = String::new();
    let mut left = limit;
    let truncated = truncated || rows.iter().map(|r| 1 + r.chars().count()).sum::<usize>() > limit;
    for row in rows {
        let cost = 1 + row.chars().count();
        let reserve = if truncated { OMITTED.len() } else { 0 };
        if cost + reserve > left {
            out.push_str(OMITTED);
            return out;
        }
        out.push('\n');
        out.push_str(row);
        left -= cost;
    }
    if truncated {
        out.push_str(OMITTED);
    }
    out
}

pub(super) fn render(
    targets: &[(Option<&str>, &ExploreResult)],
    relation: ExploreRelation,
) -> String {
    let mut headers = Vec::new();
    let mut source_needs = Vec::new();
    let mut nav_needs = Vec::new();
    for (i, (name, result)) in targets.iter().enumerate() {
        let (records, truncated) = rows(result, relation, &[]);
        let mut title = records[0].clone();
        if let Some(name) = name {
            title = if target(result).is_some() {
                format!("[{}] {title}", i + 1)
            } else {
                format!("[{}] {name}: {title}", i + 1)
            };
        }
        // Even pathological path/name lengths must leave room for other targets.
        if title.chars().count() > 800 {
            title = title.chars().take(770).collect();
            title.push_str("… [heading truncated]");
        }
        headers.push(title);
        let need = match target(result) {
            None => 0,
            Some((_, None)) => UNAVAILABLE.len(),
            Some((s, Some(body))) => body
                .lines()
                .enumerate()
                .map(|(i, line)| 3 + (s.start_line + i).to_string().len() + line.chars().count())
                .sum(),
        };
        source_needs.push(need);
        nav_needs.push(
            records
                .iter()
                .skip(1)
                .map(|r| 1 + r.chars().count())
                .sum::<usize>()
                + if truncated { OMITTED.len() } else { 0 },
        );
    }
    let fixed = headers.iter().map(|s| s.chars().count()).sum::<usize>()
        + 2 * targets.len().saturating_sub(1);
    let remaining = EXPLORE_CHAR_LIMIT - fixed;
    let reserve = NAVIGATION.min(nav_needs.iter().sum());
    let shares = allocate(&source_needs, remaining - reserve);
    let (sources, shown): (Vec<_>, Vec<_>) = targets
        .iter()
        .zip(shares)
        .zip(source_needs)
        .map(|(((_, r), limit), need)| source(r, limit, need > limit))
        .unzip();
    let left = remaining - sources.iter().map(|s| s.chars().count()).sum::<usize>();
    let rendered: Vec<_> = targets
        .iter()
        .map(|(_, result)| rows(result, relation, &shown))
        .collect();
    for (need, (records, truncated)) in nav_needs.iter_mut().zip(&rendered) {
        *need = records
            .iter()
            .skip(1)
            .map(|r| 1 + r.chars().count())
            .sum::<usize>()
            + if *truncated { OMITTED.len() } else { 0 };
    }
    let shares = allocate(&nav_needs, left);
    let mut sections = Vec::new();
    for (i, (records, truncated)) in rendered.into_iter().enumerate() {
        let body = &sources[i];
        let nav = navigation(&records[1..], truncated, shares[i]);
        sections.push(format!("{}{body}{nav}", headers[i]));
    }
    let out = sections.join("\n\n");
    debug_assert!(out.chars().count() <= EXPLORE_CHAR_LIMIT);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use zg_engine::api::relationships::{ExploreContext, SymbolDefinition, SymbolRelationships};

    fn found(name: &str, text: &str) -> ExploreResult {
        ExploreResult::Found(
            SymbolRelationships {
                symbol: SymbolDefinition {
                    name: name.into(),
                    file_path: "lib.py".into(),
                    start_line: 5,
                    end_line: 4 + text.lines().count(),
                },
                edges: Vec::new(),
                truncated: false,
            },
            ExploreContext {
                source: Some(text.into()),
                ..Default::default()
            },
        )
    }

    #[test]
    fn fair_shares_redistribute_and_mark_partial_unicode_lines() {
        assert_eq!(allocate(&[500, 4_000, 20_000], 9_000), [500, 4_000, 4_500]);
        let long = found("A", &"函数🧩".repeat(12000));
        let short = found("B", "def b():\r\n    return 7");
        let multiline = found("C", &"    do_work()\n".repeat(5000));
        let text = render(
            &[
                (Some("A"), &long),
                (Some("B"), &short),
                (Some("C"), &multiline),
            ],
            ExploreRelation::Overview,
        );
        assert!(text.chars().count() <= EXPLORE_CHAR_LIMIT);
        assert!(text.contains("truncated within line 5") && text.contains("🧩"));
        assert!(text.contains("5  def b():\n6      return 7"));
        assert!(text.contains("Source truncated. Showing lines 5-"));
        let last = text
            .lines()
            .rev()
            .find_map(|s| s.strip_suffix("      do_work()"))
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(text.contains(&format!("Read lines {}-5004 to continue.", last + 1)));
        assert_eq!(text.matches("No resolved relationships").count(), 3);
    }

    #[test]
    fn navigation_omits_whole_records_and_keeps_a_short_tail() {
        let rows = vec!["first".to_owned(), "next".into()];
        assert_eq!(navigation(&rows, false, 11), "\nfirst\nnext");
        let rows = vec!["first".to_owned(), "x".repeat(200)];
        assert_eq!(navigation(&rows, false, 60), format!("\nfirst{OMITTED}"));
    }
}
