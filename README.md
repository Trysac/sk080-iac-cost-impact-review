# trysac-iac-cost-impact-review

Estimate the monthly cost impact of a Terraform plan JSON (`terraform show -json`) using a
local price table: added, changed and removed resources, plus the costliest items. The `iaccost`
command is deterministic and offline: no network, no environment reads, and it never runs the
analysed code. Output is JSON or Markdown and never prints attribute values.

## Install

```sh
cargo install --path .
```

This installs the `iaccost` binary. The library crate is `iac_cost_impact_review`.

## Usage

```text
iaccost estimate PLAN --prices FILE [--budget N] [--threshold N] [--format json|md]
```

The price table is a small local file; see `docs/usage.md`. Example run on the sample fixtures:

```sh
iaccost estimate tests/fixtures/plan_nat.json --prices tests/fixtures/prices.toml
```

Output (one JSON line, shown wrapped here):

```text
{"delta":93.59,"added":[{"address":"aws_instance.web","type":"aws_instance","monthly":60.74},
{"address":"aws_nat_gateway.main","type":"aws_nat_gateway","monthly":32.85}],"changed":[],
"removed":[],"top":[{"address":"aws_instance.web","monthly":60.74},
{"address":"aws_nat_gateway.main","monthly":32.85}],"findings":[{"rule":"SK080-R03",
"address":"aws_nat_gateway.main","message":"fixed recurring cost added (32.85 USD per month)"}]}
```

Use `--format md` for a Markdown report suitable for a pull request comment.

Rules (details in `docs/rules.md`):

- `SK080-R01`: the monthly delta exceeds `--budget`.
- `SK080-R02`: a new resource costs at least `--threshold` per month (default 100).
- `SK080-R03`: a resource with a fixed recurring cost, such as a NAT gateway, is added.
- `SK080-R04`: a resource has no price in the table, so the estimate is incomplete.
- `SK080-R05`: an instance or disk size increase.

## Exit codes

- `0`: no findings.
- `1`: at least one finding.
- `2`: usage error or unreadable input.

See `docs/usage.md` and `docs/rules.md`. The `skill/` folder holds a lite agent skill that works
without building the CLI.
