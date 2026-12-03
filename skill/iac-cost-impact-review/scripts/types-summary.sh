#!/bin/sh
# Lite helper: count resource types in a plan JSON without jq. Exit 0, or 2 on usage errors.
if [ "$#" -ne 1 ]; then
  echo "usage: types-summary.sh PLAN_JSON" >&2
  exit 2
fi
file=$1
if [ ! -r "$file" ]; then
  echo "cannot read $file" >&2
  exit 2
fi
sed 's/"address"/\
"address"/g' "$file" | awk '
match($0, /"type": *"[a-z0-9_]+"/) {
  text = substr($0, RSTART, RLENGTH)
  sub(/"type": *"/, "", text)
  sub(/"$/, "", text)
  count[text]++
}
END { for (name in count) print count[name], name }
' | sort -k2
