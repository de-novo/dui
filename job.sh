set -eo pipefail
exec 3>&1
exec >"$RUNNER_TEMP/build.log" 2>&1
stage=setup
trap 'echo "stage $stage exit $?" >&3' EXIT
test "$(git rev-parse HEAD)" = 8d4312c2910c0c2ed7c9776b0aea88ec8bc7f2b1
unset OUT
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
  stage=build-$version
  if [ "$version" = before ]; then
    git restore --source="$base" -- "$a" crates/dui-layout crates/dui/src/viewer apps/desktop/src/live.rs
    git diff --quiet "$base" -- "$a" crates/dui-layout crates/dui/src/viewer apps/desktop/src/live.rs
  else
    git restore --source=HEAD -- "$a" crates/dui-layout crates/dui/src/viewer apps/desktop/src/live.rs
    git diff --quiet HEAD -- "$a" crates/dui-layout crates/dui/src/viewer apps/desktop/src/live.rs
  fi
  cargo run --locked -p dui-check -- gpui-web-build --viewer
  cp -r "$a/target/web" "$RUNNER_TEMP/$version"
  cargo build --locked -p dui
  cp target/debug/dui "$RUNNER_TEMP/dui-$version"
done
export DUI_OPEN_FRAMES="$RUNNER_TEMP/frames"
mkdir -p "$DUI_OPEN_FRAMES"
for version in before after; do
  stage=map-$version
  home=$(mktemp -d "$RUNNER_TEMP/isolated.XXXXXX")
  run=$(HOME="$home" "$RUNNER_TEMP/dui-$version" --offline map fixtures/large-router | jq -er .output)
  jq -e '[.screens[]|select(.route=="/status" and .id=="route:/status")]|length==1' "$run/source-model.json"
  stage=serve-$version
  HOME="$home" DUI_GPUI_WEB_DIR="$RUNNER_TEMP/$version" "$RUNNER_TEMP/dui-$version" --offline serve "$run" --viewer gpui --port 0 > "$RUNNER_TEMP/$version.log" 2>&1 &
  pid=$!
  for i in {1..60}; do grep -q '^http://127.0.0.1:' "$RUNNER_TEMP/$version.log" && break; sleep 1; done
  url=$(grep -m1 '^http://127.0.0.1:' "$RUNNER_TEMP/$version.log")
  if [ "$version" = before ]; then export BEFORE_URL="$url"; else export AFTER_URL="$url"; fi
done
stage=harness
v=crates/dui/src/chromium/replay_reference/viewer/open.rs
sed -i 's/^    requests: BTreeSet/    pub(super) requests: BTreeSet/' crates/dui/src/chromium/open_trace.rs
sed -i '/^fn complete(/,$d;s/from_millis(80)/from_millis(10)/' "$v"
git show "HEAD:$v" | sed -n '/^fn visit(/,/    page.call("Page.bringToFront"/p' |sed '/    page.call("Page.navigate"/i\    let start=Instant::now();' >> "$v"
cat >> "$v" <<'RS'
    let first=waiting_for(&mut page,run,"initial",|s|s["painted"].as_u64().unwrap_or(0)>0)?;
    println!("METRIC initial {} {}",start.elapsed().as_millis(),first["cards"]);
    println!("METRIC phase focus");
    let find=page.node("#find")?;
    page.call("DOM.focus",json!({"nodeId":find}))?;
    println!("METRIC phase input");
    page.call("Input.insertText",json!({"text":"/status"}))?;
    waiting_for(&mut page,run,"filtered",|s|s["filter"]=="/status" && s["visible"]==1)?;
    println!("METRIC phase keyboard");
    page.key("Enter","Enter",13,"",0)?;
    let map=page.node("textarea")?;
    page.call("DOM.focus",json!({"nodeId":map}))?;
    let select=Instant::now();
    println!("METRIC phase arrow");
    page.key("ArrowRight","ArrowRight",39,"",0)?;
    waiting_for(&mut page,run,"selected",|s|s["selection"]["route"]=="/status" && s["selected"].is_u64())?;
    println!("METRIC selected {} {}",start.elapsed().as_millis(),select.elapsed().as_millis());
    println!("METRIC phase revision");
    let shown=waiting_for(&mut page,run,"painted",|s|{
        s["selection"]["route"]=="/status" && progress::revision(s,"/status").is_some_and(|r|
            r["number"].is_u64() && r["painted"]==r["number"] && matches!(r["condition"].as_str(),Some("current"|"incomplete")))
    })?;
    println!("METRIC target {} {}",start.elapsed().as_millis(),select.elapsed().as_millis());
    let revision=progress::revision(&shown,"/status").ok_or("missing revision")?;
    let number=revision["number"].as_u64().ok_or("missing number")?;
    let prefix=format!("/api/live/fonts?number={number}&slot=");
    let requests=&trace(&page)?.requests;
    let count=requests.iter().filter(|p|p.starts_with(&prefix)&&!p.ends_with("index")).count();
    println!("METRIC files {} {}",count,usize::from(revision["condition"]=="current"));
    println!("METRIC phase frame");
    frame(&mut page,frames,width,"target")?;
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
            println!("METRIC pair {i} {name}");
            visit(&url,&run,Some(&dir),1440,920)?;
        }
    }
    Ok(())
}
RS
sed -i '/let last = progress::summary/i\            let item=progress::revision(\&progress,"/status"); let condition=item.and_then(|r|r["condition"].as_str()).unwrap_or("absent"); println!("METRIC timeout {} {} {} {} {} {} {} {}",name,progress["visible"].as_u64().unwrap_or(0),usize::from(progress["filter"]=="/status"),usize::from(progress["selection"]["route"]=="/status"),condition,usize::from(item.is_some_and(|r|r["number"].is_u64())),usize::from(item.is_some_and(|r|r["painted"].is_u64())),progress["waiting"].as_u64().unwrap_or(0));' "$v"
stage=timing
cargo test --locked -p dui --bin dui chromium::replay_reference::viewer::open::timing -- --ignored --exact --nocapture 2>&1 | tee "$RUNNER_TEMP/timing.log" | grep -E '^METRIC (phase (focus|input|keyboard|arrow|revision|frame)|pair [0-4] (BEFORE_URL|AFTER_URL)|(target|initial|selected|files) [0-9]+ [0-9]+|timeout (initial|filtered|selected|painted) [0-9]+ [01] [01] [a-z-]+ [01] [01] [0-9]+)$' >&3
test "$(grep -c '^METRIC target ' "$RUNNER_TEMP/timing.log")" = 10
