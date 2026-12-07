#!/usr/bin/env bash
# The server image on this computer, over a folder of tables (by default neuro-kitchen's
# `datasets/` beside the checkout), with the web app: for trying `garnish serve` and the browser
# page against real data. Not for other computers: ports are published to 127.0.0.1 only.
#
#   deploy/serve-local.sh                         ../datasets, image garnish:<this machine's GPU>
#   deploy/serve-local.sh --data ~/tables         another folder
#   deploy/serve-local.sh --image localhost/garnish:cpu
#
# Mounted as you (keep-id) and without SELinux relabelling, so a large folder is not relabelled
# file by file. Compiled kernels live in the `garnish-local` volume. Ctrl+C stops it.
set -euo pipefail
cd "$(dirname "$0")/.."

DATA="$(cd "$PWD/.." && pwd)/datasets"
IMAGE=""
while [ $# -gt 0 ]; do
    case "$1" in
        --data) DATA="$(cd "$2" && pwd)"; shift 2 ;;
        --image) IMAGE="$2"; shift 2 ;;
        -h | --help) sed -n '2,12p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done
[ -d "$DATA" ] || { echo "no folder $DATA" >&2; exit 1; }

GPU=()
if [ -z "$IMAGE" ]; then
    if podman info 2> /dev/null | grep -q "nvidia.com/gpu" || [ -e /etc/cdi/nvidia.yaml ] || [ -e /var/run/cdi/nvidia.yaml ]; then
        IMAGE=localhost/garnish:nvidia
    elif [ -d /dev/dri ]; then
        IMAGE=localhost/garnish:mesa
    else
        IMAGE=localhost/garnish:cpu
    fi
fi
case "$IMAGE" in
    *nvidia) GPU=(--device nvidia.com/gpu=all) ;;
    *mesa) GPU=(--device /dev/dri --group-add keep-groups) ;;
    *gpu)
        if [ -e /etc/cdi/nvidia.yaml ] || [ -e /var/run/cdi/nvidia.yaml ]; then
            GPU=(--device nvidia.com/gpu=all)
        elif [ -d /dev/dri ]; then
            GPU=(--device /dev/dri --group-add keep-groups)
        fi
        ;;
esac
podman image exists "$IMAGE" || { echo "$IMAGE does not exist: deploy/smoke-test.sh builds it" >&2; exit 1; }

echo "Serving $DATA with $IMAGE on 127.0.0.1:4443"
echo "Pairing code, in another terminal: podman exec -it garnish-local garnish serve-pair --data /data"
exec podman run --rm --name garnish-local \
    --read-only --cap-drop all --security-opt no-new-privileges --security-opt label=disable --pids-limit 1024 \
    --userns keep-id:uid=10001,gid=10001 "${GPU[@]}" \
    -p 127.0.0.1:4443:4443/udp -p 127.0.0.1:4443:4443/tcp \
    -v "$DATA:/data" -v garnish-local:/home/garnish/.cache \
    "$IMAGE" serve --data /data --bind 0.0.0.0:4443 --name localhost \
    --web /usr/share/garnish/web
