set default-list

test:
    cargo test

install:
    @cargo binstall uv -y || cargo install uv
    @uv tool install pre-commit
    pre-commit install
    @rustup toolchain install nightly-2026-11-16 -c rustfmt -c clippy
    @echo 'rustfmt-nightly installed'
    @cargo binstall dprint -y || cargo install dprint
    @echo 'dprint installed'
    @cargo binstall ruff -y || cargo install ruff
    @echo 'ruff installed'
    @uv sync --all-extras --all-groups
    @cargo binstall lychee -y || cargo install lychee

fmt:
    cargo +nightly-2026-11-16 fmt --all
    cargo bin dprint fmt
    uv run ruff format

doc:
    cargo doc -p rubiks-cube --no-deps --open
    uv run pdoc -t ./crates/twispy/pdoc-theme -o target/pdoc twispy
    open target/pdoc/twispy.html

check:
    @pre-commit run --hook-stage manual --all-files
