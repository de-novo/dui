echo "$(git rev-parse HEAD) $(nproc) CPUs $(free -g | awk '/Mem:/{print $2}') GB $(google-chrome --version) $(rustc --version)"; df -h "$HOME" | tail -1
date +%T; cargo test --locked -p dui --bin dui viewer::live 2>&1 | grep -E '^error|FAILED|panicked|test result|Finished'; date +%T
