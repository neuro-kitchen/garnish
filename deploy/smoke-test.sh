#!/usr/bin/env bash
# Builds the image and checks it: the binary starts, says what it can do, and runs a pipeline.
# Usage: deploy/smoke-test.sh [podman|docker]
set -euo pipefail
engine="${1:-podman}"
root="$(cd "$(dirname "$0")/.." && pwd)"
image="garnish-smoke"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

"$engine" build -f "$root/deploy/Containerfile" --target base -t "$image" "$root"
"$engine" run --rm "$image" --version
"$engine" run --rm -e GARNISH_RUNTIME=cpu "$image" doctor

# 2 × 4 values 0 … 7, scaled by 2 and shifted by 1
python3 -c "import struct,sys; sys.stdout.buffer.write(struct.pack('<8f', *range(8)))" > "$work/in.f32"
echo '{"dims": [2, 4]}' > "$work/in.f32.json"
cat > "$work/spec.toml" <<'SPEC'
schema_version = 1

[[nodes]]
id = "scaled"
op = "scale"
inputs = ["input"]
params = { factor = 2.0, offset = 1.0 }
SPEC
chmod -R a+rwX "$work"
"$engine" run --rm -e GARNISH_RUNTIME=cpu -v "$work:/data:Z" "$image" run spec.toml in.f32 -o out.f32
python3 - "$work/out.f32" <<'CHECK'
import struct, sys
values = struct.unpack("<8f", open(sys.argv[1], "rb").read())
assert values == tuple(2.0 * i + 1.0 for i in range(8)), values
print("smoke test passed:", values)
CHECK
