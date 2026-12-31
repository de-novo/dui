export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 DUI_SKIP_CANVAS=1
mkdir -p $OUT/logs; cargo run --locked -p dui-check --example rust-dom -- check $OUT/logs | tail -5; ls -l $OUT/logs
