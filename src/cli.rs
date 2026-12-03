//! Command line handling for `iaccost`.

use crate::analyze::{DEFAULT_THRESHOLD, Options, analyze};
use crate::money::parse_money;
use crate::prices::PriceTable;
use crate::{Error, json, report};

const USAGE: &str =
    "usage: iaccost estimate PLAN --prices FILE [--budget N] [--threshold N] [--format json|md]\n";

/// Result of one invocation, ready to print.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Exit code: 0 without findings, 1 with findings, 2 on a usage or input error.
    pub code: u8,
    /// Text for standard output.
    pub stdout: String,
    /// Text for standard error.
    pub stderr: String,
}

#[derive(Clone, Copy)]
enum Format {
    Json,
    Markdown,
}

struct Args {
    plan: String,
    prices: String,
    budget: Option<i64>,
    threshold: i64,
    format: Format,
}

fn usage(message: &str) -> Error {
    Error::Usage(message.to_string())
}

fn unknown_option(flag: &str) -> Error {
    usage(&format!("unknown option {flag}"))
}

fn next_value(it: &mut std::slice::Iter<'_, String>, flag: &str) -> Result<String, Error> {
    match it.next() {
        Some(value) => Ok(value.clone()),
        None => Err(usage(&format!("{flag} needs a value"))),
    }
}

fn money_arg(it: &mut std::slice::Iter<'_, String>, flag: &str) -> Result<i64, Error> {
    let value = next_value(it, flag)?;
    match parse_money(&value) {
        Some(ticks) => Ok(ticks),
        None => Err(usage(&format!("{flag} must be a non-negative decimal"))),
    }
}

fn parse_format(value: &str) -> Result<Format, Error> {
    match value {
        "json" => Ok(Format::Json),
        "md" => Ok(Format::Markdown),
        _ => Err(usage("--format must be json or md")),
    }
}

fn parse_args(args: &[String]) -> Result<Option<Args>, Error> {
    let mut it = args.iter();
    match it.next().map(String::as_str) {
        Some("estimate") => {}
        Some("--help" | "-h") => return Ok(None),
        _ => return Err(usage("expected the estimate command")),
    }
    let mut plan = None;
    let mut prices = None;
    let mut budget = None;
    let mut threshold = DEFAULT_THRESHOLD;
    let mut format = Format::Json;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--help" | "-h" => return Ok(None),
            "--prices" => prices = Some(next_value(&mut it, arg)?),
            "--budget" => budget = Some(money_arg(&mut it, arg)?),
            "--threshold" => threshold = money_arg(&mut it, arg)?,
            "--format" => format = parse_format(&next_value(&mut it, arg)?)?,
            flag if flag.starts_with('-') => return Err(unknown_option(flag)),
            path => {
                if plan.is_some() {
                    return Err(usage("only one plan file is accepted"));
                }
                plan = Some(path.to_string());
            }
        }
    }
    let Some(plan) = plan else {
        return Err(usage("missing plan file"));
    };
    let Some(prices) = prices else {
        return Err(usage("missing --prices FILE"));
    };
    Ok(Some(Args {
        plan,
        prices,
        budget,
        threshold,
        format,
    }))
}

fn execute(
    args: &[String],
    read: &dyn Fn(&str) -> Result<String, Error>,
) -> Result<(u8, String), Error> {
    let Some(parsed) = parse_args(args)? else {
        return Ok((0, USAGE.to_string()));
    };
    let plan = json::parse(&read(&parsed.plan)?)?;
    let table = PriceTable::parse(&read(&parsed.prices)?)?;
    let options = Options {
        budget: parsed.budget,
        threshold: parsed.threshold,
    };
    let result = analyze(&plan, &table, &options)?;
    let text = match parsed.format {
        Format::Json => report::to_json(&result),
        Format::Markdown => report::to_markdown(&result),
    };
    Ok((u8::from(!result.findings.is_empty()), text))
}

/// Runs the CLI on `args` (without the program name), reading files through `read`.
///
/// Never panics on input: every failure becomes exit code 2 with a message on `stderr`.
#[must_use]
pub fn run(args: &[String], read: &dyn Fn(&str) -> Result<String, Error>) -> Outcome {
    match execute(args, read) {
        Ok((code, stdout)) => Outcome {
            code,
            stdout,
            stderr: String::new(),
        },
        Err(error) => Outcome {
            code: 2,
            stdout: String::new(),
            stderr: format!("error[{}]: {error}\n", error.code()),
        },
    }
}

