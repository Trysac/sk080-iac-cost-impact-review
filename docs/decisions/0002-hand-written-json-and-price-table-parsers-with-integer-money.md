# Hand-written JSON and price-table parsers with integer money

Status: accepted (generated, pending human review)

## Context

The `iaccost` CLI must parse Terraform plan JSON and a local price table, offline and deterministically. No third-party dependencies are allowed, and clippy pedantic with `-D warnings` forbids lossy float casts.

## Decision

Implement a small JSON parser (size limit 8 MiB, depth limit 64) and a TOML-subset price parser in the crate itself. Keep all money as integer ticks of 0.0001 USD, parsed from decimal text and formatted with half-up rounding to cents. The binary lives in `src/bin/iaccost.rs` and only wraps the library `run` function, which takes a file-reading closure so tests inject I/O.

## Consequences

Output is byte-identical across runs, with no float rounding drift and no dependencies. The parsers support only the subset the tool needs: booleans and fractional numbers are not retained, and price decimals beyond four places are truncated. Larger inputs are rejected with typed errors.
