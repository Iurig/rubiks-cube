test:
    cargo test

install:
    @uv tool install pre-commit
    pre-commit install
    @pre-commit run rustfmt-nightly > /dev/null
    @echo 'rustfmt-nightly installed'
    @pre-commit run dprint > /dev/null
    @echo 'dprint installed'
    @pre-commit run ruff-format > /dev/null
    @echo 'ruff installed'
    @pre-commit run --hook-stage manual clippy > /dev/null
    @echo 'clippy installed'

fmt:
    cargo +nightly-2026-11-16 fmt --all
    cargo bin dprint fmt
    uv run ruff format

doc:
    cargo doc -p rubiks-cube --no-deps --open
    pdoc -t ./crates/twispy/pdoc-theme twispy
