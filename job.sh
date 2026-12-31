set -eo pipefail
export DUI_CHROMIUM="$(command -v google-chrome)" DUI_GATES_OUT="$OUT/gates"
test -x "$DUI_CHROMIUM"
command -v ffmpeg || sudo apt-get install -y ffmpeg
(
  sed -n '/^        rustup target add/,/test "$(\.\/trunk --version)/p' .github/actions/setup-trunk/action.yml | sed 's/^        //' > "$RUNNER_TEMP/setup.sh"
  source "$RUNNER_TEMP/setup.sh"
  cp trunk "$RUNNER_TEMP/trunk"
)
export PATH="$RUNNER_TEMP:$PATH"
trunk --version
cargo run --locked -p dui-check -- gpui-web-build --viewer
wc -c adapters/render-gpui/target/web/*.wasm
gzip -9nc adapters/render-gpui/target/web/*.wasm | wc -c
cargo build --locked -p dui
npm ci --prefix adapters/render-gpui/fixtures/workspace
npm run build --prefix adapters/render-gpui/fixtures/workspace
g=crates/dui/src/chromium/replay_reference/viewer/gates
cat > "$RUNNER_TEMP/pinch.rs" <<'RS'
        let start=self.wait("pinch map",|s|s["zoom"].is_number())?["zoom"].as_f64().ok_or("zoom")?;
        self.page.call("Emulation.setTouchEmulationEnabled",json!({"enabled":true,"maxTouchPoints":5}))?;
        let x=f64::from(self.width)/2.;
        let y=f64::from(self.height)/2.;
        for (kind,d) in [("touchStart",30.),("touchMove",45.),("touchMove",60.)]{
            self.page.call("Input.dispatchTouchEvent",json!({"type":kind,"touchPoints":[{"x":x-d,"y":y,"id":1},{"x":x+d,"y":y,"id":2}]}))?;
            thread::sleep(Duration::from_millis(100));
        }
        self.page.call("Input.dispatchTouchEvent",json!({"type":"touchEnd","touchPoints":[]}))?;
        let end=self.wait("two finger zoom",|s|s["zoom"].as_f64().is_some_and(|z|z>start*1.1))?;
        result["pinch"]=json!([start,end["zoom"]]);
        self.page.call("Emulation.setTouchEmulationEnabled",json!({"enabled":false}))?;
        assert_eq!(controls::attr(self.page,"#status","aria-live")?.as_deref(),Some("polite"));
        assert_eq!(controls::attr(self.page,"#status","role")?.as_deref(),Some("status"));
        result["aria"]=controls::value(self.page,"#status","textContent")?;
        assert!(result["aria"].as_str().is_some_and(|s|s.contains("screens")));
RS
cat > "$RUNNER_TEMP/reopen.rs" <<'RS'
        self.select_thread(&added,id)?;
        self.page.click("#resolve",0)?;
        self.wait("reopened comment",|s|find(s,"id",id).is_some_and(|v|v["status"]=="open"))?;
        report["reopened"]=json!(true);
        self.page.click("#resolve",0)?;
        self.wait("resolved again",is_resolved)?;
RS
sed -i "/self.city(host.url()/r $RUNNER_TEMP/pinch.rs" "$g/journey.rs"
sed -i "/self.frame(\"live-comment\")/i REOPEN_PLACE" "$g/journey/comments.rs"
sed -i "/REOPEN_PLACE/r $RUNNER_TEMP/reopen.rs" "$g/journey/comments.rs"
sed -i '/REOPEN_PLACE/d' "$g/journey/comments.rs"
grep -q 'reopened comment' "$g/journey/comments.rs"
sha256sum "$g/journey.rs" "$g/journey/comments.rs"
cargo test --locked -p dui --bin dui chromium::replay_reference::viewer::gates::switch -- --ignored --exact --nocapture
