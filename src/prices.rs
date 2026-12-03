//! The local price table: a small TOML subset with one section per resource type.

use std::collections::BTreeMap;

use crate::Error;
use crate::json::Value;
use crate::money::parse_money;

const MAX_BYTES: usize = 1_000_000;
const SIZE_KEYS: [&str; 5] = [
    "instance_type",
    "instance_class",
    "node_type",
    "machine_type",
    "sku",
];

#[derive(Debug, Default)]
struct Section {
    fixed: bool,
    per_unit: Option<i64>,
    default: Option<i64>,
    tiers: BTreeMap<String, i64>,
}

/// Monthly prices per resource type and size, in ticks.
#[derive(Debug, Default)]
pub(crate) struct PriceTable {
    sections: BTreeMap<String, Section>,
}

fn bad(line: usize, message: &str) -> Error {
    Error::Prices(format!("line {line}: {message}"))
}

fn unquote(text: &str) -> &str {
    let inner = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
    inner.unwrap_or(text)
}

fn set_key(section: &mut Section, key: &str, value: &str, at: usize) -> Result<(), Error> {
    if key == "fixed" {
        section.fixed = match value {
            "true" => true,
            "false" => false,
            _ => return Err(bad(at, "fixed must be true or false")),
        };
        return Ok(());
    }
    let Some(price) = parse_money(value) else {
        return Err(bad(at, "price must be a non-negative decimal"));
    };
    match key {
        "per_unit" => section.per_unit = Some(price),
        "default" => section.default = Some(price),
        _ => {
            section.tiers.insert(key.to_string(), price);
        }
    }
    Ok(())
}

impl PriceTable {
    /// Parses the table text; see docs/usage.md for the format.
    pub(crate) fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > MAX_BYTES {
            return Err(Error::TooLarge);
        }
        let mut table = Self::default();
        let mut current = String::new();
        for (index, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let at = index + 1;
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                let name = name.trim();
                if name.is_empty() {
                    return Err(bad(at, "empty section name"));
                }
                current = String::from(name);
                table.sections.entry(current.clone()).or_default();
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(bad(at, "expected key = value"));
            };
            if current.is_empty() {
                return Err(bad(at, "key outside a section"));
            }
            let section = table.sections.entry(current.clone()).or_default();
            set_key(section, unquote(key.trim()), value.trim(), at)?;
        }
        Ok(table)
    }

    /// Monthly cost of one resource, or `None` when the table has no price for it.
    pub(crate) fn unit_cost(&self, rtype: &str, attrs: Option<&Value>) -> Option<i64> {
        let section = self.sections.get(rtype)?;
        let size = attrs.and_then(|a| a.get("size"));
        if let (Some(per_unit), Some(Value::Int(count))) = (section.per_unit, size) {
            return Some(per_unit.saturating_mul((*count).max(0)));
        }
        for key in SIZE_KEYS {
            let name = attrs.and_then(|a| a.get(key)).and_then(Value::as_str);
            if let Some(price) = name.and_then(|n| section.tiers.get(n)) {
                return Some(*price);
            }
        }
        section.default
    }

    /// Whether the resource type carries a fixed recurring cost.
    pub(crate) fn is_fixed(&self, rtype: &str) -> bool {
        self.sections.get(rtype).is_some_and(|s| s.fixed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse;

    const TABLE: &str = r#"# comment
[aws_instance]
"t3.micro" = 10   # inline comment
"t3.large" = 60.5
[aws_nat_gateway]
fixed = true
default = 32
[aws_ebs_volume]
per_unit = 0.1
default = 5
"#;

    #[test]
    fn looks_up_tiers_defaults_and_units() {
        let table = PriceTable::parse(TABLE).unwrap();
        let large = parse(r#"{"instance_type":"t3.large"}"#).unwrap();
        assert_eq!(table.unit_cost("aws_instance", Some(&large)), Some(605_000));
        let huge = parse(r#"{"instance_type":"m5.huge"}"#).unwrap();
        assert_eq!(table.unit_cost("aws_instance", Some(&huge)), None);
        assert_eq!(table.unit_cost("aws_instance", None), None);
        assert_eq!(table.unit_cost("aws_nat_gateway", None), Some(320_000));
        let disk = parse(r#"{"size":100}"#).unwrap();
        assert_eq!(
            table.unit_cost("aws_ebs_volume", Some(&disk)),
            Some(100_000)
        );
        assert_eq!(table.unit_cost("aws_ebs_volume", None), Some(50_000));
        assert_eq!(table.unit_cost("aws_unknown", None), None);
        assert!(table.is_fixed("aws_nat_gateway"));
        assert!(!table.is_fixed("aws_instance"));
        assert!(!table.is_fixed("aws_unknown"));
    }

    #[test]
    fn rejects_bad_tables() {
        let cases = [
            "[]\n",
            "a = 1\n",
            "[x]\nnot a pair\n",
            "[x]\nfixed = maybe\n",
            "[x]\ndefault = abc\n",
            "[x]\ndefault = -3\n",
        ];
        for text in cases {
            let result = PriceTable::parse(text);
            assert!(matches!(result, Err(Error::Prices(_))), "case {text:?}");
        }
        let huge = "#".repeat(MAX_BYTES + 1);
        assert!(matches!(PriceTable::parse(&huge), Err(Error::TooLarge)));
    }

    #[test]
    fn fixed_false_is_accepted() {
        let table = PriceTable::parse("[x]\nfixed = false\n").unwrap();
        assert!(!table.is_fixed("x"));
    }
}
