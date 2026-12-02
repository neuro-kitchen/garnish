#!/usr/bin/env bash
# Builds the image and checks it: the command line, the server, pairing, a table read by rows, the page.
# The page is built first: apps/desktop/web/build.sh mt
# Usage: deploy/smoke-test.sh [--no-build]        (PORT=50080 by default)
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
image="localhost/garnish-smoke"
name="garnish-smoke-$$"
port="${PORT:-50080}"
work="$(mktemp -d "${XDG_CACHE_HOME:-$HOME/.cache}/garnish-smoke.XXXXXX")"
trap 'podman rm -f "$name" >/dev/null 2>&1 || true; rm -rf "$work"' EXIT
pass() { echo "PASS: $*"; }
fail() { echo "FAIL: $*" >&2; exit 1; }

if [ "${1:-}" != "--no-build" ]; then
    [ -f "$root/apps/desktop/web/dist/index.html" ] || fail "no page: run apps/desktop/web/build.sh mt"
    podman build -f "$root/deploy/Containerfile" --ignorefile "$root/deploy/.containerignore" -t "$image" "$root"
fi

user=(--userns=keep-id:uid=10001,gid=10001)
run=(podman run --rm "${user[@]}" -v "$work:/data:z" "$image")
"${run[@]}" doctor && pass "doctor"
printf 'rate,condition\n1.0,a\n2.0,a\n3.5,b\n4.5,b\n' > "$work/rates.csv"
"${run[@]}" describe rates.csv --value rate --by condition && pass "describe"

podman run -d --name "$name" "${user[@]}" -p "127.0.0.1:$port:4443/udp" -p "127.0.0.1:$port:4443/tcp" \
    --read-only --cap-drop=all --security-opt=no-new-privileges --pids-limit=1024 \
    -v "$work:/data:z" "$image" serve --data /data --bind 0.0.0.0:4443 --name localhost --web /usr/share/garnish/web >/dev/null
code=000
for _ in $(seq 20); do
    code=$(curl -sk -o /dev/null -w "%{http_code}" "https://127.0.0.1:$port/" || true)
    [ "$code" = 200 ] && break
    sleep 0.5
done
[ "$code" = 200 ] && pass "the page is served" || { podman logs "$name"; fail "the page: HTTP $code"; }
code=$(curl -sk --path-as-is -o /dev/null -w "%{http_code}" "https://127.0.0.1:$port/../../../data/rates.csv")
[ "$code" != 200 ] && pass "nothing outside the page's folder" || fail "a file out of the page's folder was served"

! podman logs "$name" 2>&1 | grep -qE "pairing code [0-9A-Za-z]" && pass "no code in the log" || fail "a pairing code reached the log"
! podman exec "$name" garnish serve-pair --data /data >/dev/null 2>&1 && pass "no terminal: no code" || fail "a code with no terminal"
podman exec "$name" garnish serve-pair --data /data --out /data/code.txt
[ "$(stat -c %a "$work/code.txt")" = 600 ] && pass "the code's file is private" || fail "others can read the code's file"
grep -q "pairing code" "$work/code.txt" && pass "a pairing code" || fail "no code"

log="$(podman logs "$name" 2>&1)"
url="$(awk '$1 == "webtransport" {print $2; exit}' <<<"$log")"
certificate="$(awk '$1 == "certificate" {print $2; exit}' <<<"$log")"
podman exec "$name" garnish serve-check "$url" --certificate "$certificate" --code-file /data/code.txt --table rates.csv \
    && pass "paired, rows read, keys refused" || fail "serve-check"

podman stop -t 10 "$name" >/dev/null && pass "stopped"
echo "All passed."
