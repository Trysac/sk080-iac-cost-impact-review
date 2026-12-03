//! Cost analysis of a Terraform plan and the SK080 rules.

use crate::Error;
use crate::json::Value;
use crate::money::format_money;
use crate::prices::PriceTable;

/// Default threshold of rule SK080-R02: 100 USD per month, in ticks.
pub(crate) const DEFAULT_THRESHOLD: i64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Added,
    Changed,
    Removed,
}

#[derive(Debug)]
pub(crate) struct Line {
    pub address: String,
    pub rtype: String,
    pub kind: Kind,
    pub before: Option<i64>,
    pub after: Option<i64>,
}

impl Line {
    fn priced(&self) -> bool {
        self.before.is_some() && self.after.is_some()
    }

    pub(crate) fn delta(&self) -> i64 {
        match (self.before, self.after) {
            (Some(before), Some(after)) => after.saturating_sub(before),
            _ => 0,
        }
    }
}

pub(crate) struct Finding {
    pub rule: &'static str,
    pub address: String,
    pub message: String,
}

pub(crate) struct Report {
    pub lines: Vec<Line>,
    pub delta: i64,
    pub top: Vec<(String, i64)>,
    pub findings: Vec<Finding>,
}

pub(crate) struct Options {
    pub budget: Option<i64>,
    pub threshold: i64,
}

fn plan_error(message: &str) -> Error {
    Error::Plan(message.to_string())
}

fn usd(value: Option<i64>) -> String {
    value.map_or_else(|| "n/a".to_string(), format_money)
}

fn text_field(item: &Value, key: &str) -> Result<String, Error> {
    match item.get(key).and_then(Value::as_str) {
        Some(text) => Ok(text.to_string()),
        None => Err(plan_error(&format!("resource change lacks string {key}"))),
    }
}

fn attrs<'a>(change: &'a Value, key: &str) -> Option<&'a Value> {
    change.get(key).filter(|v| !matches!(v, Value::Null))
}

fn line_for(item: &Value, table: &PriceTable) -> Result<Option<Line>, Error> {
    let address = text_field(item, "address")?;
    let rtype = text_field(item, "type")?;
    let Some(change) = item.get("change") else {
        return Err(plan_error("resource change lacks change"));
    };
    let Some(Value::Arr(actions)) = change.get("actions") else {
        return Err(plan_error("change lacks an actions array"));
    };
    let has = |name: &str| actions.iter().any(|a| a.as_str() == Some(name));
    let kind = match (has("create"), has("delete"), has("update")) {
        (true, false, _) => Kind::Added,
        (false, true, _) => Kind::Removed,
        (true, true, _) | (false, false, true) => Kind::Changed,
        (false, false, false) => return Ok(None),
    };
    let before = match kind {
        Kind::Added => Some(0),
        _ => table.unit_cost(&rtype, attrs(change, "before")),
    };
    let after = match kind {
        Kind::Removed => Some(0),
        _ => table.unit_cost(&rtype, attrs(change, "after")),
    };
    Ok(Some(Line {
        address,
        rtype,
        kind,
        before,
        after,
    }))
}

fn finding(rule: &'static str, address: &str, message: String) -> Finding {
    Finding {
        rule,
        address: address.to_string(),
        message,
    }
}

fn added_findings(line: &Line, table: &PriceTable, opts: &Options, out: &mut Vec<Finding>) {
    let cost = usd(line.after);
    if table.is_fixed(&line.rtype) {
        let text = format!("fixed recurring cost added ({cost} USD per month)");
        out.push(finding("SK080-R03", &line.address, text));
    }
    if line.after.is_some_and(|c| c >= opts.threshold) {
        let limit = format_money(opts.threshold);
        let text = format!("new resource costs {cost} USD per month (threshold {limit})");
        out.push(finding("SK080-R02", &line.address, text));
    }
}

fn changed_findings(line: &Line, out: &mut Vec<Finding>) {
    let (Some(before), Some(after)) = (line.before, line.after) else {
        return;
    };
    if after <= before {
        return;
    }
    let (old, new) = (format_money(before), format_money(after));
    let text = format!("monthly cost rises from {old} to {new} USD");
    out.push(finding("SK080-R05", &line.address, text));
}

