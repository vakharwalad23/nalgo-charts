.DEFAULT_GOAL := help
.PHONY: help setup hooks check check-text check-format check-lints check-lints-published check-licenses check-web check-flutter check-react-native test test-rust test-rust-published test-web test-package test-web-ui test-flutter test-flutter-web test-react-native docs wasm web web-ui react-native react-native-sources react-native-apps flutter flutter-sources ui-sources libraries release-check phone-app bench bench-engine bench-web bench-check bench-page bench-pages test-bench check-oldest demo release-dry-run publish-crates device-apps test-devices test-browsers test-desktop

help: ## list the targets
	@grep -hE '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "%-18s %s\n", $$1, $$2}'

setup: hooks ## install the pinned toolchain and the tools the checks use
	rustup toolchain install --no-self-update
	command -v cargo-deny >/dev/null || cargo install --locked cargo-deny
	npm --prefix packages/web ci --no-audit --no-fund
	npm --prefix packages/web_ui ci --no-audit --no-fund
	npm --prefix bench/web ci --no-audit --no-fund
	npm --prefix packages/react_native ci --no-audit --no-fund
	cd packages/web && node_modules/.bin/playwright install $(BROWSERS)
	cd packages/flutter && flutter pub get
	cd packages/flutter_ui && flutter pub get

hooks: ## check commit messages, branch names and ASCII before they leave this clone
	git config core.hooksPath .githooks

# The crates that hold or use the language, each with its features as published
LANGUAGE = -p nalgo-charts-lang -p nalgo-charts-lang-wasm -p nalgo-charts-import -p nalgo-charts-indicators --features nalgo-charts-indicators/lang

LOADER = $(addprefix crates/nalgo-charts-ffi/web/,$(foreach m,nalgo_chart zone locale,$(m).mjs $(m).d.mts))
BROWSERS = chromium webkit firefox

check: ## format, lints, types, licenses and ASCII, all at once
	@$(MAKE) --no-print-directory -j8 check-text check-format check-lints check-lints-published check-licenses check-web check-flutter check-react-native

check-text:
	scripts/ascii-check.sh
	scripts/commit-msg-check-test.sh
	node --test 'scripts/*.test.mjs'

check-format:
	cargo fmt --all --check

check-lints:
	cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# The language as it is published and as the web build has it, without the strategy feature
check-lints-published:
	cargo clippy $(LANGUAGE) --all-targets --locked -- -D warnings

check-licenses:
	cargo deny --log-level error check

# The oldest Rust the crates promise to build with, taken from the manifest
OLDEST = $(shell sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)

check-oldest: ## the tests of the crates on the oldest Rust they support
	rustup toolchain install $(OLDEST) --profile minimal --no-self-update
	CARGO_TARGET_DIR=target/oldest cargo +$(OLDEST) test --workspace --all-features --locked

# The types of the loader are all it needs of the modules, and the controls need those of the package
check-web: ui-sources
	mkdir -p packages/web/wasm
	cp $(LOADER) crates/nalgo-charts-indicators/examples/built_ins.d.mts packages/web/wasm/
	cd packages/web && node_modules/.bin/prettier --config .prettierrc.json --log-level warn --check src test '*.json' '*.mjs' README.md '../../scripts/*.mjs'
	cd packages/web_ui && ../web/node_modules/.bin/prettier --config ../web/.prettierrc.json --log-level warn --check src '!src/data.ts' test example '*.json' '*.mjs' '*.md'
	packages/web/node_modules/.bin/prettier --config packages/web/.prettierrc.json --log-level warn --check bench demo '!bench/results'
	node bench/report.mjs --check
	cd packages/web && node_modules/.bin/ngc -p .
	cd packages/web_ui && node_modules/.bin/tsc -p . --noEmit

check-flutter: flutter-sources ui-sources
	cd packages && dart format --page-width=100 --output=none --set-exit-if-changed $(foreach d,lib test hook example/lib,flutter/$(d)) $(foreach d,lib test example/lib,flutter_ui/$(d))
	cd packages/flutter && flutter analyze
	cd packages/flutter_ui && flutter analyze

check-react-native: react-native-sources
	cd packages/react_native && ../web/node_modules/.bin/prettier --config ../web/.prettierrc.json --log-level warn --check 'src/*.ts*' '!src/built_ins.ts' test example '*.json' '*.mjs' '*.cjs' README.md '!libraries.json'
	cd packages/react_native && node_modules/.bin/tsc -p . --noEmit

test: ## every test
	@$(MAKE) --no-print-directory -j8 test-rust test-rust-published test-web test-package test-web-ui test-flutter test-react-native test-bench

test-rust:
	cargo test --workspace --all-features --locked

test-rust-published:
	cargo test $(LANGUAGE) --locked

