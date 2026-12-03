//! The `iaccost` command line tool: a thin wrapper over the library.

use std::process::ExitCode;

use iac_cost_impact_review::{read_file, run};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let outcome = run(&args, &read_file);
    print!("{}", outcome.stdout);
    eprint!("{}", outcome.stderr);
    ExitCode::from(outcome.code)
}
