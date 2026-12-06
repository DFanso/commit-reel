#!/usr/bin/env bash
# Test stand-in for the commit-reel CLI. Behaviour chosen by FAKE_MODE.
poster=""; out=""; user=""
while [ $# -gt 0 ]; do
  case "$1" in
    --poster) poster="$2"; shift 2 ;;
    -o) out="$2"; shift 2 ;;
    --user) user="$2"; shift 2 ;;
    *) shift ;;
  esac
done
here="$(cd "$(dirname "$0")" && pwd)"
mode="${FAKE_MODE:-ok}"
# In hang mode only the user "slow" hangs; others render normally.
[ "$mode" = hang ] && [ "$user" != slow ] && mode=ok
case "$mode" in
  notfound) exit 3 ;;
  failposter)
    cp "$here/../../fixtures/avatar.jpg" "$poster"
    echo "poster ready" >&2
    exit 1
    ;;
  ratelimit) echo "rate-limit-reset $(( $(date +%s) + 60 ))" >&2; exit 4 ;;
  hang)
    echo "partial" > "$out.part"
    bash -c 'sleep 30; :' "${FAKE_MARKER:-fake-marker}" &
    sleep 30
    ;;
  *)
    cp "$here/../../fixtures/avatar.jpg" "$poster"
    echo "poster ready" >&2
    echo "progress 1/2" >&2
    echo "progress 2/2" >&2
    echo "video" > "$out"
    exit 0
    ;;
esac
