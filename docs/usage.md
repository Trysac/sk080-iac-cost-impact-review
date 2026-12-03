# Usage

```text
iaccost estimate PLAN --prices FILE [--budget N] [--threshold N] [--format json|md]
```

- `PLAN`: output of `terraform show -json`. Only `resource_changes` is read.
- `--prices FILE`: the local price table.
- `--budget N`: monthly budget in USD; a larger delta raises `SK080-R01`.
- `--threshold N`: USD per month for `SK080-R02` (default 100).
- `--format json|md`: output format (default `json`).
- `--help`: print the usage line and exit 0.

## Price table

A TOML subset. One section per resource type, prices in USD per month with up to four decimals.

```text
[aws_instance]
default = 70
"t3.micro" = 7.59

[aws_nat_gateway]
fixed = true
default = 32.85

[aws_ebs_volume]
per_unit = 0.08
```

- Quoted keys are sizes, matched against `instance_type`, `instance_class`, `node_type`,
  `machine_type` or `sku` of the resource.
- `per_unit` multiplies the numeric `size` attribute (for example GB of a disk).
- `default` is the price when no size matches; `default = 0` marks a free type.
- `fixed = true` marks a fixed recurring cost (`SK080-R03`).

## How the delta is computed

Created resources add their cost, deleted ones subtract it, updates and replacements add the
difference between after and before. No-op and read changes are skipped. Resources without a price
count as zero and raise `SK080-R04`. Output is stable across runs.

## Limits

Plans up to 8 MiB, price tables up to 1 MB, JSON nesting up to 64 levels.

## Exit codes

`0` no findings, `1` findings, `2` usage error or unreadable input.