fn find_rules(lines: &[Line], delta: i64, table: &PriceTable, opts: &Options) -> Vec<Finding> {
    let mut found = Vec::new();
    for line in lines {
        if !line.priced() {
            let text = "no price for this resource type or size; estimate incomplete";
            found.push(finding("SK080-R04", &line.address, text.to_string()));
        }
        match line.kind {
            Kind::Added => added_findings(line, table, opts, &mut found),
            Kind::Changed => changed_findings(line, &mut found),
            Kind::Removed => {}
        }
    }
    let over = opts.budget.filter(|budget| delta > *budget);
    if let Some(budget) = over {
        let (total, limit) = (format_money(delta), format_money(budget));
        let text = format!("monthly delta {total} USD exceeds the budget of {limit} USD");
        found.push(finding("SK080-R01", "(plan)", text));
    }
    found.sort_by(|a, b| {
        let order = a.rule.cmp(b.rule);
        order.then_with(|| a.address.cmp(&b.address))
    });
    found
}

/// Analyses the `resource_changes` of a plan against a price table.
pub(crate) fn analyze(plan: &Value, table: &PriceTable, opts: &Options) -> Result<Report, Error> {
    if !matches!(plan, Value::Obj(_)) {
        return Err(plan_error("plan must be a JSON object"));
    }
    let changes: &[Value] = match plan.get("resource_changes") {
        None | Some(Value::Null) => &[],
        Some(Value::Arr(items)) => items,
        Some(_) => return Err(plan_error("resource_changes must be an array")),
    };
    let mut lines = Vec::new();
    for item in changes {
        if let Some(line) = line_for(item, table)? {
            lines.push(line);
        }
    }
    lines.sort_by(|a, b| a.address.cmp(&b.address));
    let delta = lines.iter().map(Line::delta).fold(0, i64::saturating_add);
    let findings = find_rules(&lines, delta, table, opts);
    let mut top: Vec<(String, i64)> = Vec::new();
    for line in &lines {
        if let Some(cost) = line.after.filter(|c| *c > 0 && line.kind != Kind::Removed) {
            top.push((line.address.clone(), cost));
        }
    }
    top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top.truncate(5);
    Ok(Report {
        lines,
        delta,
        top,
        findings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;

    const PRICES: &str = r#"[aws_instance]
"t3.micro" = 10
"t3.large" = 60.5
[aws_nat_gateway]
fixed = true
default = 32
[aws_ebs_volume]
per_unit = 0.1
"#;
    const LARGE: &str = r#"{"instance_type":"t3.large"}"#;
    const MICRO: &str = r#"{"instance_type":"t3.micro"}"#;
    const LIMIT: i64 = 1_000_000;

    fn change(address: &str, rtype: &str, actions: &str, before: &str, after: &str) -> String {
        format!(
            r#"{{"address":"{address}","type":"{rtype}","change":{{"actions":{actions},"before":{before},"after":{after}}}}}"#
        )
    }

    fn create(address: &str, rtype: &str, after: &str) -> String {
        change(address, rtype, r#"["create"]"#, "null", after)
    }

    fn delete(address: &str, rtype: &str, before: &str) -> String {
        change(address, rtype, r#"["delete"]"#, before, "null")
    }

    fn update(address: &str, rtype: &str, before: &str, after: &str) -> String {
        change(address, rtype, r#"["update"]"#, before, after)
    }

    fn options(budget: Option<i64>, threshold: i64) -> Options {
        Options { budget, threshold }
    }

    fn report(changes: &[String], budget: Option<i64>, threshold: i64) -> Report {
        let text = format!(r#"{{"resource_changes":[{}]}}"#, changes.join(","));
        let plan = parse(&text).unwrap();
        let table = PriceTable::parse(PRICES).unwrap();
        analyze(&plan, &table, &options(budget, threshold)).unwrap()
    }

    fn names(found: &Report) -> Vec<&'static str> {
        found.findings.iter().map(|f| f.rule).collect()
    }

    #[test]
    fn added_instance_has_positive_delta() {
        let add = create("aws_instance.a", "aws_instance", LARGE);
        let found = report(&[add], None, LIMIT);
        assert_eq!(found.delta, 605_000);
        assert!(found.findings.is_empty());
        assert_eq!(found.lines[0].kind, Kind::Added);
    }

    #[test]
    fn removed_instance_has_negative_delta() {
        let gone = delete("aws_instance.a", "aws_instance", LARGE);
        let found = report(&[gone], None, LIMIT);
        assert_eq!(found.delta, -605_000);
        assert!(found.findings.is_empty());
        assert_eq!(found.lines[0].kind, Kind::Removed);
    }

    #[test]
    fn r01_budget_positive_and_negative() {
        let add = create("aws_instance.a", "aws_instance", LARGE);
        let over = report(std::slice::from_ref(&add), Some(100_000), LIMIT);
        assert_eq!(names(&over), ["SK080-R01"]);
        assert_eq!(over.findings[0].address, "(plan)");
        let within = report(&[add], Some(605_000), LIMIT);
        assert_eq!(names(&within).len(), 0);
    }

    #[test]
    fn r02_high_cost_positive_and_negative() {
        let add = create("aws_instance.a", "aws_instance", LARGE);
        let high = report(std::slice::from_ref(&add), None, 600_000);
        assert_eq!(names(&high), ["SK080-R02"]);
        let low = report(&[add], None, 700_000);
        assert_eq!(names(&low).len(), 0);
    }

    #[test]
    fn r03_fixed_cost_positive_and_negative() {
        let nat = create("aws_nat_gateway.n", "aws_nat_gateway", "{}");
        let found = report(&[nat], None, LIMIT);
        assert_eq!(names(&found), ["SK080-R03"]);
        assert_eq!(found.delta, 320_000);
        let gone = delete("aws_nat_gateway.n", "aws_nat_gateway", "{}");
        assert_eq!(names(&report(&[gone], None, LIMIT)).len(), 0);
    }

    #[test]
    fn r04_unpriced_positive_and_negative() {
        let odd = create("x.y", "aws_mystery", "{}");
        let found = report(&[odd], None, LIMIT);
        assert_eq!(names(&found), ["SK080-R04"]);
        assert_eq!(found.delta, 0);
        let huge = create(
            "aws_instance.b",
            "aws_instance",
            r#"{"instance_type":"m5.huge"}"#,
        );
        assert_eq!(names(&report(&[huge], None, LIMIT)), ["SK080-R04"]);
        let known = create("aws_instance.c", "aws_instance", MICRO);
        assert_eq!(names(&report(&[known], None, LIMIT)).len(), 0);
        let gone = delete("x.z", "aws_mystery", "{}");
        assert_eq!(names(&report(&[gone], None, LIMIT)), ["SK080-R04"]);
    }

    #[test]
    fn r05_size_increase_positive_and_negative() {
        let up = update("aws_instance.a", "aws_instance", MICRO, LARGE);
        let found = report(&[up], None, LIMIT);
        assert_eq!(names(&found), ["SK080-R05"]);
        assert_eq!(found.delta, 505_000);
        assert_eq!(found.lines[0].kind, Kind::Changed);
        let down = update("aws_instance.a", "aws_instance", LARGE, MICRO);
        let smaller = report(&[down], None, LIMIT);
        assert_eq!(names(&smaller).len(), 0);
        assert_eq!(smaller.delta, -505_000);
        let disk = update(
            "aws_ebs_volume.d",
            "aws_ebs_volume",
            r#"{"size":100}"#,
            r#"{"size":200}"#,
        );
        let grown = report(&[disk], None, LIMIT);
        assert_eq!(names(&grown), ["SK080-R05"]);
        assert_eq!(grown.delta, 100_000);
    }

    #[test]
    fn replace_counts_as_changed_and_noop_is_skipped() {
        let actions = r#"["delete","create"]"#;
        let swap = change("aws_instance.a", "aws_instance", actions, MICRO, LARGE);
        let found = report(&[swap], None, LIMIT);
        assert_eq!(found.lines[0].kind, Kind::Changed);
        assert_eq!(found.delta, 505_000);
        let idle = change(
            "aws_instance.a",
            "aws_instance",
            r#"["no-op"]"#,
            MICRO,
            MICRO,
        );
        assert!(report(&[idle], None, LIMIT).lines.is_empty());
        let plan = parse("{}").unwrap();
        let table = PriceTable::default();
        let empty = analyze(&plan, &table, &options(None, LIMIT)).unwrap();
        assert!(empty.lines.is_empty());
        assert!(empty.findings.is_empty());
    }

    #[test]
    fn top_lists_the_most_expensive_first() {
        let first = create("aws_instance.a", "aws_instance", MICRO);
        let second = create("aws_instance.b", "aws_instance", LARGE);
        let found = report(&[first, second], None, LIMIT);
        assert_eq!(found.top[0], ("aws_instance.b".to_string(), 605_000));
        assert_eq!(found.top[1].0, "aws_instance.a");
    }

    #[test]
    fn malformed_plans_are_rejected() {
        let cases = [
            "[]",
            r#"{"resource_changes":"x"}"#,
            r#"{"resource_changes":[{"type":"t","change":{"actions":[]}}]}"#,
            r#"{"resource_changes":[{"address":"a","type":"t"}]}"#,
            r#"{"resource_changes":[{"address":"a","type":"t","change":{}}]}"#,
        ];
        for text in cases {
            let plan = parse(text).unwrap();
            let table = PriceTable::default();
            let result = analyze(&plan, &table, &options(None, LIMIT));
            assert!(matches!(result, Err(Error::Plan(_))), "case {text:?}");
        }
    }
}
