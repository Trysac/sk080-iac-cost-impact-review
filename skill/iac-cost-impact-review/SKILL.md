---
name: iac-cost-impact-review
description: "Estimate the monthly cost impact of a Terraform plan JSON (terraform show -json) using a local price table: added, changed, removed resources and costly items. Offline. Use when a Terraform plan changes resources and its monthly cost impact is needed."
metadata:
  version: "1.0.0"
---

# IaC cost impact review (lite)

## When to use

- A `terraform show -json` plan is attached to the conversation.
- The user asks "how much will this cost?".
- Instance or disk sizes change in an infrastructure pull request.

Use it only on the user's own infrastructure code.

## When NOT to use

- Delete and replace risks in the plan: use terraform-plan-review.
- Exact invoice figures: estimates come from a local price table that you keep current.
- Reducing current spend on existing resources: use finops-savings-plan.
- Raw HCL without a plan: run `terraform show -json` first.
- Bicep or CloudFormation changes: the input is a Terraform plan JSON.

## Agent flow

1. Get the plan JSON from the user.
2. Run `sh scripts/types-summary.sh plan.json` to see which resource types change.
3. Run `sh scripts/fixed-cost.sh plan.json` to find added resources with a fixed recurring cost
   (rule `SK080-R03`). Lines print as `file:line: RULE message`; exit 0 clean, 1 findings, 2 usage.
4. Walk through `references/checklist.md` with the user's own price table to estimate the delta:
   added minus removed plus size changes.
5. Flag types that have no price and suggest cheaper alternatives.
6. Write a short Markdown summary for the pull request.

The scripts use only POSIX sh, sed and awk, and read nothing but the file you pass.
