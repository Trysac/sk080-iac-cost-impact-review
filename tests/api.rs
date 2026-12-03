//! Tests of the public API, from outside the crate.

use proptest::prelude::*;

// Its own import group: rustfmt sorts imports within a group, and the crate name varies per repository.
use iac_cost_impact_review::{Error, Outcome, run};

const PRICES: &str = "[aws_instance]\n\"t3.micro\" = 10\n\"t3.large\" = 60.5\n[aws_nat_gateway]\nfixed = true\ndefault = 32\n";
const LARGE: &str = r#"{"instance_type":"t3.large"}"#;
const MICRO: &str = r#"{"instance_type":"t3.micro"}"#;

fn change(address: &str, rtype: &str, actions: &str, before: &str, after: &str) -> String {
    format!(
        r#"{{"address":"{address}","type":"{rtype}","change":{{"actions":{actions},"before":{before},"after":{after}}}}}"#
    )
}

fn estimate(changes: &[String], extra: &str) -> Outcome {
    let plan = format!(r#"{{"resource_changes":[{}]}}"#, changes.join(","));
    let line = format!("estimate plan.json --prices prices.toml {extra}");
    let args: Vec<String> = line.split_whitespace().map(String::from).collect();
    let reader = |path: &str| match path {
        "plan.json" => Ok(plan.clone()),
        "prices.toml" => Ok(PRICES.to_string()),
        _ => Err(Error::Io("cannot read".to_string())),
    };
    run(&args, &reader)
}

fn has(out: &Outcome, rule: &str) -> bool {
    out.stdout.contains(&format!("\"rule\":\"{rule}\""))
}

#[test]
fn new_instance_gives_positive_delta_and_removal_negative() {
    let add = change(
        "aws_instance.a",
        "aws_instance",
        r#"["create"]"#,
        "null",
        LARGE,
    );
    let out = estimate(&[add], "--format json");
    assert_eq!(out.code, 0);
    assert!(out.stdout.starts_with("{\"delta\":60.50,"));
    let gone = change(
        "aws_instance.a",
        "aws_instance",
        r#"["delete"]"#,
        LARGE,
        "null",
    );
    let out = estimate(&[gone], "--format json");
    assert!(out.stdout.starts_with("{\"delta\":-60.50,"));
}

#[test]
fn every_rule_has_a_positive_and_a_negative_case() {
    let add = change(
        "aws_instance.a",
        "aws_instance",
        r#"["create"]"#,
        "null",
        LARGE,
    );
    let nat = change(
        "aws_nat_gateway.n",
        "aws_nat_gateway",
        r#"["create"]"#,
        "null",
        "{}",
    );
    let odd = change("x.y", "aws_mystery", r#"["create"]"#, "null", "{}");
    let up = change(
        "aws_instance.u",
        "aws_instance",
        r#"["update"]"#,
        MICRO,
        LARGE,
    );
    let down = change(
        "aws_instance.u",
        "aws_instance",
        r#"["update"]"#,
        LARGE,
        MICRO,
    );

    let one = std::slice::from_ref(&add);
    assert!(has(&estimate(one, "--budget 10"), "SK080-R01"));
    assert!(!has(&estimate(one, "--budget 100"), "SK080-R01"));
    assert!(has(&estimate(one, "--threshold 50"), "SK080-R02"));
    assert!(!has(&estimate(one, "--threshold 70"), "SK080-R02"));
    assert!(has(&estimate(&[nat], ""), "SK080-R03"));
    assert!(!has(&estimate(&[add], ""), "SK080-R03"));
    assert!(has(&estimate(&[odd], ""), "SK080-R04"));
    assert!(has(&estimate(&[up], ""), "SK080-R05"));
    let out = estimate(&[down], "");
    assert!(!has(&out, "SK080-R05"));
    assert_eq!(out.code, 0);
}

#[test]
fn exit_codes_are_zero_one_and_two() {
    assert_eq!(estimate(&[], "--format md").code, 0);
    let odd = change("x.y", "aws_mystery", r#"["create"]"#, "null", "{}");
    assert_eq!(estimate(&[odd], "--format md").code, 1);
    assert_eq!(estimate(&[], "--format xml").code, 2);
}

proptest! {
    #[test]
    fn repeated_runs_are_identical(budget in 0u32..1_000_000, name in "[a-z_]{1,12}") {
        let item = change("r.a", &name, r#"["create"]"#, "null", "{}");
        let extra = format!("--budget {budget}");
        let one = estimate(std::slice::from_ref(&item), &extra);
        let two = estimate(&[item], &extra);
        prop_assert_eq!(&one, &two);
        prop_assert!(one.code <= 1);
    }
}