test-web: wasm
	NALGO_CHART_DIR=$(CURDIR)/dist/wasm node --test crates/nalgo-charts-ffi/web/*.test.mjs

# The npm package in real browsers
test-package: web
	cd packages/web && node --test 'test/*.test.mjs'
	cd packages/web && node_modules/.bin/playwright test

# The controls in the same browsers
test-web-ui: web-ui
	cd packages/web_ui && node --test 'test/*.test.mjs'
	cd packages/web_ui && node_modules/.bin/playwright test

test-flutter: flutter ui-sources
	cd packages/flutter && flutter test
	cd packages/flutter_ui && flutter test
	$(MAKE) --no-print-directory test-flutter-web

# The WebAssembly half of the package, in the browser the web package is tested in. The test server
# offers the folder of the tests as the page's root
test-flutter-web:
	mkdir -p packages/flutter/test/assets/packages/nalgo_charts
	ln -sfn ../../../../wasm packages/flutter/test/assets/packages/nalgo_charts/wasm
	cd packages/flutter && CHROME_EXECUTABLE="$$(cd ../web && node -p "require('@playwright/test').chromium.executablePath()")" \
		flutter test --platform chrome test/web_engine_test.dart

# What needs no phone; `make test-devices` draws and touches charts in simulators
test-react-native: react-native-sources
	cd packages/react_native && node --test 'test/*.test.mjs'

# Leaves the apps in build/, for these tests and to try by hand
device-apps: ## the example apps for iOS simulators and Android; needs ANDROID_HOME and `make libraries`
	test/devices/build.sh

test-devices: ## the example apps on DEVICES="<simulator id> <adb serial>", see test/devices/README.md
	test/devices/all.sh $(DEVICES)

test-browsers: web-ui ## the web example and the demo in real BROWSERS="chrome firefox safari", see test/devices/README.md
	node packages/web_ui/test/bundle.mjs
	node demo/build.mjs
	set -e; for browser in $(or $(BROWSERS),chrome firefox); do \
		node test/browsers/run.mjs $$browser controls; node test/browsers/run.mjs $$browser demo; done

test-desktop: flutter-sources ui-sources ## the example as an app for SYSTEM=macos, windows or linux; opens a window
	test/desktop/run.sh $(or $(SYSTEM),macos)

docs: ## API docs, without warnings
	RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked

WASM_TARGET = target/wasm32-unknown-unknown

# The plugins of nalgo_chart.wasm, by feature name: `make wasm PLUGINS="drawings alerts"`
PLUGINS = plugins
# Only what every browser with WebGL2 can run
WASM_OPT = packages/web/node_modules/.bin/wasm-opt -O3 --enable-bulk-memory --enable-multivalue \
	--enable-mutable-globals --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext
# Sources are fetched first, since the flags name their folder
WASM_FLAGS = cargo fetch --locked --quiet && export RUSTFLAGS="$$(scripts/rust-flags.sh)"
WASM_CHART = $(WASM_FLAGS) && cargo build -p nalgo-charts-ffi --target wasm32-unknown-unknown --profile wasm-chart --no-default-features --locked

wasm: ## the chart with its plugins, the core alone and the indicator language, in dist/wasm
	mkdir -p dist/wasm
	$(WASM_CHART)
	cp $(WASM_TARGET)/wasm-chart/nalgo_charts_ffi.wasm $(WASM_TARGET)/chart_core.wasm
	$(WASM_CHART) --features "$(PLUGINS)"
	$(WASM_OPT) $(WASM_TARGET)/chart_core.wasm -o dist/wasm/nalgo_chart_core.wasm & core=$$!; \
	$(WASM_OPT) $(WASM_TARGET)/wasm-chart/nalgo_charts_ffi.wasm -o dist/wasm/nalgo_chart.wasm && wait $$core
	$(WASM_FLAGS) && cargo build -p nalgo-charts-lang-wasm --target wasm32-unknown-unknown --profile wasm --locked
	cp $(WASM_TARGET)/wasm/nalgo_charts_lang_wasm.wasm dist/wasm/nalgo_indicators.wasm
	cp $(LOADER) dist/wasm/
	cargo run -q -p nalgo-charts-indicators --example built_ins --locked > dist/wasm/built_ins.mjs
	cp crates/nalgo-charts-indicators/examples/built_ins.d.mts dist/wasm/

web: wasm ## the npm package, in packages/web
	rm -rf packages/web/dist packages/web/wasm
	cp -R dist/wasm packages/web/wasm
	cp LICENSE NOTICE packages/web/
	node scripts/notices.mjs packages/web
	cd packages/web && node_modules/.bin/ngc -p .

web-ui: web ui-sources ## the npm package of the ready-made controls, in packages/web_ui
	rm -rf packages/web_ui/dist
	cd packages/web_ui && node_modules/.bin/tsc -p .

demo: web-ui ## the demo site, in dist/demo, and a page that serves it
	node demo/build.mjs
	@echo "http://127.0.0.1:4180/demo/index.html"
	ROOT=dist PORT=4180 node packages/web/test/server.mjs

RN = packages/react_native

react-native: react-native-sources ## the npm package for React Native, in dist; needs what `make libraries` made
	scripts/react-native-libraries.sh
	node scripts/notices.mjs $(RN)
	rm -rf $(RN)/dist
	cd $(RN) && node_modules/.bin/tsc -p .
	npm pack ./$(RN) --silent --pack-destination dist >/dev/null
	mv dist/nalgo-charts-react-native-*.tgz dist/nalgo-charts-react-native.tgz

react-native-sources:
	scripts/react-native-sources.sh

react-native-apps: react-native ## the example apps for React Native and Expo, in build/react-native
	scripts/react-native-app.sh plain
	scripts/react-native-app.sh expo

FLUTTER = packages/flutter

flutter: wasm flutter-sources ## the files the Flutter package holds beside its sources
	rm -rf $(FLUTTER)/wasm && mkdir $(FLUTTER)/wasm
	cp $(foreach f,nalgo_chart.mjs zone.mjs nalgo_chart.wasm nalgo_indicators.wasm,dist/wasm/$(f)) $(FLUTTER)/wasm/

flutter-sources:
	mkdir -p $(FLUTTER)/wasm
	cp LICENSE NOTICE $(FLUTTER)/
	node scripts/notices.mjs $(FLUTTER)
	cargo run -q -p nalgo-charts-indicators --example built_ins --locked -- dart > $(FLUTTER)/lib/src/built_ins.dart
	cd $(FLUTTER) && dart format lib/src/built_ins.dart >/dev/null

# The tables both UI packages draw from, as Dart and TypeScript
ui-sources:
	node scripts/ui-data.mjs
	cp LICENSE packages/flutter_ui/
	cp LICENSE packages/web_ui/
	dart format --page-width=100 packages/flutter_ui/lib/src/data.dart >/dev/null

libraries: ## the native libraries of a release and their hashes; needs Xcode, the NDK and Docker
	scripts/libraries.sh

# Outside of the tracked files, since signing for a phone changes its Xcode project
phone-app: flutter-sources ui-sources ## an app in build/phone with the libraries of the release, to try on a phone
	mkdir -p build/phone
	cd build/phone && flutter create . --project-name nalgo_charts_phone --org io.github.vakharwalad23 --platforms ios,android --empty >/dev/null
	rm -rf build/phone/lib && cp -R packages/flutter_ui/example/lib build/phone/lib
	sed -e 's#^name: .*#name: nalgo_charts_phone#' -e 's#path: \.\./\.\./flutter#path: ../../packages/flutter#' \
		-e 's#path: \.\./$$#path: ../../packages/flutter_ui#' packages/flutter_ui/example/pubspec.yaml > build/phone/pubspec.yaml
	printf 'hooks:\n  user_defines:\n    nalgo_charts:\n      libraries: ../../dist/libraries/\n' >> build/phone/pubspec.yaml
	cd build/phone && flutter pub get >/dev/null

release-check: ## stop a release that is not tried on real devices, see docs/release.md
	node scripts/release-check.mjs

# The packages are tried first, so an open check does not hide a broken one
publish-crates: ## publish the crates at the pace crates.io allows; shows the plan and asks first
	@node scripts/publish-crates.mjs

release-dry-run: web-ui flutter react-native ## pack every package, install each into an empty project, draw, then release-check
	node scripts/release-dry-run.mjs
	$(MAKE) --no-print-directory release-check

# Leave the machine alone while it runs: the browser part opens windows
bench: bench-engine bench-web ## every benchmark, saved and written into the docs; about 25 minutes

bench-engine: wasm ## the engine alone, native and as WebAssembly, and the evenness of its motion
	node bench/engine.mjs
	cargo run -q --release --locked -p nalgo-charts-ffi --example feel_bench

bench-web: bench-pages ## the web package beside other libraries in a real browser, then the docs
	node bench/web/run.mjs
	node bench/web/run.mjs --software --reps=3 --ms=1000 --only=ticks,drag,crosshair,studies
	node bench/report.mjs

bench-check: wasm ## fails when the engine is clearly worse than its saved results
	node bench/engine.mjs --check

bench-page: bench-pages ## serves the page where anyone runs the suite
	node bench/web/serve.mjs

bench-pages: web
	node bench/web/build.mjs

# Whether the suite moves every chart as it says; it measures nothing
test-bench: web
	node --test bench/compare.test.mjs bench/web/serve.test.mjs
	cd bench/web && node_modules/.bin/playwright test
