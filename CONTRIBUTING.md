# Contributing

Bug reports, ideas and pull requests are welcome.

## Before you write code
- For a bug, open an issue with the bars, the settings and the version that show it.
- For a feature or a change of the public API, open an issue first, so the design is agreed before
  the work.

## Setup
```bash
make setup
make check
make test
```

`make setup` installs the pinned Rust toolchain through rustup, `cargo-deny`, and the Git hooks of this
clone.

## Rules
[AGENTS.md](AGENTS.md) holds the rules for people and coding agents. In short: small commits, tests
with every change, numbers with every change to a hot path, ASCII only.

## License of contributions
Contributions are accepted under [Apache-2.0](LICENSE), as section 5 of the license says. Send only
work you wrote or have the right to give, and name the source of anything you did not write.
