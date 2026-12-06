#!/bin/bash
# Runs the study: each commit of sample.json judged by `flot gate` since its
# first parent, one at a time, with its language's policy.
#   FLOT  the flot binary (the study used the 0.7.2 release)
#   OSS   a directory holding a clone of each repository of repos.txt, by name
#   OUT   where each run's output and results.txt go
# The study ran it under a 4-core CPU quota (systemd-run -p CPUQuota=400%),
# with cargo-mutants, mutmut, gremlins, Maven, pnpm and uv on PATH.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$OUT/runs"
python3 -c "import json,sys; [print(o['lang'],o['repo'],o['commit']) for o in json.load(open(sys.argv[1]))]" "$HERE/sample.json" |
while read -r lang repo commit; do
  id=$repo-${commit:0:9}
  [ -f "$OUT/runs/$id.done" ] && continue
  one() { # policy suffix
    (cd "$OSS/$repo" && git checkout -q --detach -f "$commit" && git clean -ffdxq)
    export XDG_CACHE_HOME=$OUT/cache; rm -rf "$XDG_CACHE_HOME"
    rm -rf "$OUT/runs/$id$2"
    start=$(date +%s.%N)
    (cd "$OSS/$repo" && nice -n 19 "$FLOT" gate --base "$commit^1" --policy "$HERE/policies/$1.toml" \
      --out "$OUT/runs/$id$2" > "$OUT/runs/$id$2.log" 2>&1 < /dev/null)
    code=$?
    echo "$lang $repo $commit $1 $code $(echo "$(date +%s.%N) - $start" | bc)" >> "$OUT/results.txt"
    return $code
  }
  one "$lang" ""
  # StrykerJS 9's vitest runner refuses the older vitest of some commits.
  if [ $? = 3 ] && [ "$lang" = js ]; then one js8 "-s8"; fi
  touch "$OUT/runs/$id.done"
done
