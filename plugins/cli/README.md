# Separate programs the command line runs

A program here is built and released on its own and run by `garnish` as a process, never linked:
the way to use code under a licence the project's crates must not link (dsp-kitchen's
`dspk-cli-sorter` runs its GPL-3.0 sorters this way). It depends on its `third_party/` crate;
kitchen.toml `[rules] isolated` lists it as that crate's only dependent, and `cargo xtask
check-layers` holds it to that. The front ends talk to it through files and its command line, and
install it like any download (verified by SHA-256).
