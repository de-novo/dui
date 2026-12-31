set -eo pipefail
export DUI_CHROMIUM="$(command -v google-chrome)" DUI_OPEN_FRAMES="$RUNNER_TEMP/frames"
test -x "$DUI_CHROMIUM"
command -v ffmpeg || sudo apt-get install -y ffmpeg
(
  sed -n '/^        rustup target add/,/test "$(\.\/trunk --version)/p' .github/actions/setup-trunk/action.yml | sed 's/^        //' > "$RUNNER_TEMP/setup.sh"
  source "$RUNNER_TEMP/setup.sh"
  cp trunk "$RUNNER_TEMP/trunk"
)
export PATH="$RUNNER_TEMP:$PATH"
trunk --version
a=adapters/render-gpui
base=3f1ba863a7bc868f9cb64f23cabab3044adc7b5d
git cat-file -e "$base^{commit}" || git fetch --depth=1 origin "$base"
npm ci --prefix fixtures/large-router
npm run build --prefix fixtures/large-router
for version in before after; do
  if [ "$version" = before ]; then
    git restore --source="$base" -- "$a" crates/dui-layout crates/dui/src/viewer
  else
    git restore --source=HEAD -- "$a" crates/dui-layout crates/dui/src/viewer
  fi
  cargo run --locked -p dui-check -- gpui-web-build --viewer
  cp -r "$a/target/web" "$RUNNER_TEMP/$version"
  cargo build --locked -p dui
  cp target/debug/dui "$RUNNER_TEMP/dui-$version"
done
export DUI_OPEN_FRAMES="$RUNNER_TEMP/frames"
mkdir -p "$DUI_OPEN_FRAMES" "$RUNNER_TEMP/home"
run=$(HOME="$RUNNER_TEMP/home" target/debug/dui --offline map fixtures/large-router | jq -r .output)
for version in before after; do
  HOME="$RUNNER_TEMP/home" DUI_GPUI_WEB_DIR="$RUNNER_TEMP/$version" "$RUNNER_TEMP/dui-$version" --offline serve "$run" --viewer gpui --port 0 > "$RUNNER_TEMP/$version.log" 2>&1 &
  pid=$!
  for i in {1..60}; do grep -q '^http://127.0.0.1:' "$RUNNER_TEMP/$version.log" && break; sleep 1; done
  url=$(grep -m1 '^http://127.0.0.1:' "$RUNNER_TEMP/$version.log")
  if [ "$version" = before ]; then export BEFORE_URL="$url"; else export AFTER_URL="$url"; fi
done
v=crates/dui/src/chromium/replay_reference/viewer/open.rs
sed -i 's/^    requests: BTreeSet/    pub(super) requests: BTreeSet/' crates/dui/src/chromium/open_trace.rs
sed -i '/^fn complete(/,$d;s/from_millis(80)/from_millis(10)/' "$v"
git show "HEAD:$v" | sed -n '/^fn visit(/,/    page.call("Page.bringToFront"/p' |sed '/    page.call("Page.navigate"/i\    let start=Instant::now();' >> "$v"
cat >> "$v" <<'RS'
    let first=waiting_for(&mut page,run,"first ready card",|s|s["painted"].as_u64().unwrap_or(0)>0)?;
    println!("first ready ms {} cards {}",start.elapsed().as_millis(),first["cards"]);
    let shown=waiting_for(&mut page,run,"first live card",|s|s["live"].as_array().is_some_and(|items|items.iter().any(|item|item["number"].is_u64()&&item["painted"]==item["number"])))?;
    println!("first live ms {} cards {}",start.elapsed().as_millis(),shown["painted"]);
    frame(&mut page,frames,width,"first")?;
    let files=trace(&mut page)?.requests.iter().filter(|p|p.starts_with("/api/live/fonts?")&&!p.ends_with("index")).count();
    println!("local file requests {files}");
    Ok(())
}
#[test]
#[ignore]
fn timing()->Result<()>{
    for i in 0..5 {
        for name in ["BEFORE_URL","AFTER_URL"]{
            let url=local(&env::var(name)?)?;
            let server=server_at(&url).ok_or("server")?;
            let run=latest(&loopback::get(server,"/archive/runs.json","fetch")?.body)?;
            assert_eq!(run["followsServer"],true);
            let dir=PathBuf::from(env::var("DUI_OPEN_FRAMES")?).join(format!("{name}-{i}"));
            fs::create_dir_all(&dir)?;
            println!("pair {i} {name}");
            visit(&url,&run,Some(&dir),1440,920)?;
        }
    }
    Ok(())
}
RS
cargo test --locked -p dui --bin dui chromium::replay_reference::viewer::open::timing -- --ignored --exact --nocapture
