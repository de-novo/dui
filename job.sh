export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 RUST_MIN_STACK=67108864 NEXT_TELEMETRY_DISABLED=1 CARGO_PROFILE_DEV_DEBUG=0
MAIN=08a7ffe10b5be0e2ef5dd13527f2ad9624f1dfaa; S=1dbd48edbe3a2697efa1b0e481f4d6d8c3d8f0f9; W=$(mktemp -d "$HOME/w.XXXXXX"); trap 'cd "$HOME"; for p in $(cat "$W/servers" 2>/dev/null); do kill -- "-$p" 2>/dev/null || true; done; rm -rf "${W:?}"' EXIT
( git clone -q https://github.com/arhamkhnz/next-shadcn-admin-dashboard.git "$W/app"; cd "$W/app"; git checkout -q 9a84df667f3b8f9e9bc5d150555f2fc83d8a5637; { if [ -f pnpm-lock.yaml ]; then npx --yes pnpm@10 install --frozen-lockfile --ignore-scripts; else npm ci --ignore-scripts --no-audit --no-fund; fi; } > "$OUT/npm.txt" 2>&1; echo "app ready" ) & A=$!
cat > "$W/note.py" <<'N'
# Measuring only: one line for each run of a page with its CPU time.
p='crates/dui/src/browserless_expand/prepare/layout_bridge/round.rs'; s=open(p).read()
a='        let mut reads = measurement_read_evidence(&run.output);\n'; assert s.count(a)==1
open(p,'w').write(s.replace(a,'        eprintln!("TRIAL {} {} {} {}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |it| it.as_millis()), self.component, executor_cpu_ms, if self.stays_open { "later-state" } else { "run" });\n'+a))
now='std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |it| it.as_millis())'
s=open(p).read(); a='        self.report.converged = laid_out.refuted.is_none();\n'; assert s.count(a)==1
open(p,'w').write(s.replace(a,'        eprintln!("OPENSTATE {} {} rounds {} converged {} containers {} undecided {} refuted {:?}", '+now+', self.component, laid_out.expansion.fixed_point.rounds, laid_out.expansion.fixed_point.converged, laid_out.expansion.fixed_point.sizes_by_place.len(), laid_out.expansion.fixed_point.expanded.report.built_css_cascade.undecided_container_rules.len(), laid_out.refuted);\n'+a))
p='crates/dui/src/browserless_expand/prepare/follow.rs'; s=open(p).read(); a='                    refuted = why.is_some();\n'; assert s.count(a)==1
open(p,'w').write(s.replace(a,'                    eprintln!("WHY {} {} opening {opening} {why:?}", '+now+', self.request.component);\n'+a))
s=open(p).read(); a='        let expanded = match expanded.transpose() {\n'; assert s.count(a)==1
open(p,'w').write(s.replace(a,'        eprintln!("DRAWN {} {} {times}", '+now+', self.request.component);\n'+a))
p='crates/dui/src/browserless_expand/prepare/layout_bridge/round.rs'; s=open(p).read(); a='        let known = expansion.fixed_point.layout.take();\n'; assert s.count(a)==1
open(p,'w').write(s.replace(a,'        eprintln!("ROUND {} {} round {round} from {taken_from:?} started {} sizes {} undecided {} passes {}", '+now+', self.component, self.start.is_some(), expansion.fixed_point.sizes_by_place.len(), expansion.fixed_point.expanded.report.built_css_cascade.undecided_container_rules.len(), expansion.fixed_point.rounds);\n'+a))
import os
p='crates/dui/src/browserless_expand/prepare/round_expansion.rs'; s=open(p).read(); a='            fixed_point = expand_without_bars(fonts, model, options, expand, fixed_point)?;\n'
if a in s:
    open(p,'w').write(s.replace(a,'            let (was, open) = (fixed_point.sizes_by_place.len(), fixed_point.expanded.report.built_css_cascade.undecided_container_rules.len());\n'+a+'            eprintln!("SEARCH {} {} sizes {was} to {} undecided {open} to {}", '+now+', options.component, fixed_point.sizes_by_place.len(), fixed_point.expanded.report.built_css_cascade.undecided_container_rules.len());\n'))

# Measuring only: each live answer, with its passes and time.
now='std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |it| it.as_millis())'
def sub(p,a,b):
    s=open(p).read(); assert s.count(a)==1,(p,a); open(p,'w').write(s.replace(a,b))
B='crates/dui/src/browserless_expand/'
p=B+'live_snapshots.rs'
a='''    let ContainerFixedPointExpansion {
        mut expanded,
        layout,
        mut times,
        ..
    } = tools
        .pages
        .containers
        .expand(fonts, &converted, options)
        .ok()?;
'''
sub(p,a,'''    let note_since = Instant::now();
    let whole = tools
        .pages
        .containers
        .expand(fonts, &converted, options)
        .ok()?;
    eprintln!("PASSES {} {component} passes {} converged {} sizes {} undecided {} ms {} times {:?}", '''+now+''', whole.rounds, whole.converged, whole.sizes_by_place.len(), whole.expanded.report.built_css_cascade.undecided_container_rules.len(), note_since.elapsed().as_millis(), whole.layout_error);
    let ContainerFixedPointExpansion {
        mut expanded,
        layout,
        mut times,
        ..
    } = whole;
''')
p=B+'prepare/live_replies.rs'
sub(p,'''        self.routes.resolve(snapshot)?;
        self.replies.reply(snapshot, self.compact_retry, || {
''','''        self.routes.resolve(snapshot)?;
        let note_since = std::time::Instant::now();
        let note_asked = self.replies.known(snapshot).is_some();
        let note_what = format!("rectangle {} path {} probeTexts {} initial {} targets {}", snapshot["rectangle"], snapshot["rectanglePath"], snapshot.get("probeTexts").is_some(), snapshot["initialIntersection"], snapshot["targets"].as_array().map_or(0, Vec::len));
        let note_page = self.context.base_url.clone();
        let note_reply = self.replies.reply(snapshot, self.compact_retry, || {
''')
s=open(p).read(); a='''                ..laid_out
            })
        })
    }
'''; assert s.count(a)==1
open(p,'w').write(s.replace(a,'''                ..laid_out
            })
        });
        eprintln!("ANSWER {} {note_page} {note_what} again {note_asked} given {} ms {}", '''+now+''', note_reply.is_some(), note_since.elapsed().as_millis());
        note_reply
    }
'''))
p=B+'prepare/open_layout.rs'
sub(p,'''            if !self.has_heard {
                return repeated.known(snapshot);
''','''            if !self.has_heard {
                eprintln!("TOLD {} {} rectangle {} known {}", '''+now+''', self.context.base_url, snapshot["rectangle"], repeated.known(snapshot).is_some());
                return repeated.known(snapshot);
''')
sub(p,'''            self.work.refused = Some(limit);
''','''            self.work.refused = Some(limit);
            eprintln!("REFUSED {} {} {limit} rectangle {} path {}", '''+now+''', self.context.base_url, snapshot["rectangle"], snapshot["rectanglePath"]);
''')

# Measuring only: the parts of each live answer.
p='crates/dui/src/browserless_expand/live_snapshots.rs'; s=open(p).read()
def sub(a,b):
    global s; assert s.count(a)==1,a; s=s.replace(a,b)
sub('''    validate_shadow_boundaries(snapshot).ok()?;
    let mut files = FilesRead::default();
''','''    let split_start = Instant::now();
    validate_shadow_boundaries(snapshot).ok()?;
    let mut files = FilesRead::default();
''')
sub('    let note_since = Instant::now();\n','    let split_model = split_start.elapsed().as_millis();\n    let note_since = Instant::now();\n')
sub('    // This snapshot is never published, so its nodes can be annotated in place.\n','    let split_expand = note_since.elapsed().as_millis();\n    let split_steps = serde_json::to_string(&times).unwrap_or_default();\n    let split_after = Instant::now();\n    // This snapshot is never published, so its nodes can be annotated in place.\n')
sub('    // Without a layout, or with other images in it, the answer needs one of its own.\n','    let split_pictures = split_after.elapsed().as_millis();\n    // Without a layout, or with other images in it, the answer needs one of its own.\n')
sub('    if own_layout {\n        times.add(Step::Layout, since);\n    }\n','''    if own_layout {
        times.add(Step::Layout, since);
    }
    eprintln!("SPLIT {} {component} model {split_model} expand {split_expand} pictures {split_pictures} lookup {} own_layout {own_layout} steps {split_steps}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |it| it.as_millis()), since.elapsed().as_millis());
''')
open(p,'w').write(s)
p='crates/dui/src/browserless_expand/prepare/live_replies.rs'; s=open(p).read()
sub('        let note_page = self.context.base_url.clone();\n','''        let note_page = self.context.base_url.clone();
        let mut note_rest = snapshot.clone();
        note_rest["rectanglePath"] = Value::Null;
        let note_hash = format!("{:02x?}", &Sha256::digest(serde_json::to_vec(&note_rest).unwrap_or_default())[..4]).replace(", ", "");
''')
sub('eprintln!("ANSWER {} {note_page} {note_what}','eprintln!("ANSWER {} {note_page} doc {note_hash} {note_what}')
open(p,'w').write(s)

N
for i in 1 2 3 4 5; do git -c http.version=HTTP/1.1 fetch -q --depth 5 https://github.com/de-novo/dui.git $MAIN $S && break; sleep 5; done
for v in "before $MAIN" "after $S"; do set -- $v; git checkout -q -f "$2"; python3 "$W/note.py"; cargo build --release --locked -p dui 2>&1 | tail -1; cp target/release/dui "$W/dui-$1"; done
wait $A
# First the live viewer on one card, main against this commit: next dev, dui serve --server, three saves of two texts.
mkdir -p "$W/live/app" "$W/live/web"; echo x > "$W/live/web/index.html"; echo x > "$W/live/web/a.wasm"; ( cd "$W/app"; tar cf - --exclude=./node_modules --exclude=./.next . ) | tar xf - -C "$W/live/app"; cp -al "$W/app/node_modules" "$W/live/app/node_modules"
base64 -d > "$W/live/live.py" <<'LIVE'
IiIibGl2ZS5weSBMQUJFTCBEVUkgUlVOIEhPTUUgV0VCIEFQUCBTRVJWRVJfUE9SVCBQT1JUIFdJ
RFRIIEhFSUdIVCBTQ1JFRU46IHdoYXQgZHVpIHNlcnZlIGdpdmVzIGl0cyB2aWV3ZXIgZm9yIG9u
ZSBjYXJkLgpTZWNvbmRzIGZyb20gdGhlIHN0YXJ0IG9mIGR1aSBzZXJ2ZSwgdGhlbiBmcm9tIGVh
Y2ggc2F2ZWQgdGV4dC4gQXNrcyBhcyB0aGUgdmlld2VyIGRvZXM6IHRoZSBuZXdlc3Qgc3RhdGUs
IHRoZW4gaXRzIG1vZGVsLiIiIgppbXBvcnQganNvbixvcyxyZSxzaWduYWwsc3VicHJvY2Vzcyxz
eXMsdGltZSx1cmxsaWIuZXJyb3IsdXJsbGliLnBhcnNlLHVybGxpYi5yZXF1ZXN0CmxhYmVsLGR1
aSxydW4saG9tZSx3ZWIsYXBwLG9yaWdpbixwb3J0LHdpZHRoLGhlaWdodCxzY3JlZW49c3lzLmFy
Z3ZbMTpdCmVudj1kaWN0KG9zLmVudmlyb24sSE9NRT1ob21lLERVSV9HUFVJX1dFQl9ESVI9d2Vi
KQpDPWFwcCsnL3NyYy9hcHAvKG1haW4pL2Rhc2hib2FyZC8obGVnYWN5KS9kZWZhdWx0LXYxL19j
b21wb25lbnRzLycKU0FWRVM9WyhDKydjaGFydC1hcmVhLWludGVyYWN0aXZlLnRzeCcsJ1RvdGFs
IFZpc2l0b3JzJyldCmJhc2U9ZidodHRwOi8vMTI3LjAuMC4xOntwb3J0fScKZGVmIGdldChwYXRo
KToKICAgIHE9dXJsbGliLnJlcXVlc3QuUmVxdWVzdChiYXNlK3BhdGgsaGVhZGVycz17J09yaWdp
bic6YmFzZX0pOyByZXR1cm4gdXJsbGliLnJlcXVlc3QudXJsb3BlbihxLHRpbWVvdXQ9NzApLnJl
YWQoKS5kZWNvZGUoKQp0MD10aW1lLnRpbWUoKTsgbG9nPW9wZW4oZid7aG9tZX0vc2VydmUubG9n
JywndycpCnA9c3VicHJvY2Vzcy5Qb3BlbihbZHVpLCdzZXJ2ZScscnVuLCctLXBvcnQnLHBvcnQs
Jy0tc2VydmVyJyxvcmlnaW5dLGVudj1lbnYsY3dkPWFwcCxzdGRvdXQ9bG9nLHN0ZGVycj1zdWJw
cm9jZXNzLlNURE9VVCxzdGFydF9uZXdfc2Vzc2lvbj1UcnVlKQprZXB0PXt9OyBzZWVuPVtdOyBz
dGF0ZT17fTsgc2luY2U9JycKZGVmIGhlYXIoKToKICAgICIiIk9uZSBhbnN3ZXIuIEEgY2hhbmdl
ZCBjYXJkIGlzIG5vdGVkIHdpdGggaXRzIG1vZGVsLiIiIgogICAgZ2xvYmFsIHNpbmNlCiAgICBh
PWpzb24ubG9hZHMoZ2V0KGYnL2FwaS9saXZlP3J1bj17dXJsbGliLnBhcnNlLnF1b3RlKGtleSxz
YWZlPSIiKX0md2lkdGg9e3dpZHRofSZoZWlnaHQ9e2hlaWdodH0mc2NyZWVuPXt1cmxsaWIucGFy
c2UucXVvdGUoc2NyZWVuLHNhZmU9IiIpfXtzaW5jZX0nKSk7IHNpbmNlPWYiJnNpbmNlPXthWydy
ZXZpc2lvbiddfSIKICAgIG5vdz10aW1lLnRpbWUoKQogICAgZm9yIHMgaW4gYVsnc2NyZWVucydd
OgogICAgICAgIG9sZD1zdGF0ZS5nZXQoc1snc2NyZWVuJ10pOyBzdGF0ZVtzWydzY3JlZW4nXV09
cwogICAgICAgIGlmIHNbJ3NjcmVlbiddIT1zY3JlZW46IGNvbnRpbnVlCiAgICAgICAgbj0ocy5n
ZXQoJ3BpY3R1cmUnKSBvciB7fSkuZ2V0KCdudW1iZXInKTsgbz0oKG9sZCBvciB7fSkuZ2V0KCdw
aWN0dXJlJykgb3Ige30pLmdldCgnbnVtYmVyJykKICAgICAgICBpZiBvbGQgYW5kIG49PW8gYW5k
IG9sZFsnY29uZGl0aW9uJ109PXNbJ2NvbmRpdGlvbiddOiBjb250aW51ZQogICAgICAgIGU9ZGlj
dChhdD1ub3csY29uZGl0aW9uPXNbJ2NvbmRpdGlvbiddLHJlYXNvbj0ocy5nZXQoJ3JlYXNvbicp
IG9yICcnKVs6MTIwXSxudW1iZXI9bikKICAgICAgICBpZiBuIGlzIG5vdCBOb25lIGFuZCBuIT1v
OgogICAgICAgICAgICB0cnk6IG09Z2V0KGYnL2FwaS9saXZlL21vZGVsP251bWJlcj17bn0mcnVu
PXt1cmxsaWIucGFyc2UucXVvdGUoa2V5LHNhZmU9IiIpfSZ3aWR0aD17d2lkdGh9JmhlaWdodD17
aGVpZ2h0fSZzY3JlZW49e3VybGxpYi5wYXJzZS5xdW90ZShzY3JlZW4sc2FmZT0iIil9JykKICAg
ICAgICAgICAgZXhjZXB0IHVybGxpYi5lcnJvci5IVFRQRXJyb3IgYXMgZXJyb3I6IG09Jyc7IGVb
J3JlYXNvbiddKz1mJyBtb2RlbCB7ZXJyb3IuY29kZX0nCiAgICAgICAgICAgIGUudXBkYXRlKG1v
ZGVsPW0sdW5kZWNpZGVkPW0uY291bnQoJ3F1ZXJ5IGNvbnRhaW5lciBjb250ZW50LWJveCcpLGVs
ZW1lbnRzPW0uY291bnQoJyJ0YWciOicpLGNoYXJ0PSdyZWNoYXJ0cy1zdXJmYWNlJyBpbiBtLHN0
ZXBzPShzWydwaWN0dXJlJ10uZ2V0KCd0aW1lcycpIG9yIHt9KS5nZXQoJ3N0ZXBzJykpCiAgICAg
ICAgZWxpZiBzZWVuOiBlLnVwZGF0ZSh7azpzZWVuWy0xXS5nZXQoaykgZm9yIGsgaW4gKCdtb2Rl
bCcsJ3VuZGVjaWRlZCcsJ2VsZW1lbnRzJywnY2hhcnQnKX0pCiAgICAgICAgc2Vlbi5hcHBlbmQo
ZSkKZGVmIGxpbmUoZSxzdGFydCk6IHJldHVybiBmIntlWydhdCddLXN0YXJ0Oi4xZn1zIHtlWydj
b25kaXRpb24nXX0gcGljdHVyZSB7ZVsnbnVtYmVyJ119IHVuZGVjaWRlZCB7ZS5nZXQoJ3VuZGVj
aWRlZCcpfSBlbGVtZW50cyB7ZS5nZXQoJ2VsZW1lbnRzJyl9IGNoYXJ0IHtlLmdldCgnY2hhcnQn
KX0ge2VbJ3JlYXNvbiddfSIucnN0cmlwKCkKZGVmIHVudGlsKHRlc3QsbGltaXQpOgogICAgZW5k
PXRpbWUudGltZSgpK2xpbWl0CiAgICB3aGlsZSB0aW1lLnRpbWUoKTxlbmQ6CiAgICAgICAgaGVh
cigpCiAgICAgICAgaWYgc2VlbiBhbmQgdGVzdChzZWVuWy0xXSk6IHJldHVybiBUcnVlCiAgICBy
ZXR1cm4gRmFsc2UKZGVmIHNob3cod2hhdCxzdGFydCxmcm0pOgogICAgZm9yIGUgaW4gc2Vlbltm
cm06XTogcHJpbnQoJ1NURVAnLGxhYmVsLHdoYXQsbGluZShlLHN0YXJ0KSxmbHVzaD1UcnVlKQp0
cnk6CiAgICB3aGlsZSBUcnVlOgogICAgICAgIHRyeToga2V5PWpzb24ubG9hZHMoZ2V0KCcvYXJj
aGl2ZS9ydW5zLmpzb24nKSlbMF1bJ2tleSddOyBicmVhawogICAgICAgIGV4Y2VwdCBPU0Vycm9y
OgogICAgICAgICAgICBpZiBwLnBvbGwoKSBpcyBub3QgTm9uZSBvciB0aW1lLnRpbWUoKS10MD42
MDogc3lzLmV4aXQoJ2R1aSBzZXJ2ZSBlbmRlZDogJytvcGVuKGxvZy5uYW1lKS5yZWFkKClbLTUw
MDpdKQogICAgICAgICAgICB0aW1lLnNsZWVwKC4wNSkKICAgIG9rPXVudGlsKGxhbWJkYSBlOmVb
J2NvbmRpdGlvbiddIGluKCdjdXJyZW50JywnZmFpbGVkJykgYW5kIGVbJ251bWJlciddIGlzIG5v
dCBOb25lLDI0MCkKICAgIHNob3coJ29wZW4nLHQwLDApCiAgICBmaXJzdD1uZXh0KChlIGZvciBl
IGluIHNlZW4gaWYgZVsnbnVtYmVyJ10gaXMgbm90IE5vbmUpLE5vbmUpOyBmdWxsPVtlIGZvciBl
IGluIHNlZW4gaWYgZVsnY29uZGl0aW9uJ109PSdjdXJyZW50J10KICAgIGVhcmx5PVtlIGZvciBl
IGluIHNlZW4gaWYgZVsnY29uZGl0aW9uJ109PSdjdXJyZW50JyBhbmQgZVsnbnVtYmVyJ10hPXNl
ZW5bLTFdWydudW1iZXInXV0KICAgIHByaW50KCdPUEVOJyxsYWJlbCwnZmlyc3QgcGljdHVyZScs
ZiJ7Zmlyc3RbJ2F0J10tdDA6LjFmfSIgaWYgZmlyc3QgZWxzZSBOb25lLCdjdXJyZW50JyxmIntm
dWxsWzBdWydhdCddLXQwOi4xZn0iIGlmIGZ1bGwgZWxzZSBOb25lLCd1bmRlY2lkZWQgYXQgdGhl
IGVuZCcsc2VlblstMV0uZ2V0KCd1bmRlY2lkZWQnKSwnY2FsbGVkIGN1cnJlbnQgYmVmb3JlIHRo
ZSBsYXN0IHBpY3R1cmUnLGxlbihlYXJseSksZmx1c2g9VHJ1ZSkKICAgIHBhdGgsd29yZHM9U0FW
RVNbMF07IGtlcHRbcGF0aF09b3BlbihwYXRoKS5yZWFkKCk7IGFzc2VydCBrZXB0W3BhdGhdLmNv
dW50KHdvcmRzKT09MQogICAgZGVmIHJlc3QoKToKICAgICAgICAiIiJUaGUgcGFnZSBpcyBjdXJy
ZW50IGFuZCBub3RoaW5nIG9mIHRoZSBjYXJkIGNoYW5nZWQgZm9yIDEyIHMuIiIiCiAgICAgICAg
ZW5kPXRpbWUudGltZSgpKzE1MAogICAgICAgIHdoaWxlIHRpbWUudGltZSgpPGVuZDoKICAgICAg
ICAgICAgaGVhcigpCiAgICAgICAgICAgIGlmIHNlZW5bLTFdWydjb25kaXRpb24nXT09J2N1cnJl
bnQnIGFuZCB0aW1lLnRpbWUoKS1zZWVuWy0xXVsnYXQnXT4xMjogcmV0dXJuIFRydWUKICAgICAg
ICByZXR1cm4gRmFsc2UKICAgIGRlZiBzYXZlKHdoZW4sbmV3KToKICAgICAgICBmcm09bGVuKHNl
ZW4pOyBzdGFydD10aW1lLnRpbWUoKTsgb3BlbihwYXRoLCd3Jykud3JpdGUoa2VwdFtwYXRoXS5y
ZXBsYWNlKHdvcmRzLG5ldykpCiAgICAgICAgdGhlcmU9dW50aWwobGFtYmRhIGU6bmV3IGluIChl
LmdldCgnbW9kZWwnKSBvciAnJyksMTUwKTsgc2hvd249dGltZS50aW1lKCktc3RhcnQKICAgICAg
ICBzaG93KHdoZW4sc3RhcnQsZnJtKTsgbG9nLmZsdXNoKCkKICAgICAgICBydW5zPVtsLnNwbGl0
KCkgZm9yIGwgaW4gb3Blbihsb2cubmFtZSkgaWYgbC5zdGFydHN3aXRoKCdUUklBTCAnKSBhbmQg
Jy9kZWZhdWx0LXYxJyBpbiBsXQogICAgICAgIGZvciBsIGluIG9wZW4obG9nLm5hbWUpOgogICAg
ICAgICAgICB3PWwuc3BsaXQoJyAnLDIpCiAgICAgICAgICAgIGlmIHdbMF0gaW4gKCdXSFknLCdP
UEVOU1RBVEUnLCdEUkFXTicsJ1RSSUFMJywnUk9VTkQnLCdTRUFSQ0gnKSBhbmQgJy9kZWZhdWx0
LXYxIycgaW4gbCBhbmQgc3RhcnQqMTAwMC0xMjAwMDw9aW50KHdbMV0pPD0oc3RhcnQrc2hvd24r
MykqMTAwMDogcHJpbnQoJ05PVEUnLGxhYmVsLHdoZW4sd1swXSxmJ3tpbnQod1sxXSkvMTAwMC1z
dGFydDouMWZ9cycsd1syXS5zdHJpcCgpWzo5MDBdLGZsdXNoPVRydWUpCiAgICAgICAgYmV0d2Vl
bj1bbCBmb3IgbCBpbiBydW5zIGlmIHN0YXJ0KjEwMDA8PWludChsWzFdKTw9KHN0YXJ0K3Nob3du
KSoxMDAwXQogICAgICAgIHByaW50KCdMQVRFJyxsYWJlbCx3aGVuLCduZXcgdGV4dCcsZid7c2hv
d246LjFmfScgaWYgdGhlcmUgZWxzZSBOb25lLCdjb25kaXRpb24gYmVmb3JlJyxzZWVuW2ZybS0x
XVsnY29uZGl0aW9uJ10sZiJzaW5jZSB7c3RhcnQtc2Vlbltmcm0tMV1bJ2F0J106LjFmfXMiLCd0
aGVuJyxbbFs0XSsnICcrbFszXSBmb3IgbCBpbiBiZXR3ZWVuXSwnaGlnaGVzdCBjcHVNcycsbWF4
KFtpbnQobFszXSkgZm9yIGwgaW4gcnVucyBpZiBsWzNdLmlzZGlnaXQoKV0sZGVmYXVsdD1Ob25l
KSxmbHVzaD1UcnVlKQogICAgIyBFYWNoIHNhdmUgY29tZXMgc29tZSBzZWNvbmRzIGFmdGVyIHRo
ZSBvcGVuZWQgcGFnZSBiZWdhbiB0byBjb21wdXRlLgogICAgZm9yIGksd2FpdCBpbiBlbnVtZXJh
dGUoKDEsNCwyMCwyLDUsMyksMSk6CiAgICAgICAgaWYgdGltZS50aW1lKCktdDA+NTAwOiBicmVh
awogICAgICAgIHVudGlsKGxhbWJkYSBlOmVbJ2NvbmRpdGlvbiddPT0nY3VycmVudCcsOTApOyBh
dD1uZXh0KGVbJ2F0J10gZm9yIGUgaW4gcmV2ZXJzZWQoc2VlbikgaWYgZVsnY29uZGl0aW9uJ109
PSdjdXJyZW50JykKICAgICAgICBlbmQ9YXQrd2FpdAogICAgICAgIHRpbWUuc2xlZXAobWF4KDAs
ZW5kLXRpbWUudGltZSgpKSk7IHNhdmUoZid7aX0uIHt3YWl0fXMgYWZ0ZXIgY3VycmVudCcsZidT
YXZlZCB3b3JkcyB7aX0nKQogICAgICAgIHVudGlsKGxhbWJkYSBlOmVbJ2NvbmRpdGlvbiddPT0n
Y3VycmVudCcgYW5kIHRpbWUudGltZSgpLWVbJ2F0J10+MS41LDYwKQogICAgICAgIHByaW50KCdF
TkQnLGxhYmVsLGksbGluZShzZWVuWy0xXSx0MCksZmx1c2g9VHJ1ZSkKZmluYWxseToKICAgIGZv
ciBmLHMgaW4ga2VwdC5pdGVtcygpOiBvcGVuKGYsJ3cnKS53cml0ZShzKQogICAgb3Mua2lsbHBn
KHAucGlkLHNpZ25hbC5TSUdURVJNKTsgcC53YWl0KDIwKQo=
LIVE
( cd "$W/live/app"; export BROWSER=none; mkdir -p "$W/live/m"; HOME=$W/live/m "$W/dui-before" map . > "$OUT/live-map.txt" 2>&1 || tail -3 "$OUT/live-map.txt"; R=$(dirname "$(ls -t "$W"/live/m/.dui/projects/*/runs/*/source-model.json | head -1)")
S1=$(python3 -c "import json;print([s['id'] for s in json.load(open('$R/source-model.json'))['screens'] if s['id'].endswith('/dashboard/default-v1')][0])"); echo "live screen $S1"; nproc; grep -m1 "model name" /proc/cpuinfo
setsid npx next dev -p 23817 > "$OUT/dev.txt" 2>&1 & N=$!; echo $N >> "$W/servers"; for i in $(seq 90); do curl -s -o /dev/null -m 90 http://localhost:23817/dashboard/default-v1 && break; sleep 1; done; n=0
for r in 0 1 2 3 4 5; do for s in "1440 920"; do for v in $([ $((r % 2)) = 0 ] && echo after before || echo before after); do
  [ $r = 0 ] && [ $n = 1 ] && continue # round 0 is one session: it checks the tool and warms the server
  n=$((n+1)); H=$W/live/h$n; cp -a "$W/live/m" "$H"; echo "cache before the start: $(ls "$H/.dui/cache" 2>/dev/null | tr "\n" " ")"; rm -rf "${H:?}/.dui/cache"; Q=${R/"$W/live/m"/"$H"}
  timeout 900 python3 -I "$W/live/live.py" "$v ${s/ /x} round $r" "$W/dui-$v" "$Q" "$H" "$W/live/web" "$PWD" http://localhost:23817 $((23900+n)) $s "$S1" > "$W/live/last.txt" 2>&1 || echo "live failed $v $s $r"; cat "$W/live/last.txt"; grep -E "^(TRIAL|ROUND|SEARCH|OPENSTATE|WHY|DRAWN|PASSES|SPLIT|ANSWER|TOLD|REFUSED) .*/default-v1" "$H/serve.log" > "$OUT/s$n-$v.txt"; rm -rf "$H"; cp "$W/live/last.txt" "$OUT/n$n.txt"
  if [ $n = 1 ] && { ! grep -q "^OPEN .*first picture [0-9]" "$W/live/last.txt" || [ "$(grep -c "^LATE .*new text [0-9]" "$W/live/last.txt")" -lt 4 ]; }; then echo "THE TOOL IS NOT RIGHT, stop"; kill -TERM -- -$N; exit 1; fi
done; done; done; kill -TERM -- -$N || true ) 2>&1 | tee "$OUT/live.txt"
