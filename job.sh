# The routes of two projects, with the build before and the build of this commit; then every test of `dui`.
export CARGO_PROFILE_DEV_DEBUG=0
new=$(git rev-parse HEAD); old=c252fd1206a2eeb2acbf57dcc9b4fd463161c37a
W=$HOME/routes; mkdir -p "$W"
( set -e; git init -q "$W/angular"; cd "$W/angular"
  git fetch -q --depth=1 https://github.com/realworld-apps/angular-realworld-example-app.git a7a19c511b0b25aab1d929a4c0fe6ba55aaeff5c
  git checkout -q FETCH_HEAD; npm install --ignore-scripts --no-audit --no-fund ) > "$OUT/angular-install.log" 2>&1 & app=$!
npm ci --no-audit --no-fund --prefix fixtures/large-router > "$OUT/router-install.log" 2>&1 & router=$!
cp -r fixtures/route-inventory/sveltekit "$W/sveltekit"

git checkout -q --detach "$old"
cargo build --locked -p dui --bin dui; cp target/debug/dui "$W/dui-old"
git checkout -q --detach "$new"; find crates adapters -name '*.rs' -exec touch {} +
cargo build --locked -p dui --bin dui; cp target/debug/dui "$W/dui-new"
sha256sum "$W/dui-old" "$W/dui-new"
wait $app; wait $router

bad=0
map() { # BUILD PROJECT: the same project path and the same home path for both builds
  rm -rf "$W/home"; mkdir "$W/home"; mkdir -p "$OUT/$2/$1"
  local code=0; HOME="$W/home" "$W/dui-$1" map "$W/$2" > "$OUT/$2/$1/stdout.json" 2> "$OUT/$2/$1/stderr.txt" || code=$?
  echo "$2 with the $1 build: exit $code"; [ $code = 0 ] || { bad=1; head -c 1500 "$OUT/$2/$1/stdout.json"; }
  cp "$W"/home/.dui/projects/*/runs/*/*.json "$OUT/$2/$1/" || bad=1
}
for project in sveltekit angular; do
  map old $project; map new $project
  for build in old new; do jq -r '.screens[].id' "$OUT/$project/$build/source-model.json" > "$OUT/$project/$build/routes.txt" || bad=1; done
  echo "== routes of $project: $(wc -l < "$OUT/$project/new/routes.txt")"; cat "$OUT/$project/new/routes.txt"
  [ -s "$OUT/$project/new/routes.txt" ] || bad=1
  jq -c '.screenDiscovery | {kind, execution, declared, evidence}' "$OUT/$project/new/stdout.json"
  # snapshot.json and stdout.json name the run and its time.
  for file in routes.txt source-model.json expanded-model.json source-inputs.json graph.json report.json; do
    [ -e "$OUT/$project/old/$file" ] || [ -e "$OUT/$project/new/$file" ] || { echo "neither has $file"; continue; }
    if cmp "$OUT/$project/old/$file" "$OUT/$project/new/$file"; then echo "equal: $file"; else echo "DIFFERENT: $file"; bad=1; fi
  done
done

# An exploration has 30 seconds for all its processes: two at a time, as in the checks of a pull request.
cargo test --locked -p dui --no-fail-fast -- --skip exploration:: || bad=1
cargo test --locked -p dui --no-fail-fast -- exploration:: --test-threads=2 || bad=1
exit $bad
