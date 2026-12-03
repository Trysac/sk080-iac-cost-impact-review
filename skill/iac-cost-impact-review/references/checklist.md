# Cost review checklist

- List the resources with action create, update, delete or replace.
- Price each one from the user's local price table (monthly, USD).
- Delta = sum of created + (after - before) of updated - sum of deleted.
- `SK080-R03`: NAT gateways and load balancers cost money every month.
- `SK080-R02`: a single new resource that is expensive (for example above 100 USD).
- `SK080-R04`: types without a price make the estimate incomplete; say so explicitly.
- `SK080-R05`: larger instance or disk sizes raise the bill.
- `SK080-R01`: compare the delta with the budget the user gave.
- Never print sensitive attribute values from the plan.
