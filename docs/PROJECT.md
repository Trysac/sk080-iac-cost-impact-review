# Project record

## Objective

Estimate the monthly cost impact of a Terraform plan JSON (terraform show -json) using a local price table: added, changed, removed resources and costly items. Offline

## Scope

- In scope: the public API documented in [README.md](../README.md), documented and tested.
- Out of scope: anything that needs dependencies or I/O without an accepted ADR.

## Timeline

| Date | Event |
|---|---|
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric | Value |
|---|---|
| Tokens (input / output) | 1055779 / 444344 |
| Hours (human) | pending measurement |
| Cost (USD) | 2.7126 |

## Factory run sk080 (measured from API usage)

| Date (UTC) | Phase | Model | Batch | Input | Output | Cache write | Cache read | Cost (USD) |
|---|---|---|---|---|---|---|---|---|
| 2026-12-03 | generation | claude-sonnet-5-5 | yes | 4330 | 128000 | 0 | 5845 | 0.6446 |
| 2026-12-03 | generation | claude-sonnet-5-5 | yes | 4330 | 71162 | 0 | 5845 | 0.3604 |
| 2026-12-03 | fix-1 | claude-sonnet-5-5 | no | 8 | 3382 | 26129 | 67168 | 0.1059 |
| 2026-12-03 | fix-2 | claude-sonnet-5-5 | no | 8 | 1273 | 11818 | 68784 | 0.0492 |
| 2026-12-03 | fix-3 | claude-sonnet-5-5 | no | 8 | 1424 | 10687 | 67879 | 0.0478 |
| 2026-12-03 | fix-4 | claude-sonnet-5-5 | no | 12 | 2201 | 10491 | 100502 | 0.0583 |
| 2026-12-03 | generation | claude-sonnet-5-5 | yes | 4479 | 128000 | 0 | 5845 | 0.6448 |
| 2026-12-03 | generation | claude-sonnet-5-5 | yes | 4479 | 84043 | 0 | 5845 | 0.4250 |
| 2026-12-03 | fix-1 | claude-sonnet-5-5 | yes | 18 | 3867 | 43180 | 206945 | 0.1161 |
| 2026-12-03 | fix-2 | claude-sonnet-5-5 | yes | 20 | 2373 | 33531 | 216898 | 0.0898 |
| 2026-12-03 | audit | claude-sonnet-5-5 | yes | 12 | 1825 | 33663 | 123144 | 0.0826 |
| 2026-12-03 | fix-3 | claude-sonnet-5-5 | yes | 14 | 2269 | 32544 | 125428 | 0.0827 |
| 2026-12-03 | docs | claude-haiku-5-5 | yes | 37933 | 14525 | 0 | 0 | 0.0055 |

Total: $2.7126. Prices: Anthropic list prices. Providers serve the current version of each model id, so the date tells which version answered; versions, launch stages and price sources per line are in the factory's model register (docs/MODELS.md).
