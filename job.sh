timeout 1500 cargo test --locked -p dui --bin dui viewer::live::follower 2>&1 | tee "$OUT/red.txt" | tail -80
exit 0