/// Reads a UTF-8 file, never more than the size limit plus one byte.
///
/// # Errors
///
/// Returns [`Error::Io`] when the file cannot be opened or is not valid UTF-8.
pub fn read_file(path: &str) -> Result<String, Error> {
    use std::io::Read;
    let fail = || Error::Io(format!("cannot read {path}"));
    let file = std::fs::File::open(path).map_err(|_| fail())?;
    let mut text = String::new();
    let limit = u64::try_from(json::MAX_BYTES).unwrap_or(u64::MAX);
    file.take(limit.saturating_add(1))
        .read_to_string(&mut text)
        .map_err(|_| fail())?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: &str = r#"{"resource_changes":[{"address":"aws_nat_gateway.main","type":"aws_nat_gateway","change":{"actions":["create"],"before":null,"after":{}}}]}"#;
    const PRICES: &str = "[aws_nat_gateway]\nfixed = true\ndefault = 32.85\n";

    fn reader(path: &str) -> Result<String, Error> {
        match path {
            "plan.json" => Ok(PLAN.to_string()),
            "empty.json" => Ok(r#"{"resource_changes":[]}"#.to_string()),
            "prices.toml" => Ok(PRICES.to_string()),
            "bad.json" => Ok("{".to_string()),
            _ => Err(Error::Io("cannot read".to_string())),
        }
    }

    fn go(line: &str) -> Outcome {
        let args: Vec<String> = line.split_whitespace().map(String::from).collect();
        run(&args, &reader)
    }

    #[test]
    fn findings_exit_one_in_json() {
        let out = go("estimate plan.json --prices prices.toml --format json");
        assert_eq!(out.code, 1);
        assert!(out.stdout.contains("SK080-R03"));
        assert_eq!(out.stderr, "");
    }

    #[test]
    fn markdown_format_works() {
        let out = go("estimate plan.json --prices prices.toml --format md");
        assert_eq!(out.code, 1);
        assert!(out.stdout.starts_with("# Terraform cost impact"));
    }

    #[test]
    fn no_findings_exit_zero() {
        let out = go("estimate empty.json --prices prices.toml");
        assert_eq!(out.code, 0);
        assert!(out.stdout.contains("\"delta\":0.00"));
    }

    #[test]
    fn budget_and_threshold_flags_apply() {
        let over = go("estimate plan.json --prices prices.toml --budget 10");
        assert!(over.stdout.contains("SK080-R01"));
        let within = go("estimate plan.json --prices prices.toml --budget 100");
        assert!(!within.stdout.contains("SK080-R01"));
        let high = go("estimate plan.json --prices prices.toml --threshold 30");
        assert!(high.stdout.contains("SK080-R02"));
        let low = go("estimate plan.json --prices prices.toml --threshold 40");
        assert!(!low.stdout.contains("SK080-R02"));
    }

    #[test]
    fn help_prints_usage() {
        for line in ["--help", "estimate --help", "estimate plan.json -h"] {
            let out = go(line);
            assert_eq!(out.code, 0, "case {line:?}");
            assert!(out.stdout.starts_with("usage: iaccost"));
        }
    }

    #[test]
    fn errors_exit_two() {
        let cases = [
            "",
            "estimate",
            "estimate plan.json",
            "bogus",
            "estimate plan.json --prices",
            "estimate plan.json --prices prices.toml --format xml",
            "estimate plan.json --prices prices.toml --budget abc",
            "estimate plan.json --prices prices.toml --nope",
            "estimate plan.json other.json --prices prices.toml",
            "estimate --prices prices.toml",
            "estimate missing.json --prices prices.toml",
            "estimate bad.json --prices prices.toml",
            "estimate plan.json --prices missing.toml",
        ];
        for line in cases {
            let out = go(line);
            assert_eq!(out.code, 2, "case {line:?}");
            assert!(out.stderr.starts_with("error["), "case {line:?}");
            assert_eq!(out.stdout, "");
        }
    }

    #[test]
    fn repeated_runs_are_identical() {
        let line = "estimate plan.json --prices prices.toml --format md";
        assert_eq!(go(line), go(line));
    }

    #[test]
    fn read_file_reports_io_errors() {
        assert!(matches!(read_file("no/such/file"), Err(Error::Io(_))));
        assert!(matches!(read_file("src"), Err(Error::Io(_))));
        let text = read_file("README.md").unwrap();
        assert!(text.contains("## Install"));
    }
}
