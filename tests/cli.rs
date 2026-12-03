//! End-to-end tests of the `iaccost` binary against the fixtures in tests/fixtures.

use std::process::Command;

const FIX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");

fn exec(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_iaccost"))
        .args(args)
        .output()
        .expect("the binary runs");
    (
        output.status.code().expect("exit code"),
        String::from_utf8(output.stdout).expect("utf-8"),
        String::from_utf8(output.stderr).expect("utf-8"),
    )
}

fn estimate(plan: &str, extra: &[&str]) -> (i32, String, String) {
    let plan_path = format!("{FIX}{plan}");
    let prices_path = format!("{FIX}prices.toml");
    let mut args = vec![
        "estimate",
        plan_path.as_str(),
        "--prices",
        prices_path.as_str(),
    ];
    args.extend_from_slice(extra);
    exec(&args)
}

fn root(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).expect("file")
}

#[test]
fn documents_have_the_required_sections() {
    let readme = root("README.md");
    assert!(readme.lines().count() <= 70);
    for heading in ["## Install", "## Usage", "## Exit codes"] {
        assert!(readme.contains(heading), "{heading}");
    }
    assert_ne!(root("docs/usage.md"), "");
    assert_ne!(root("docs/rules.md"), "");
    let skill = root("skill/iac-cost-impact-review/SKILL.md");
    assert!(skill.contains("Use when"));
}

#[test]
fn private_pack_paths_are_not_published_in_the_readme() {
    // Only names are used here; the private pack is never read.
    let private = [
        "pro/iac-cost-impact-review/",
        "templates/report.md",
        "pro/listing.md",
    ];
    let readme = root("README.md");
    for name in private {
        assert!(!readme.contains(name), "{name}");
    }
}

#[test]
fn nat_gateway_plan_reports_r03_and_exits_one() {
    let (code, out, err) = estimate("plan_nat.json", &["--format", "json"]);
    assert_eq!(code, 1);
    assert!(out.starts_with("{\"delta\":93.59,"));
    assert!(out.contains("SK080-R03"));
    assert_eq!(err, "");
}

#[test]
fn output_is_byte_identical_across_runs() {
    let first = estimate("plan_nat.json", &["--format", "md"]);
    let second = estimate("plan_nat.json", &["--format", "md"]);
    assert_eq!(first, second);
    assert!(first.1.contains("Monthly delta: **+93.59 USD**"));
}

#[test]
fn removal_gives_negative_delta_and_exit_zero() {
    let (code, out, _) = estimate("plan_remove.json", &[]);
    assert_eq!(code, 0);
    assert!(out.starts_with("{\"delta\":-7.59,"));
}

#[test]
fn empty_plan_exits_zero() {
    let (code, out, _) = estimate("plan_empty.json", &[]);
    assert_eq!(code, 0);
    assert!(out.starts_with("{\"delta\":0.00,"));
}

#[test]
fn budget_and_threshold_raise_r01_and_r02() {
    let (code, out, _) = estimate("plan_nat.json", &["--budget", "50"]);
    assert_eq!(code, 1);
    assert!(out.contains("SK080-R01"));
    let (_, out, _) = estimate("plan_nat.json", &["--threshold", "50"]);
    assert!(out.contains("SK080-R02"));
}

#[test]
fn usage_and_input_errors_exit_two() {
    let (code, out, err) = exec(&["estimate"]);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(err.contains("error[usage]"));
    let (code, _, err) = exec(&["estimate", "missing.json", "--prices", "missing.toml"]);
    assert_eq!(code, 2);
    assert!(err.contains("error[io]"));
}
