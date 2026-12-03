//! Rendering of a report as JSON or Markdown.

use std::fmt::Write as _;

use crate::analyze::{Kind, Report};
use crate::money::format_money;

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if u32::from(other) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(other));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn money_json(value: Option<i64>) -> String {
    value.map_or_else(|| "null".to_string(), format_money)
}

fn money_md(value: Option<i64>) -> String {
    value.map_or_else(|| "n/a".to_string(), format_money)
}

fn rows(report: &Report, kind: Kind) -> String {
    let mut items = Vec::new();
    for line in report.lines.iter().filter(|l| l.kind == kind) {
        let head = format!(
            "{{\"address\":{},\"type\":{}",
            quote(&line.address),
            quote(&line.rtype)
        );
        let tail = match kind {
            Kind::Changed => format!(
                ",\"before\":{},\"after\":{},\"delta\":{}}}",
                money_json(line.before),
                money_json(line.after),
                format_money(line.delta())
            ),
            Kind::Added => format!(",\"monthly\":{}}}", money_json(line.after)),
            Kind::Removed => format!(",\"monthly\":{}}}", money_json(line.before)),
        };
        items.push(format!("{head}{tail}"));
    }
    items.join(",")
}

/// Renders the report as one JSON line.
pub(crate) fn to_json(report: &Report) -> String {
    let mut top = Vec::new();
    for (address, cost) in &report.top {
        let money = format_money(*cost);
        top.push(format!(
            "{{\"address\":{},\"monthly\":{money}}}",
            quote(address)
        ));
    }
    let mut findings = Vec::new();
    for found in &report.findings {
        findings.push(format!(
            "{{\"rule\":{},\"address\":{},\"message\":{}}}",
            quote(found.rule),
            quote(&found.address),
            quote(&found.message)
        ));
    }
    format!(
        "{{\"delta\":{},\"added\":[{}],\"changed\":[{}],\"removed\":[{}],\"top\":[{}],\"findings\":[{}]}}\n",
        format_money(report.delta),
        rows(report, Kind::Added),
        rows(report, Kind::Changed),
        rows(report, Kind::Removed),
        top.join(","),
        findings.join(",")
    )
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

fn table_md(report: &Report, kind: Kind, out: &mut String) {
    let mut body = String::new();
    for line in report.lines.iter().filter(|l| l.kind == kind) {
        let _ = writeln!(
            body,
            "| {} | {} | {} | {} | {} |",
            cell(&line.address),
            cell(&line.rtype),
            money_md(line.before),
            money_md(line.after),
            format_money(line.delta())
        );
    }
    if body.is_empty() {
        out.push_str("None.\n\n");
        return;
    }
    out.push_str("| Resource | Type | Before | After | Delta |\n");
    out.push_str("|---|---|---|---|---|\n");
    out.push_str(&body);
    out.push('\n');
}

/// Renders the report as Markdown for a pull request comment.
pub(crate) fn to_markdown(report: &Report) -> String {
    let mut out = String::from("# Terraform cost impact\n\n");
    let sign = if report.delta > 0 { "+" } else { "" };
    let total = format_money(report.delta);
    let _ = write!(out, "Monthly delta: **{sign}{total} USD**\n\n");
    for (title, kind) in [
        ("Added", Kind::Added),
        ("Changed", Kind::Changed),
        ("Removed", Kind::Removed),
    ] {
        let _ = write!(out, "## {title}\n\n");
        table_md(report, kind, &mut out);
    }
    out.push_str("## Most expensive\n\n");
    if report.top.is_empty() {
        out.push_str("None.\n\n");
    }
    for (index, (address, cost)) in report.top.iter().enumerate() {
        let money = format_money(*cost);
        let _ = writeln!(out, "{}. {}: {money} USD", index + 1, cell(address));
    }
    out.push_str("\n## Findings\n\n");
    if report.findings.is_empty() {
        out.push_str("None.\n");
    }
    for found in &report.findings {
        let (rule, address) = (found.rule, cell(&found.address));
        let _ = writeln!(out, "- **{rule}** {address}: {}", found.message);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::{Options, analyze};
    use crate::json::parse;
    use crate::prices::PriceTable;

    const PRICES: &str = "[aws_nat_gateway]\nfixed = true\ndefault = 32\n";

    fn build(address: &str) -> Report {
        let text = format!(
            r#"{{"resource_changes":[{{"address":"{address}","type":"aws_nat_gateway","change":{{"actions":["create"],"before":null,"after":{{}}}}}}]}}"#
        );
        let plan = parse(&text).unwrap();
        let table = PriceTable::parse(PRICES).unwrap();
        let budget = None;
        let threshold = 1_000_000;
        analyze(&plan, &table, &Options { budget, threshold }).unwrap()
    }

    #[test]
    fn json_output_is_exact() {
        let out = to_json(&build("n"));
        let expected = r#"{"delta":32.00,"added":[{"address":"n","type":"aws_nat_gateway","monthly":32.00}],"changed":[],"removed":[],"top":[{"address":"n","monthly":32.00}],"findings":[{"rule":"SK080-R03","address":"n","message":"fixed recurring cost added (32.00 USD per month)"}]}"#;
        assert_eq!(out.trim_end(), expected);
        assert!(out.ends_with('\n'));
    }

    #[test]
    fn json_escapes_special_characters() {
        let quoted = to_json(&build(r#"a\"b"#));
        assert!(quoted.contains(r#"a\"b"#));
        let control = to_json(&build(r"a\u0001\n\t\r\\"));
        assert!(control.contains(r"a\u0001\n\t\r\\"));
    }

    #[test]
    fn markdown_has_sections_and_escapes_pipes() {
        let out = to_markdown(&build("a|b"));
        assert!(out.contains("Monthly delta: **+32.00 USD**"));
        assert!(out.contains(r"| a\|b | aws_nat_gateway | 0.00 | 32.00 | 32.00 |"));
        assert!(out.contains("SK080-R03"));
        assert!(out.contains("1. a\\|b: 32.00 USD"));
    }

    #[test]
    fn empty_report_renders_none_markers() {
        let plan = parse("{}").unwrap();
        let table = PriceTable::default();
        let options = Options {
            budget: None,
            threshold: 1,
        };
        let empty = analyze(&plan, &table, &options).unwrap();
        assert!(to_json(&empty).starts_with("{\"delta\":0.00,\"added\":[]"));
        let md = to_markdown(&empty);
        assert!(md.contains("Monthly delta: **0.00 USD**"));
        assert_eq!(md.matches("None.").count(), 5);
    }
}
