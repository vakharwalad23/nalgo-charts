.DEFAULT_GOAL := help
.PHONY: help setup hooks check check-text check-format check-lints check-licenses test docs

help: ## list the targets
	@grep -hE '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "%-18s %s\n", $$1, $$2}'

setup: hooks ## install the pinned toolchain and the tools the checks use
	rustup toolchain install --no-self-update
	command -v cargo-deny >/dev/null || cargo install --locked cargo-deny

hooks: ## check commit messages, branch names and ASCII before they leave this clone
	git config core.hooksPath .githooks

check: ## format, lints, licenses and ASCII, all at once
	@$(MAKE) --no-print-directory -j4 check-text check-format check-lints check-licenses

check-text:
	scripts/ascii-check.sh
	scripts/commit-msg-check-test.sh

check-format:
	cargo fmt --all --check

check-lints:
	cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

check-licenses:
	cargo deny --log-level error check

test: ## every Rust test
	cargo test --workspace --all-features --locked

docs: ## API docs, without warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked
