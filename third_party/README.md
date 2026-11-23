# Upstream code under its own licence

One crate per upstream project that garnish ports code from, under **that upstream's licence**
(dsp-kitchen: `dspk-sorter-kilosort` GPL-3.0, `dspk-sorter-ms5` Apache-2.0; lucem: one crate per
model family). A new one:

1. `third_party/<upstream>/` with `Cargo.toml` (`name = "garnish-<upstream>"`, `license = "<SPDX>"`),
   its upstream's `LICENSE`, and a `NOTICE.md` naming the source (repository, version, files).
2. Module docs say where each file comes from (file, version), or which paper it follows.
3. Add it to `members` in the root `Cargo.toml`, and to kitchen.toml `[rules] isolated` with the
   crates allowed to depend on it: for a copyleft licence, only a separate program under
   `plugins/cli/` that the front ends run as a process. `cargo xtask check-layers` enforces it.
4. Add the licence to `deny.toml` `[licenses] exceptions` for that crate and its program only.

Code ported from one upstream stays in that upstream's crate, even when it means a copy.
