# Release build of one commit, to try it elsewhere.
export CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_INCREMENTAL=0; mkdir -p $OUT/bin; git log -1 --oneline; cargo build --release --locked -q -p dui || { echo "BUILD FAILED"; exit 1; }; strip -o $OUT/bin/dui target/release/dui; ls -la $OUT/bin; $OUT/bin/dui --version
