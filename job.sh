set +e; set -uo pipefail; rc=0
git fetch -q --depth=1 https://github.com/de-novo/dui.git a84c703c13c77bcba1f180e3c27fc1237f7ca83d && git checkout -q -f --detach FETCH_HEAD || exit 1; git log -1 --oneline
part(){ echo "== $1"; }
part packages; sudo apt-get update -q >/dev/null; sudo apt-get install -y -q --no-install-recommends build-essential fonts-dejavu-core fonts-liberation pkg-config libfontconfig-dev libwayland-dev libxkbcommon-dev libxcb1-dev libxkbcommon-x11-dev libvulkan1 mesa-vulkan-drivers 2>&1 | tail -n 1
part release; cargo build --release --locked -p dui 2>&1 | tail -n 2; [ "${PIPESTATUS[0]}" = 0 ] || rc=1; cp target/release/dui "$OUT/dui-new" && strip "$OUT/dui-new"
part film; (
set +e; set -uo pipefail; new=$(git rev-parse HEAD); main=7426a56d84ffff00756345638622cf263a133224
Q=$HOME/.cache/dui-save-sync-parts; mkdir -p $Q/apps $Q/bin
( command -v google-chrome-stable >/dev/null || { curl -fsSL -o /tmp/chrome.deb https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb && sudo apt-get install -y -q /tmp/chrome.deb; } ) > "$OUT/chrome.txt" 2>&1 &
( cd $Q/apps; git init -q shadcn-vue-admin; cd shadcn-vue-admin; git fetch -q --depth 1 https://github.com/Whbbit1999/shadcn-vue-admin.git 8979c8e0b454b72071dde2d5d304e917ac142234 && git checkout -q FETCH_HEAD && npx -y pnpm@11.28.11 install --frozen-lockfile ) > "$OUT/app.txt" 2>&1 &
t=$(mktemp -d); (cd "$t" && curl -fsSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o trunk.tar.gz && echo '26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  trunk.tar.gz' | sha256sum -c - && tar -xzf trunk.tar.gz trunk) || exit 1
PATH="$t:$PATH" cargo run --locked -p dui-check -- gpui-web-build --viewer > "$OUT/web.txt" 2>&1 || { tail -30 "$OUT/web.txt"; exit 1; }
cp -r adapters/render-gpui/target/web $Q/bin/web
build(){ git cat-file -e $1 2>/dev/null || git fetch -q --depth=1 https://github.com/de-novo/dui.git $1; git checkout -q -f --detach $1; cargo build --release --locked -p dui 2>&1 | tail -n 1; cp target/release/dui $Q/bin/dui-$2; }
cp target/release/dui $Q/bin/dui-new; build $main main; cp $Q/bin/dui-main "$OUT/dui-main"; strip "$OUT/dui-main"; git checkout -q -f --detach $new; cargo build --locked --manifest-path apps/desktop/Cargo.toml 2>&1 | tail -n 1; cp apps/desktop/target/debug/dui-desktop $Q/bin/; cp $Q/bin/dui-desktop "$OUT/"; strip "$OUT/dui-desktop"; wait; tail -3 "$OUT/app.txt"; google-chrome-stable --version
base64 -d > $Q/film-fresh.js <<'B'
Ly8gVGhlIHJlYWwgYnJvd3NlciB2aWV3ZXIgd2hpbGUgc29tZWJvZHkgc2F2ZXMgdGhlIG9wZW4g
c2NyZWVuLiBhcmdzOiBXeEggcG9ydCBvdXQgOyBlbnYgRFVJIFdFQgovLyBXcml0ZXMgZnJhbWVz
IE5OTk4uanBnLCB0aW1lcy5qc29uIChzYXZlcywgZnJhbWVzLCB3aGF0IHRoZSBjYXJkIHNheXMp
IGFuZCBzdGlsbHMuCmNvbnN0IGZzPXJlcXVpcmUoJ2ZzJyksb3M9cmVxdWlyZSgnb3MnKSxjcD1y
ZXF1aXJlKCdjaGlsZF9wcm9jZXNzJyk7CmNvbnN0IFssLHNpemUscG9ydCxvdXRdPXByb2Nlc3Mu
YXJndixbVyxIaF09c2l6ZS5zcGxpdCgneCcpLm1hcChOdW1iZXIpLFA9b3MuaG9tZWRpcigpKycv
LmNhY2hlL2R1aS1zYXZlLXN5bmMtcGFydHMnLGFwcD1QKycvYXBwcy9zaGFkY24tdnVlLWFkbWlu
Jyxob21lPVArJy9hcHBob21lcy9maWxtLXZ1ZScsc2NyZWVuPScvaGVscC1jZW50ZXInOwpjb25z
dCBmPWFwcCsnL3NyYy9wYWdlcy9oZWxwLWNlbnRlci52dWUnLGZpbmQ9J3RpdGxlPSJIZWxwIENl
bnRlciInLG9yaWc9ZnMucmVhZEZpbGVTeW5jKGYsJ3V0ZjgnKS5yZXBsYWNlKC90aXRsZT0iU2F2
ZSBcZCIvLGZpbmQpO2lmKG9yaWcuc3BsaXQoZmluZCkubGVuZ3RoIT09Mil0aHJvdyAndGV4dCc7
CmZzLnJtU3luYyhvdXQse3JlY3Vyc2l2ZTp0cnVlLGZvcmNlOnRydWV9KTtmcy5ta2RpclN5bmMo
b3V0LHtyZWN1cnNpdmU6dHJ1ZX0pO2ZzLm1rZGlyU3luYyhob21lLHtyZWN1cnNpdmU6dHJ1ZX0p
O2ZzLndyaXRlRmlsZVN5bmMoZixvcmlnKTsKY29uc3Qgc2xlZXA9bXM9Pm5ldyBQcm9taXNlKHI9
PnNldFRpbWVvdXQocixtcykpLGVudj17Li4ucHJvY2Vzcy5lbnYsSE9NRTpob21lLEJST1dTRVI6
J25vbmUnLERVSV9HUFVJX1dFQl9ESVI6cHJvY2Vzcy5lbnYuV0VCfTtkZWxldGUgZW52LkNJOwpj
b25zdCBraWRzPVtdLHByb2Y9ZnMubWtkdGVtcFN5bmMoUCsnL2Nocm9tZS0nKSxzdGFydD0oYyxh
LG89e30pPT57Y29uc3Qgaz1jcC5zcGF3bihjLGEse3N0ZGlvOidpZ25vcmUnLGRldGFjaGVkOnRy
dWUsLi4ub30pO2tpZHMucHVzaChrKTtyZXR1cm4ga307CmxldCBvdmVyPWZhbHNlO2NvbnN0IGVu
ZD1hc3luYyBjb2RlPT57aWYob3ZlcilyZXR1cm47b3Zlcj10cnVlO2Zvcihjb25zdCBwIG9mIGtp
ZHMpdHJ5e3Byb2Nlc3Mua2lsbCgtcC5waWQsJ1NJR1RFUk0nKX1jYXRjaHt9O2ZzLndyaXRlRmls
ZVN5bmMoZixvcmlnKTthd2FpdCBzbGVlcCgxNTAwKTtmcy5ybVN5bmMocHJvZix7cmVjdXJzaXZl
OnRydWUsZm9yY2U6dHJ1ZSxtYXhSZXRyaWVzOjV9KTtwcm9jZXNzLmV4aXQoY29kZSl9OwpzZXRU
aW1lb3V0KCgpPT57Y29uc29sZS5sb2coJ3RvbyBsb25nJyk7ZW5kKDEpfSw0NjAwMDApOwpjb25z
dCBnZXQ9YXN5bmMgdT0+e2ZvcihsZXQgaT0wO2k8MzAwO2krKyl7dHJ5e3JldHVybiBhd2FpdCBm
ZXRjaCh1KX1jYXRjaHthd2FpdCBzbGVlcCgzMDApfX10aHJvdyB1fTsKKGFzeW5jKCk9Pntjb25z
dCBydW4wPUpTT04ucGFyc2UoY3AuZXhlY0ZpbGVTeW5jKHByb2Nlc3MuZW52LkRVSSxbJ21hcCcs
YXBwXSx7ZW52LG1heEJ1ZmZlcjoxPDwyOH0pKS5vdXRwdXQ7CnN0YXJ0KCdub2RlX21vZHVsZXMv
LmJpbi92aXRlJyxbJy0tcG9ydCcscG9ydCwnLS1zdHJpY3RQb3J0JywnLS1ob3N0JywnbG9jYWxo
b3N0J10se2N3ZDphcHAsZW52fSk7Y29uc3QgYmFzZT1gaHR0cDovL2xvY2FsaG9zdDoke3BvcnR9
YDthd2FpdChhd2FpdCBnZXQoYmFzZStzY3JlZW4pKS50ZXh0KCk7CmNvbnN0IGM9c3RhcnQocHJv
Y2Vzcy5lbnYuRFVJLFsnc2VydmUnLHJ1bjAsJy0tcG9ydCcsJzAnLCctLXNlcnZlcicsYmFzZV0s
e2VudixzdGRpbzpbJ2lnbm9yZScsJ3BpcGUnLGZzLm9wZW5TeW5jKG91dCsnL2R1aS5lcnInLCd3
JyldfSk7CmNvbnN0IGQ9YXdhaXQgbmV3IFByb21pc2UoKHIseCk9PntjLnN0ZG91dC5vbmNlKCdk
YXRhJyx0PT5yKFN0cmluZyh0KS50cmltKCkpKTtjLm9uY2UoJ2V4aXQnLCgpPT54KCdkdWkgZW5k
ZWQnKSl9KSxydW49KGF3YWl0KGF3YWl0IGZldGNoKGQrJy9hcmNoaXZlL3J1bnMuanNvbicpKS5q
c29uKCkpWzBdLmtleTsKY29uc3QgY3BvcnQ9K3BvcnQrMTAwO3N0YXJ0KCdnb29nbGUtY2hyb21l
LXN0YWJsZScsWyctLWhlYWRsZXNzPW5ldycsYC0tcmVtb3RlLWRlYnVnZ2luZy1wb3J0PSR7Y3Bv
cnR9YCxgLS11c2VyLWRhdGEtZGlyPSR7cHJvZn1gLCctLW5vLWZpcnN0LXJ1bicsJy0tdXNlLWFu
Z2xlPXN3aWZ0c2hhZGVyJywnLS1lbmFibGUtdW5zYWZlLXN3aWZ0c2hhZGVyJywnLS1oaWRlLXNj
cm9sbGJhcnMnLCdhYm91dDpibGFuayddKTsKY29uc3QgcGFnZT0oYXdhaXQoYXdhaXQgZ2V0KGBo
dHRwOi8vMTI3LjAuMC4xOiR7Y3BvcnR9L2pzb25gKSkuanNvbigpKS5maW5kKHg9PngudHlwZT09
J3BhZ2UnKSx3PW5ldyBXZWJTb2NrZXQocGFnZS53ZWJTb2NrZXREZWJ1Z2dlclVybCk7YXdhaXQg
bmV3IFByb21pc2Uocj0+dy5vbm9wZW49cik7bGV0IGlkPTA7Y29uc3Qgd2FpdD17fSxjYWxsPSht
ZXRob2QscGFyYW1zPXt9KT0+bmV3IFByb21pc2Uocj0+e3dhaXRbKytpZF09cjt3LnNlbmQoSlNP
Ti5zdHJpbmdpZnkoe2lkLG1ldGhvZCxwYXJhbXN9KSl9KTsKY29uc3QgYXNrZWQ9W107dy5vbm1l
c3NhZ2U9bT0+e2NvbnN0IHg9SlNPTi5wYXJzZShtLmRhdGEpO2lmKHguaWQpe3dhaXRbeC5pZF0/
Lih4LnJlc3VsdCk7cmV0dXJufWlmKHgubWV0aG9kPT0nTmV0d29yay5yZXF1ZXN0V2lsbEJlU2Vu
dCcmJi9hcGlcL2xpdmVcPy8udGVzdCh4LnBhcmFtcy5yZXF1ZXN0LnVybCkpYXNrZWQucHVzaCh4
LnBhcmFtcy5yZXF1ZXN0LnVybCl9Owphd2FpdCBjYWxsKCdQYWdlLmVuYWJsZScpO2F3YWl0IGNh
bGwoJ05ldHdvcmsuZW5hYmxlJyk7YXdhaXQgY2FsbCgnRW11bGF0aW9uLnNldERldmljZU1ldHJp
Y3NPdmVycmlkZScse3dpZHRoOlcsaGVpZ2h0OkhoLGRldmljZVNjYWxlRmFjdG9yOjEsbW9iaWxl
Olc8NjAwfSk7YXdhaXQgY2FsbCgnUGFnZS5uYXZpZ2F0ZScse3VybDpkKycvP3J1bj0nK3J1bn0p
Owpjb25zdCBncmFiPWFzeW5jIHE9PkJ1ZmZlci5mcm9tKChhd2FpdCBjYWxsKCdQYWdlLmNhcHR1
cmVTY3JlZW5zaG90JyxxP3tmb3JtYXQ6J2pwZWcnLHF1YWxpdHk6cX06e2Zvcm1hdDoncG5nJ30p
KS5kYXRhLCdiYXNlNjQnKSxzaG90PWFzeW5jKG4scSk9PmZzLndyaXRlRmlsZVN5bmMoYCR7b3V0
fS8ke259YCxhd2FpdCBncmFiKHEpKTsKY29uc3QgZXY9YXN5bmMgZT0+KGF3YWl0IGNhbGwoJ1J1
bnRpbWUuZXZhbHVhdGUnLHtleHByZXNzaW9uOmUscmV0dXJuQnlWYWx1ZTp0cnVlfSkpPy5yZXN1
bHQ/LnZhbHVlOwpmb3IobGV0IGk9MDtpPDIwMCYmIWF3YWl0IGV2KCchIXdpbmRvdy5fX2R1aUdw
dWlEaXNwYXRjaCcpO2krKylhd2FpdCBzbGVlcCgzMDApO2F3YWl0IHNsZWVwKDQwMDApOwphd2Fp
dCBldihgd2luZG93Ll9fZHVpR3B1aURpc3BhdGNoKCdzZWxlY3QnLCcke3NjcmVlbn0nKWApOwpj
b25zdCBjYXJkPWFzeW5jKCk9Pihhd2FpdChhd2FpdCBmZXRjaCgoYXNrZWQuYXQoLTEpfHwnJyku
cmVwbGFjZSgvJnNpbmNlPVxkKy8sJycpKSkuanNvbigpKS5zY3JlZW5zOwovLyBVbnRpbCBub3Ro
aW5nIGxvYWRzLCB0aGUgY2FyZCBpcyBjdXJyZW50IGFuZCB0aGUgdmlld2VyIGRyYXdzIHRoZSBz
YW1lIHR3aWNlLgpsZXQgY2FsbT1EYXRlLm5vdygpLG9sZD0nJyxsYXN0PScnO2NvbnN0IHMwPURh
dGUubm93KCk7d2hpbGUoRGF0ZS5ub3coKS1jYWxtPDcwMDAmJkRhdGUubm93KCktczA8MjQwMDAw
KXthd2FpdCBzbGVlcCg3MDApO2xldCBub3c9Jyc7dHJ5e2NvbnN0IGw9YXdhaXQgY2FyZCgpO25v
dz1sLm1hcCh4PT54LnNjcmVlbit4LmNvbmRpdGlvbit4LnBpY3R1cmU/Lm51bWJlcikuam9pbigp
O2lmKGwuZmluZCh4PT54LnNjcmVlbj09J3JvdXRlOicrc2NyZWVuKT8uY29uZGl0aW9uIT0nY3Vy
cmVudCd8fGwuc29tZSh4PT54LmNvbmRpdGlvbj09J2xvYWRpbmcnKSlub3crPURhdGUubm93KCl9
Y2F0Y2h7bm93PVN0cmluZyhEYXRlLm5vdygpKX1jb25zdCBwPShhd2FpdCBncmFiKCkpLnRvU3Ry
aW5nKCdiYXNlNjQnKTtpZihub3chPT1vbGR8fHAhPT1sYXN0KXtvbGQ9bm93O2xhc3Q9cDtjYWxt
PURhdGUubm93KCl9fQpjb25zb2xlLmxvZygnY2FsbSBhZnRlcicsRGF0ZS5ub3coKS1zMCxhc2tl
ZC5hdCgtMSksYXdhaXQgZXYoYChzPT5KU09OLnN0cmluZ2lmeShbcy5zZWxlY3RlZCxzLnpvb20s
cy5zZWxlY3RlZEJvdW5kc10pKShKU09OLnBhcnNlKGRvY3VtZW50LmRvY3VtZW50RWxlbWVudC5k
YXRhc2V0LmR1aUdwdWkpKWApKTsKYXdhaXQgc2hvdCgnYmVmb3JlLnBuZycpO2NvbnN0IHRpbWVz
PXtzYXZlczpbXSxmcmFtZXM6W10sc2F5czpbXX0sdDA9RGF0ZS5ub3coKTtsZXQgZ289dHJ1ZSxu
PTA7CmNvbnN0IGZpbG09KGFzeW5jKCk9Pnt3aGlsZShnbyl7Y29uc3QgYXQ9RGF0ZS5ub3coKSxr
PVN0cmluZyhuKyspLnBhZFN0YXJ0KDQsJzAnKSsnLmpwZyc7YXdhaXQgc2hvdChrLDg1KTt0aW1l
cy5mcmFtZXMucHVzaChbYXQtdDAsa10pO2F3YWl0IHNsZWVwKE1hdGgubWF4KDAsMTUwLShEYXRl
Lm5vdygpLWF0KSkpfX0pKCk7CmNvbnN0IHdhdGNoPShhc3luYygpPT57d2hpbGUoZ28pe3RyeXtj
b25zdCB4PShhd2FpdCBjYXJkKCkpLmZpbmQoeD0+eC5zY3JlZW49PSdyb3V0ZTonK3NjcmVlbiks
az14LmNvbmRpdGlvbisnICcreC5waWN0dXJlPy5udW1iZXI7aWYodGltZXMuc2F5cy5hdCgtMSk/
LlsxXSE9PWspdGltZXMuc2F5cy5wdXNoKFtEYXRlLm5vdygpLXQwLGtdKX1jYXRjaHt9YXdhaXQg
c2xlZXAoNjApfX0pKCk7CmF3YWl0IHNsZWVwKDIwMDApO2Zvcihjb25zdCBpIG9mIFsxLDJdKXt0
aW1lcy5zYXZlcy5wdXNoKFtEYXRlLm5vdygpLXQwLGldKTtmcy53cml0ZUZpbGVTeW5jKGYsb3Jp
Zy5yZXBsYWNlKGZpbmQsYHRpdGxlPSJTYXZlICR7aX0iYCkpO2F3YWl0IHNsZWVwKGk9PTE/MTYw
MDA6MjAwMDApO2F3YWl0IHNob3QoYGFmdGVyLSR7aX0ucG5nYCl9CmdvPWZhbHNlO2F3YWl0IGZp
bG07YXdhaXQgd2F0Y2g7dGltZXMuZW5kPURhdGUubm93KCktdDA7ZnMud3JpdGVGaWxlU3luYyhv
dXQrJy90aW1lcy5qc29uJyxKU09OLnN0cmluZ2lmeSh0aW1lcykpO2NvbnNvbGUubG9nKEpTT04u
c3RyaW5naWZ5KFt0aW1lcy5zYXZlcyx0aW1lcy5zYXlzLHRpbWVzLmZyYW1lcy5sZW5ndGhdKSk7
ZW5kKDApfSkoKS5jYXRjaChlPT57Y29uc29sZS5sb2coJ2ZhaWxlZCcsZSk7ZW5kKDEpfSk7Cg==
B
cat > $Q/apps/shadcn-vue-admin/film.config.mjs <<'C'
import { existsSync } from 'node:fs'
import { mergeConfig } from 'vite'
import base from './vite.config.ts'
const refuse = { name: 'refuse', configureServer(server) { server.middlewares.use((ask, answer, next) => {
  if (ask.url !== '/help-center' || !existsSync(process.env.DENY)) return next()
  answer.statusCode = 500; answer.end('refused') }) } }
export default mergeConfig(base, { plugins: [refuse] })
C
base64 -d > $Q/desk-film.js <<'B'
Ly8gVGhlIGRlc2t0b3Agdmlld2VyIGRyYXduIG9mZnNjcmVlbiB3aGlsZSBzb21lYm9keSBzYXZl
cyB0aGUgb3BlbiBzY3JlZW4uIGFyZ3M6IFd4SCBwb3J0IG91dCA7IGVudiBEVUkgRFVJX0RFU0tU
T1BfQklOIERFTlkKY29uc3QgZnM9cmVxdWlyZSgnZnMnKSxvcz1yZXF1aXJlKCdvcycpLGNwPXJl
cXVpcmUoJ2NoaWxkX3Byb2Nlc3MnKTsKY29uc3QgWywsc2l6ZSxwb3J0LG91dF09cHJvY2Vzcy5h
cmd2LFtXLEhoXT1zaXplLnNwbGl0KCd4JyksUD1vcy5ob21lZGlyKCkrJy8uY2FjaGUvZHVpLXNh
dmUtc3luYy1wYXJ0cycsYXBwPVArJy9hcHBzL3NoYWRjbi12dWUtYWRtaW4nLGhvbWU9UCsnL2Fw
cGhvbWVzL2Rlc2stdnVlJyxzY3JlZW49Jy9oZWxwLWNlbnRlcicsZGVueT1wcm9jZXNzLmVudi5E
RU5ZOwpjb25zdCBmPWFwcCsnL3NyYy9wYWdlcy9oZWxwLWNlbnRlci52dWUnLGZpbmQ9J3RpdGxl
PSJIZWxwIENlbnRlciInLG9yaWc9ZnMucmVhZEZpbGVTeW5jKGYsJ3V0ZjgnKS5yZXBsYWNlKC90
aXRsZT0iU2F2ZSBcZCsiLyxmaW5kKTtpZihvcmlnLnNwbGl0KGZpbmQpLmxlbmd0aCE9PTIpdGhy
b3cgJ3RleHQnOwpmcy5ybVN5bmMob3V0LHtyZWN1cnNpdmU6dHJ1ZSxmb3JjZTp0cnVlfSk7ZnMu
bWtkaXJTeW5jKG91dCx7cmVjdXJzaXZlOnRydWV9KTtmcy5ta2RpclN5bmMoaG9tZSx7cmVjdXJz
aXZlOnRydWV9KTtmcy53cml0ZUZpbGVTeW5jKGYsb3JpZyk7ZnMucm1TeW5jKGRlbnkse2ZvcmNl
OnRydWV9KTsKY29uc3Qgc2xlZXA9bXM9Pm5ldyBQcm9taXNlKHI9PnNldFRpbWVvdXQocixtcykp
LGVudj17Li4ucHJvY2Vzcy5lbnYsSE9NRTpob21lLEJST1dTRVI6J25vbmUnfTtkZWxldGUgZW52
LkNJOwpjb25zdCBraWRzPVtdLHN0YXJ0PShjLGEsbz17fSk9Pntjb25zdCBrPWNwLnNwYXduKGMs
YSx7c3RkaW86J2lnbm9yZScsZGV0YWNoZWQ6dHJ1ZSwuLi5vfSk7a2lkcy5wdXNoKGspO3JldHVy
biBrfTsKY29uc3QgZW5kPWNvZGU9Pntmb3IoY29uc3QgcCBvZiBraWRzKXRyeXtwcm9jZXNzLmtp
bGwoLXAucGlkLCdTSUdURVJNJyl9Y2F0Y2h7fTtmcy53cml0ZUZpbGVTeW5jKGYsb3JpZyk7ZnMu
cm1TeW5jKGRlbnkse2ZvcmNlOnRydWV9KTtwcm9jZXNzLmV4aXQoY29kZSl9OwpzZXRUaW1lb3V0
KCgpPT57Y29uc29sZS5sb2coJ3RvbyBsb25nJyk7ZW5kKDEpfSw0MjAwMDApOwpjb25zdCBnZXQ9
YXN5bmMgdT0+e2ZvcihsZXQgaT0wO2k8MzAwO2krKyl7dHJ5e3JldHVybiBhd2FpdCBmZXRjaCh1
KX1jYXRjaHthd2FpdCBzbGVlcCgzMDApfX10aHJvdyB1fTsKKGFzeW5jKCk9PntjcC5leGVjRmls
ZVN5bmMocHJvY2Vzcy5lbnYuRFVJLFsnbWFwJyxhcHBdLHtlbnYsbWF4QnVmZmVyOjE8PDI4fSk7
CnN0YXJ0KCdub2RlX21vZHVsZXMvLmJpbi92aXRlJyxbJy0tY29uZmlnJywnZmlsbS5jb25maWcu
bWpzJywnLS1wb3J0Jyxwb3J0LCctLXN0cmljdFBvcnQnLCctLWhvc3QnLCdsb2NhbGhvc3QnXSx7
Y3dkOmFwcCxlbnZ9KTtjb25zdCBiYXNlPWBodHRwOi8vbG9jYWxob3N0OiR7cG9ydH1gO2F3YWl0
KGF3YWl0IGdldChiYXNlK3NjcmVlbikpLnRleHQoKTsKbGV0IHRleHQ9Jycsb3Zlcj1mYWxzZTtj
b25zdCBkPXN0YXJ0KHByb2Nlc3MuZW52LkRVSSxbJ2Rlc2t0b3AnLCctLXNlcnZlcicsYmFzZSwn
LS1zY3JlZW4nLHNjcmVlbiwnLS13aWR0aCcsVywnLS1oZWlnaHQnLEhoLCctLXNuYXBzaG90LW91
dCcsb3V0KycvZC5wbmcnLCctLXNuYXBzaG90LXBpY3R1cmVzJywnMTQnXSx7ZW52LHN0ZGlvOlsn
aWdub3JlJywncGlwZScsZnMub3BlblN5bmMob3V0KycvZGVza3RvcC5lcnInLCd3JyldfSk7ZC5z
dGRvdXQub24oJ2RhdGEnLHg9PnRleHQrPXgpO2Qub24oJ2Nsb3NlJyxjPT57b3Zlcj10cnVlO2Nv
bnNvbGUubG9nKCdkZXNrdG9wIGVuZGVkJyxjKX0pOwpjb25zdCBjb3VudD0oKT0+ZnMucmVhZGRp
clN5bmMob3V0KS5maWx0ZXIoeD0+eC5lbmRzV2l0aCgnLnBuZycpKS5sZW5ndGg7CndoaWxlKCFv
dmVyJiYhY291bnQoKSlhd2FpdCBzbGVlcCgyMDApO2F3YWl0IHNsZWVwKDE1MDAwKTtjb25zdCBz
YXZlcz1bXTsKLy8gRXZlcnkgdGhpcmQgc2F2ZTogdGhlIHNlcnZlciByZWZ1c2VzIHRoZSBmcmVz
aCBsb2FkLgpmb3IobGV0IGk9MTshb3ZlciYmaTwyMDtpKyspe2lmKGklMz09MClmcy53cml0ZUZp
bGVTeW5jKGRlbnksJycpO2Vsc2UgZnMucm1TeW5jKGRlbnkse2ZvcmNlOnRydWV9KTtzYXZlcy5w
dXNoKFtpLGklMz09MD8ncmVmdXNlZCc6J25vcm1hbCcsY291bnQoKV0pO2ZzLndyaXRlRmlsZVN5
bmMoZixvcmlnLnJlcGxhY2UoZmluZCxgdGl0bGU9IlNhdmUgJHtpfSJgKSk7Zm9yKGxldCBrPTA7
azw3MCYmIW92ZXI7aysrKWF3YWl0IHNsZWVwKDIwMCl9CmZzLndyaXRlRmlsZVN5bmMob3V0Kycv
cmVwb3J0Lmpzb24nLHRleHQpO2NvbnNvbGUubG9nKCdzYXZlcycsSlNPTi5zdHJpbmdpZnkoc2F2
ZXMpKTsKdHJ5e2NvbnN0IHI9SlNPTi5wYXJzZSh0ZXh0KTsoci5waWN0dXJlc3x8W10pLmZvckVh
Y2goKHAsaSk9PmNvbnNvbGUubG9nKGkrMSxwLnNuYXBzaG90LnNwbGl0KCcvJykucG9wKCksSlNP
Ti5zdHJpbmdpZnkoe2NhcmQ6cC5saXZlQ2FyZCYme2NvbmRpdGlvbjpwLmxpdmVDYXJkLmNvbmRp
dGlvbixudW1iZXI6cC5saXZlQ2FyZC5udW1iZXJ9LGxpdmU6SlNPTi5zdHJpbmdpZnkocC5saXZl
KS5zbGljZSgwLDIyMCl9KSkpfWNhdGNoKGUpe2NvbnNvbGUubG9nKCdubyByZXBvcnQnLHRleHQu
c2xpY2UoMCw2MDApKX0KZW5kKDApfSkoKS5jYXRjaChlPT57Y29uc29sZS5sb2coJ2ZhaWxlZCcs
ZSk7ZW5kKDEpfSk7Cg==
B
export DENY=/tmp/refuse-fresh-load WEB=$Q/bin/web DUI=$Q/bin/dui-new DUI_DESKTOP_BIN=$Q/bin/dui-desktop
sed -i "s/?.condition!='current'/?.condition.replace('incomplete','current')!='current'/; s/of \[1,2\]/of [1,2,3]/; s/times.saves.push/fs[i==3?'writeFileSync':'rmSync'](process.env.DENY,i==3?'':{force:true});times.saves.push/; s/'--port',port,'--strictPort'/'--config','film.config.mjs',&/" $Q/film-fresh.js
node --check $Q/film-fresh.js || exit 1; command grep -c "film.config.mjs" $Q/film-fresh.js; rm -f $DENY; p=7520
for s in 1440x920 390x844; do for v in new main; do p=$((p+1)); echo "== browser $v $s"; DUI=$Q/bin/dui-$v timeout 480 node $Q/film-fresh.js $s $p "$OUT/$v-$s"; rm -f $DENY; done; done
exit 0
) || rc=1
part "the failed page test, main first"; ( U=https://github.com/de-novo/dui.git
for c in 7426a56d84ffff00756345638622cf263a133224 a84c703c13c77bcba1f180e3c27fc1237f7ca83d; do git fetch -q --depth=1 $U $c && git checkout -q -f --detach FETCH_HEAD || exit 1; echo "== $c"
cargo test --locked -p dui --test followed_page --no-run > "$OUT/build-$c.txt" 2>&1 || { tail -30 "$OUT/build-$c.txt"; exit 1; }
B=$(command grep -oE "\([^()]*followed_page-[0-9a-f]+\)" "$OUT/build-$c.txt" | tail -1 | tr -d '()'); case "$B" in /*) ;; *) B=$PWD/$B;; esac; [ -f "$B" ] && [ -x "$B" ] || { echo "no test program: $B"; exit 1; }
(cd crates/dui && "$B" greeting --list | tail -4); echo "one run:"; (cd crates/dui && "$B" greeting --test-threads=2 2>&1 | command grep "^test result") || exit 1; n=0; bad=0
# Alone, then eight at a time, so that the machine is busier than with all page tests.
one(){ (cd crates/dui && "$B" greeting --test-threads=2) > "$OUT/r-$1.txt" 2>&1 && rm -f "$OUT/r-$1.txt"; }
for i in $(seq 25); do one "${c:0:7}-alone-$i"; done; echo "alone: $(ls "$OUT" | command grep -c "r-${c:0:7}-alone") of 25 failed"
for i in $(seq 25); do for k in 1 2 3 4 5 6 7 8; do one "${c:0:7}-busy-$i-$k" & done; wait; done; echo "busy: $(ls "$OUT" | command grep -c "r-${c:0:7}-busy") of 200 failed"
done; for f in $(ls "$OUT"/r-*.txt 2>/dev/null | head -40); do [ -e "$f" ] && { echo "== $f"; command grep -A12 "panicked" "$f" | cut -c1-900; }; done
)
exit $rc
