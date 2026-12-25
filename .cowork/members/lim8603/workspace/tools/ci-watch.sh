#!/bin/bash
# ci-watch.sh LOG RUN: wait for a run; rerun only cancelled jobs (no macOS runner), stop at a real failure
cd /home/lim8603/src/dot-logger; L=$1; R=$2
say(){ echo "$(date '+%F %T') $R $*" >>"$L"; }
for n in 1 2 3 4 5 6 7 8; do
  while s=$(gh run view $R --json status --jq .status); [ "$s" != completed ]; do sleep 60; done
  j=$(gh run view $R --json jobs --jq '.jobs[]|[.name,.conclusion]|@tsv'); ok=$(grep -c 'success$' <<<"$j")
  say "attempt $n: $ok/$(wc -l <<<"$j")"
  if grep -qP '\tfailure$' <<<"$j"; then say "STOP real failure: $(grep -P '\tfailure$' <<<"$j")"; exit 1; fi
  [ "$ok" = 19 ] && { say "DONE 19/19"; exit 0; }
  sleep 1800; gh run rerun $R --failed >>"$L" 2>&1; sleep 60
done
say "STOP gave up"; exit 1
