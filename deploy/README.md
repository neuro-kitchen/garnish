# Deploying garnish
`Containerfile` builds the command line into an image for batch runs. `smoke-test.sh` builds it and
runs a pipeline.

```bash
podman build -f deploy/Containerfile -t garnish .
podman run --rm garnish doctor
```

Network sessions (`garnish serve`: the app and the web page as clients of a server, pairing by a
short code) come with `kitchen-net`. dsp-kitchen's and lucem's `deploy/` show the image then: a
Podman Quadlet unit (`garnish-serve.container`), the web page built in, ports for QUIC and HTTPS.
