# Rules

All rules are heuristics over a local price table, not live prices.

## SK080-R01

- What: the total monthly delta is above the `--budget`.
- Why: catches a plan that costs more than agreed before it is applied.
- Fix: pick smaller sizes, drop resources, or raise the budget deliberately.
- Caveat: unpriced resources count as zero, so the delta may be understated (see `SK080-R04`).

## SK080-R02

- What: a newly created resource costs at least the threshold per month (default 100 USD).
- Why: a single large resource can dominate the bill.
- Fix: choose a cheaper size or confirm the cost is intended.
- Caveat: only created resources are checked; replacements are reported by `SK080-R05`.

## SK080-R03

- What: a created resource of a type marked `fixed = true` (NAT gateway, load balancer).
- Why: these cost money every month even without traffic.
- Fix: share one instance, use a VPC endpoint, or remove it in non-production.
- Caveat: which types are fixed is up to the price table.

## SK080-R04

- What: the price table has no price for the type, or none for the size used.
- Why: the estimate is incomplete.
- Fix: add a section, a size key, or `default` to the price table.
- Caveat: free resource types also need `default = 0` to stay quiet.

## SK080-R05

- What: an updated or replaced resource gets a higher monthly cost than before.
- Why: size increases of instances and disks raise the bill silently.
- Fix: confirm the new size or pick a smaller one.
- Caveat: both sizes must be priced; otherwise `SK080-R04` applies.
