# The Agda spec (spec/) compiles to the oracle that the conformance tests ask
# Run inside the toolchain:
#   env -u LD_LIBRARY_PATH nix develop --command make spec-check
.PHONY: typecheck oracle spec-check test app clean

AGDA ?= agda
ORACLE := $(CURDIR)/build/Main
SAFE_MODULES := VlSysex WxControl HornFile Strings Oracle
PY := $(CURDIR)/synth/.venv/bin/python

# Every rule module under --safe; Main.agda (the FFI IO boundary) cannot be.
typecheck:
	cd spec && for m in $(SAFE_MODULES); do $(AGDA) --safe $$m.agda || exit 1; done
	cd spec && $(AGDA) Main.agda

# -O0: the oracle answers short one-line queries; optimisation buys nothing.
oracle: typecheck
	mkdir -p build
	cd spec && $(AGDA) --compile --ghc-flag=-O0 --compile-dir=$(CURDIR)/build Main.agda

# The Rust code against the compiled spec. OPENHORN_REQUIRE_ORACLE makes a
# missing oracle a failure rather than a skip.
spec-check: oracle
	cd rt && OPENHORN_ORACLE=$(CURDIR)/build/Main OPENHORN_REQUIRE_ORACLE=1 cargo test --release --test spec -q

# Unit tests that need no oracle: the Python reference engine and fit helpers, the Rust engine and model files.
test:
	cd synth && $(PY) -m pytest -q tests/unit
	cd rt && cargo test --release --test engine -q
	cd rt && cargo test --release --features single --target-dir target-single --test engine -q
	cd rt && ./target/release/bench alto_v23.json 5 2>/dev/null || true

# The app as it should be run: the air column in single precision, about twice as fast (a tuba note played above its
# range takes 2.1 ms of a 5.3 ms buffer of 256 samples; in double precision 4.1 ms, and the sound broke up).
# The sound is the same to the figures we measure (pitch, level, harmonics). rt/target-single/release/gui
app:
	cd rt && cargo build --release --features single --target-dir target-single --bin gui

clean:
	rm -rf build spec/_build
