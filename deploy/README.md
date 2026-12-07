# Deploying garnish

`garnish serve` shares one folder's tables. A browser shows the app; the server does the work and
sends only the rows on screen and the finished plots. A client reaches nothing outside the
folder, no hidden file (the server's keys), and writes over nothing.

| File | What |
|---|---|
| `Containerfile` | The image: `garnish` and the page on Debian 13 slim, non-root (uid 10001), no setuid programs; targets `cpu` (default), `nvidia`, `mesa`, and `gpu` |
| `garnish-serve.container` | A Podman Quadlet: the server as a systemd service |
| `serve-local.sh` | Runs the local image over `../datasets` (or `--data DIR`) on `127.0.0.1:4443` |
| `smoke-test.sh` | Builds the image and checks it |

## On this computer

```bash
apps/desktop/web/build.sh mt
podman build -f deploy/Containerfile --ignorefile deploy/.containerignore --target gpu -t garnish:gpu .
deploy/serve-local.sh --image localhost/garnish:gpu --data ./data
podman exec -it garnish-local garnish serve-pair --data /data --page http://localhost:4443
```

Open the link the last command shows. Each code works once; the page then keeps its own token.

## On a network

Use the Quadlet. Port 4443 carries WebTransport (UDP) and the page (TCP). Off this computer the
server uses its own TLS certificate, which browsers do not know: put a proxy with a real
certificate in front.
