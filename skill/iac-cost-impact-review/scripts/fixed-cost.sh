#!/bin/sh
# SK080-R03 (lite): flag created resources with a fixed recurring cost. Heuristic, offline.
# Works on single-line and pretty-printed plans. Prints file:line: RULE message (line of the type). Exit 0/1/2.
if [ "$#" -ne 1 ]; then
  echo "usage: fixed-cost.sh PLAN_JSON" >&2
  exit 2
fi
file=$1
if [ ! -r "$file" ]; then
  echo "cannot read $file" >&2
  exit 2
fi
awk -v file="$file" '
function check(buf) {
  if (buf ~ /"create"/ && curtype ~ /^(aws_nat_gateway|aws_lb|aws_alb|aws_elb|aws_vpn_connection)$/) {
    print file ":" typeline ": SK080-R03 fixed recurring cost resource added (" curtype ")"
    found = 1
  }
}
{
  s = $0
  while (s != "") {
    t = match(s, /"type": *"[^"]*"/); tl = RLENGTH; ts = RSTART
    a = match(s, /"actions": *\[/); al = RLENGTH; as = RSTART
    if (inact) {
      p = index(s, "]")
      if (p == 0) { buf = buf s; break }
      buf = buf substr(s, 1, p)
      inact = 0
      check(buf)
      s = substr(s, p + 1)
      continue
    }
    if (t == 0 && a == 0) break
    if (t != 0 && (a == 0 || ts < as)) {
      curtype = substr(s, ts, tl)
      sub(/^"type": *"/, "", curtype)
      sub(/"$/, "", curtype)
      typeline = NR
      s = substr(s, ts + tl)
    } else {
      inact = 1
      buf = ""
      s = substr(s, as + al)
    }
  }
}
END { exit (found ? 1 : 0) }
' "$file"
