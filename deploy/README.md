# Deploying garnish

`garnish serve` shares one folder's tables. A browser shows the app; the server does the work and
sends only the rows on screen and the finished plots. A client reaches nothing outside the
folder, no hidden file (the server's keys), and writes over nothing.

| File | What |
|---|---|
| `Containerfile` | The image: the `garnish` command and the page, run as a non-root user, on the CPU |
| `garnish-serve.container` | A Podman Quadlet: the server as a systemd service |
| `smoke-test.sh` | Builds the image and checks it |

## On this computer

```bash
apps/desktop/web/build.sh mt
podman build -f deploy/Containerfile --ignorefile deploy/.containerignore -t garnish .
podman run --rm --name garnish-serve --network host --userns=keep-id:uid=10001,gid=10001 \
  -v ./data:/data:Z garnish serve --data /data --bind 127.0.0.1:4443 --web /usr/share/garnish/web
podman exec -it garnish-serve garnish serve-pair --data /data --page http://localhost:4443
```

Open the link the last command shows. Each code works once; the page then keeps its own token.

## On a network

Use the Quadlet. Port 4443 carries WebTransport (UDP) and the page (TCP). Off this computer the
server uses its own TLS certificate, which browsers do not know: put a proxy with a real
certificate in front.
