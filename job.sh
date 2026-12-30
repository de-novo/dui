export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_INCREMENTAL=0
cargo build --release --locked -q -p dui; mkdir -p $OUT/bin; strip -o $OUT/bin/dui target/release/dui; $OUT/bin/dui --version; ldd --version | head -1
