# Security policy

## Reporting a vulnerability

Please report it privately, not in a public issue: open a
[security advisory](https://github.com/neuro-kitchen/garnish/security/advisories/new) on this
repository. Include what is affected (crate, Python package, command line, app), the version, and
how to reproduce it.

You will get an answer within a week. Fixes are released as a new version and described in the
advisory and the [CHANGELOG](CHANGELOG.md).

## Supported versions

garnish is in early development (0.0.x): only the latest release receives fixes.

## Scope

Of particular interest: the network sessions of `garnish-stream` (QUIC + TLS, pairing), downloads
through `garnish-hub` (each verified by SHA-256), and the file parsers of `garnish-io` reading
untrusted files.
