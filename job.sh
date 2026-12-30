set -uo pipefail; mkdir -p "$OUT"; new=$(git rev-parse HEAD); main=f0e657f52e8c55156a676f937ebbc18bade019f5
Q=$HOME/.cache/dui-save-sync-parts; mkdir -p $Q/apps $Q/bin $HOME/.cache/dui-small/real/apps
( command -v google-chrome-stable >/dev/null || { curl -fsSL -o /tmp/chrome.deb https://dl.google.com/linux/direct/google-chrome-stable_current_amd64.deb && sudo apt-get install -y -q /tmp/chrome.deb; } ) > "$OUT/chrome.txt" 2>&1 &
( cd $Q/apps; [ -e shadcn-store/node_modules ] || { rm -rf shadcn-store; git init -q shadcn-store; cd shadcn-store; git fetch -q --depth 1 https://github.com/shadcnstore/shadcn-dashboard-landing-template.git 148234476980e909d85cd857f4e25ad3407c01bc && git checkout -q FETCH_HEAD && npx -y pnpm@10.33.2 install --frozen-lockfile; }; ln -sfn $Q/apps/shadcn-store $HOME/.cache/dui-small/real/apps/shadcn-store ) > "$OUT/app.txt" 2>&1 &
BOTH=1; if [ ! -e "$Q/bin/web-$new" ]; then t=$(mktemp -d); (cd "$t" && curl -fsSL --retry 3 https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz -o trunk.tar.gz && echo '26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f  trunk.tar.gz' | sha256sum -c - && tar -xzf trunk.tar.gz trunk) || exit 1
PATH="$t:$PATH" cargo run --locked -p dui-check -- gpui-web-build --viewer > "$OUT/web.txt" 2>&1 || exit 1; cp -r adapters/render-gpui/target/web $Q/bin/web-$new; fi
build(){ [ -e $Q/bin/dui-$1 ] && return; git cat-file -e $1 2>/dev/null || git -c http.version=HTTP/1.1 fetch -q --depth=1 https://github.com/de-novo/dui.git $1; git checkout -q -f --detach $1; cargo build --release --locked -p dui 2>&1 | tail -n 1; cp target/release/dui $Q/bin/dui-$1; }
build $new; [ "${BOTH:-0}" = 1 ] && build $main; git checkout -q -f --detach $new; wait
google-chrome-stable --version; tail -3 "$OUT/app.txt"; free -g | sed -n 2p
base64 -d > $Q/film.js <<'B'
Ly8gVGhlIHJlYWwgYnJvd3NlciB2aWV3ZXIgd2hpbGUgc29tZWJvZHkgc2F2ZXMgc2VydmVyIHRl
eHQgb2YgYSBzY3JlZW4gdGhhdCBpcyBub3Qgb3Blbi4KLy8gYXJnczogV3hIIHBvcnQgb3V0IHNh
dmVzIDsgZW52IERVSSBXRUIgW0FDVElPTlM9anNvbiBsaXN0XSBbT05MWV9MT09LPTFdLiBXcml0
ZXMgZnJhbWVzIE5OTk4uanBnLCB0aW1lcy5qc29uIGFuZCBzdGlsbHMuCmNvbnN0IGZzPXJlcXVp
cmUoJ2ZzJyksb3M9cmVxdWlyZSgnb3MnKSxjcD1yZXF1aXJlKCdjaGlsZF9wcm9jZXNzJyk7CmNv
bnN0IFssLHNpemUscG9ydCxvdXQsY291bnRdPXByb2Nlc3MuYXJndixbVyxIaF09c2l6ZS5zcGxp
dCgneCcpLm1hcChOdW1iZXIpLEg9b3MuaG9tZWRpcigpLFA9SCsnLy5jYWNoZS9kdWktc2F2ZS1z
eW5jLXBhcnRzJyxuYW1lPSdzaGFkY24tc3RvcmUnLGFwcD1gJHtQfS9hcHBzLyR7bmFtZX1gLGhv
bWU9cHJvY2Vzcy5lbnYuQVBQSE9NRTsKY29uc3QgZmlsZT0nYXBwL2Vycm9ycy9ub3QtZm91bmQv
cGFnZS50c3gnLGZpbmQ9J3RpdGxlPSJQYWdlIG5vdCBmb3VuZCInLHB1dD1pPT5gdGl0bGU9IlNh
dmUgJHtpfSJgLGY9YCR7YXBwfS8ke2ZpbGV9YCxvcmlnPWZzLnJlYWRGaWxlU3luYyhgJHtIfS8u
Y2FjaGUvZHVpLXNtYWxsL3JlYWwvYXBwcy8ke25hbWV9LyR7ZmlsZX1gLCd1dGY4Jyk7aWYob3Jp
Zy5zcGxpdChmaW5kKS5sZW5ndGghPT0yKXRocm93ICd0ZXh0JzsKZnMucm1TeW5jKG91dCx7cmVj
dXJzaXZlOnRydWUsZm9yY2U6dHJ1ZX0pO2ZzLm1rZGlyU3luYyhvdXQse3JlY3Vyc2l2ZTp0cnVl
fSk7ZnMubWtkaXJTeW5jKGhvbWUse3JlY3Vyc2l2ZTp0cnVlfSk7ZnMud3JpdGVGaWxlU3luYyhm
LG9yaWcpOwpjb25zdCBzbGVlcD1tcz0+bmV3IFByb21pc2Uocj0+c2V0VGltZW91dChyLG1zKSks
ZW52PXsuLi5wcm9jZXNzLmVudixIT01FOmhvbWUsQlJPV1NFUjonbm9uZScsTkVYVF9URUxFTUVU
UllfRElTQUJMRUQ6JzEnLERVSV9HUFVJX1dFQl9ESVI6cHJvY2Vzcy5lbnYuV0VCfTtkZWxldGUg
ZW52LkNJOwpjb25zdCBraWRzPVtdLHByb2Y9ZnMubWtkdGVtcFN5bmMoUCsnL2Nocm9tZS0nKSxz
dGFydD0oYyxhLG89e30pPT57Y29uc3Qgaz1jcC5zcGF3bihjLGEse3N0ZGlvOidpZ25vcmUnLGRl
dGFjaGVkOnRydWUsLi4ub30pO2tpZHMucHVzaChrKTtyZXR1cm4ga307CmxldCBvdmVyPWZhbHNl
O2NvbnN0IGVuZD1hc3luYyBjb2RlPT57aWYob3ZlcilyZXR1cm47b3Zlcj10cnVlO2Zvcihjb25z
dCBwIG9mIGtpZHMpdHJ5e3Byb2Nlc3Mua2lsbCgtcC5waWQsJ1NJR1RFUk0nKX1jYXRjaHt9O2Zz
LndyaXRlRmlsZVN5bmMoZixvcmlnKTthd2FpdCBzbGVlcCgxNTAwKTtmcy5ybVN5bmMocHJvZix7
cmVjdXJzaXZlOnRydWUsZm9yY2U6dHJ1ZSxtYXhSZXRyaWVzOjV9KTtwcm9jZXNzLmV4aXQoY29k
ZSl9Owpwcm9jZXNzLm9uKCdTSUdURVJNJywoKT0+ZW5kKDEpKTtwcm9jZXNzLm9uKCdTSUdJTlQn
LCgpPT5lbmQoMSkpO3NldFRpbWVvdXQoKCk9Pntjb25zb2xlLmxvZygndG9vIGxvbmcnKTtlbmQo
MSl9LDU2MDAwMCk7CmNvbnN0IGdldD1hc3luYyB1PT57Zm9yKGxldCBpPTA7aTwzMDA7aSsrKXt0
cnl7cmV0dXJuIGF3YWl0IGZldGNoKHUpfWNhdGNoe2F3YWl0IHNsZWVwKDMwMCl9fXRocm93IHV9
OwooYXN5bmMoKT0+e2NvbnN0IHJ1bjA9SlNPTi5wYXJzZShjcC5leGVjRmlsZVN5bmMocHJvY2Vz
cy5lbnYuRFVJLFsnbWFwJyxhcHBdLHtlbnYsbWF4QnVmZmVyOjE8PDI4fSkpLm91dHB1dDtjb25z
b2xlLmxvZygnUlVOICcrcnVuMCk7CnN0YXJ0KCdub2RlX21vZHVsZXMvLmJpbi9uZXh0JyxbJ2Rl
dicsJy0tcG9ydCcscG9ydCwnLS1ob3N0bmFtZScsJ2xvY2FsaG9zdCddLHtjd2Q6YXBwLGVudn0p
O2NvbnN0IGJhc2U9YGh0dHA6Ly9sb2NhbGhvc3Q6JHtwb3J0fWA7YXdhaXQoYXdhaXQgZ2V0KGJh
c2UrJy9lcnJvcnMvdW5hdXRob3JpemVkJykpLnRleHQoKTsKY29uc3QgYz1zdGFydChwcm9jZXNz
LmVudi5EVUksWydzZXJ2ZScscnVuMCwnLS1wb3J0JywnMCcsJy0tc2VydmVyJyxiYXNlXSx7ZW52
LHN0ZGlvOlsnaWdub3JlJywncGlwZScsZnMub3BlblN5bmMob3V0KycvZHVpLmVycicsJ3cnKV19
KTsKY29uc3QgZD1hd2FpdCBuZXcgUHJvbWlzZSgocix4KT0+e2Muc3Rkb3V0Lm9uY2UoJ2RhdGEn
LHQ9PnIoU3RyaW5nKHQpLnRyaW0oKSkpO2Mub25jZSgnZXhpdCcsKCk9PngoJ2R1aSBlbmRlZCcp
KX0pLHJ1bj0oYXdhaXQoYXdhaXQgZmV0Y2goZCsnL2FyY2hpdmUvcnVucy5qc29uJykpLmpzb24o
KSlbMF0ua2V5Owpjb25zdCBjcG9ydD0rcG9ydCsxMDA7c3RhcnQoJ2dvb2dsZS1jaHJvbWUtc3Rh
YmxlJyxbJy0taGVhZGxlc3M9bmV3JyxgLS1yZW1vdGUtZGVidWdnaW5nLXBvcnQ9JHtjcG9ydH1g
LGAtLXVzZXItZGF0YS1kaXI9JHtwcm9mfWAsJy0tbm8tZmlyc3QtcnVuJywnLS11c2UtYW5nbGU9
c3dpZnRzaGFkZXInLCctLWVuYWJsZS11bnNhZmUtc3dpZnRzaGFkZXInLCctLWhpZGUtc2Nyb2xs
YmFycycsJ2Fib3V0OmJsYW5rJ10pOwpjb25zdCBwYWdlPShhd2FpdChhd2FpdCBnZXQoYGh0dHA6
Ly8xMjcuMC4wLjE6JHtjcG9ydH0vanNvbmApKS5qc29uKCkpLmZpbmQoeD0+eC50eXBlPT0ncGFn
ZScpLHc9bmV3IFdlYlNvY2tldChwYWdlLndlYlNvY2tldERlYnVnZ2VyVXJsKTthd2FpdCBuZXcg
UHJvbWlzZShyPT53Lm9ub3Blbj1yKTtsZXQgaWQ9MDtjb25zdCB3YWl0PXt9LGNhbGw9KG1ldGhv
ZCxwYXJhbXM9e30pPT5uZXcgUHJvbWlzZShyPT57d2FpdFsrK2lkXT1yO3cuc2VuZChKU09OLnN0
cmluZ2lmeSh7aWQsbWV0aG9kLHBhcmFtc30pKX0pOwpjb25zdCBhc2tlZD1bXSxzZWVuPVtdO3cu
b25tZXNzYWdlPW09Pntjb25zdCB4PUpTT04ucGFyc2UobS5kYXRhKTtpZih4LmlkKXt3YWl0W3gu
aWRdPy4oeC5yZXN1bHQpO3JldHVybn1pZih4Lm1ldGhvZD09J05ldHdvcmsucmVxdWVzdFdpbGxC
ZVNlbnQnJiYvYXBpXC9saXZlXD8vLnRlc3QoeC5wYXJhbXMucmVxdWVzdC51cmwpKWFza2VkLnB1
c2goeC5wYXJhbXMucmVxdWVzdC51cmwpO2lmKHgubWV0aG9kPT0nTmV0d29yay5yZXF1ZXN0V2ls
bEJlU2VudCcpc2Vlbi5wdXNoKHgucGFyYW1zLnJlcXVlc3QudXJsLnNsaWNlKDAsMzAwKSl9Owph
d2FpdCBjYWxsKCdQYWdlLmVuYWJsZScpO2F3YWl0IGNhbGwoJ05ldHdvcmsuZW5hYmxlJyk7YXdh
aXQgY2FsbCgnRW11bGF0aW9uLnNldERldmljZU1ldHJpY3NPdmVycmlkZScse3dpZHRoOlcsaGVp
Z2h0OkhoLGRldmljZVNjYWxlRmFjdG9yOisocHJvY2Vzcy5lbnYuRFNGfHwxKSxtb2JpbGU6Vzw2
MDB9KTthd2FpdCBjYWxsKCdQYWdlLm5hdmlnYXRlJyx7dXJsOmQrJy8/cnVuPScrcnVufSk7CmNv
bnN0IHNob3Q9YXN5bmMobixxKT0+e2NvbnN0IHI9YXdhaXQgY2FsbCgnUGFnZS5jYXB0dXJlU2Ny
ZWVuc2hvdCcscT97Zm9ybWF0OidqcGVnJyxxdWFsaXR5OnF9Ontmb3JtYXQ6J3BuZyd9KTtmcy53
cml0ZUZpbGVTeW5jKGAke291dH0vJHtufWAsQnVmZmVyLmZyb20oci5kYXRhLCdiYXNlNjQnKSl9
Owphd2FpdCBzbGVlcCg2MDAwKTtjb25zdCBzY3JlZW5zPWFzeW5jKCk9Pihhd2FpdChhd2FpdCBm
ZXRjaCgoYXNrZWQuYXQoLTEpPz9gJHtkfS9hcGkvbGl2ZT9ydW49JHtydW59JnNjcmVlbj1yb3V0
ZTovJndpZHRoPTM5MCZoZWlnaHQ9ODQ0JnZpZXdlcj1maWxtYCkucmVwbGFjZSgvJnNpbmNlPVxk
Ky8sJycpKSkuanNvbigpKS5zY3JlZW5zOwpsZXQgY2FsbT1EYXRlLm5vdygpLG9sZD0nJyxsaXN0
PVtdO2NvbnN0IHMwPURhdGUubm93KCk7d2hpbGUoRGF0ZS5ub3coKS1jYWxtPDgwMDAmJkRhdGUu
bm93KCktczA8MzMwMDAwKXtsaXN0PWF3YWl0IHNjcmVlbnMoKTtjb25zdCBub3c9bGlzdC5tYXAo
eD0+eC5zY3JlZW4reC5jb25kaXRpb24reC5waWN0dXJlPy5udW1iZXIpLmpvaW4oKTtpZihub3ch
PT1vbGR8fFsnYWNjb3VudCcsJ2Nvbm5lY3Rpb25zJywnbm90aWZpY2F0aW9ucyddLnNvbWUoaz0+
e2NvbnN0IGM9bGlzdC5maW5kKHg9Pnguc2NyZWVuPT0ncm91dGU6L3NldHRpbmdzLycrayk7cmV0
dXJuICFjPy5waWN0dXJlfHxjLmNvbmRpdGlvbiE9J2N1cnJlbnQnfSkpe29sZD1ub3c7Y2FsbT1E
YXRlLm5vdygpfWF3YWl0IHNsZWVwKDMwMCl9CmNvbnN0IGJ5PXt9O2Zvcihjb25zdCB4IG9mIGxp
c3QpYnlbeC5jb25kaXRpb24rKHgucGljdHVyZT8nJzonIHdpdGhvdXQgcGljdHVyZScpXT0oYnlb
eC5jb25kaXRpb24rKHgucGljdHVyZT8nJzonIHdpdGhvdXQgcGljdHVyZScpXXx8MCkrMTtjb25z
b2xlLmxvZyhKU09OLnN0cmluZ2lmeShieSkpOwpjb25zb2xlLmxvZygncmVhZHknLERhdGUubm93
KCktczAsJ3RoZSB2aWV3ZXIgYXNrcyBmb3InLGFza2VkLmF0KC0xKSk7CmNvbnN0IGFjdD1hc3lu
YyBhPT57Y29uc3QgbT0odHlwZSx4LHksbz17fSk9PmNhbGwoJ0lucHV0LmRpc3BhdGNoTW91c2VF
dmVudCcse3R5cGUseCx5LC4uLm99KTsKIGlmKGFbMF09PSd3aGVlbCcpZm9yKGxldCBpPTA7aTwo
YVs1XXx8MSk7aSsrKXthd2FpdCBtKCdtb3VzZVdoZWVsJyxhWzFdLGFbMl0se2RlbHRhWDphWzNd
LGRlbHRhWTphWzRdLG1vZGlmaWVyczphWzZdfHwwfSk7YXdhaXQgc2xlZXAoMTUwMCl9CiBpZihh
WzBdPT0nY2xpY2snKXthd2FpdCBtKCdtb3VzZU1vdmVkJyxhWzFdLGFbMl0pO2F3YWl0IG0oJ21v
dXNlUHJlc3NlZCcsYVsxXSxhWzJdLHtidXR0b246J2xlZnQnLGNsaWNrQ291bnQ6MX0pO2F3YWl0
IG0oJ21vdXNlUmVsZWFzZWQnLGFbMV0sYVsyXSx7YnV0dG9uOidsZWZ0JyxjbGlja0NvdW50OjF9
KX0KIGlmKGFbMF09PSdkcmFnJyl7YXdhaXQgbSgnbW91c2VQcmVzc2VkJyxhWzFdLGFbMl0se2J1
dHRvbjonbGVmdCcsY2xpY2tDb3VudDoxfSk7Zm9yKGxldCBpPTE7aTw9MTA7aSsrKXthd2FpdCBt
KCdtb3VzZU1vdmVkJyxhWzFdKyhhWzNdLWFbMV0pKmkvMTAsYVsyXSsoYVs0XS1hWzJdKSppLzEw
LHtidXR0b246J2xlZnQnLGJ1dHRvbnM6MX0pO2F3YWl0IHNsZWVwKDMwKX1hd2FpdCBtKCdtb3Vz
ZVJlbGVhc2VkJyxhWzNdLGFbNF0se2J1dHRvbjonbGVmdCd9KX0KIGlmKGFbMF09PSdzaG90Jylh
d2FpdCBzaG90KGFbMV0rJy5wbmcnKTthd2FpdCBzbGVlcCg3MDApfTsKe2xldCBsYXN0PScnLHNh
bWU9MCxpPTA7Y29uc3QgdD1EYXRlLm5vdygpO3doaWxlKHNhbWU8NCYmRGF0ZS5ub3coKS10PDE1
MDAwMCl7Y29uc3Qgcj0oYXdhaXQgY2FsbCgnUGFnZS5jYXB0dXJlU2NyZWVuc2hvdCcse2Zvcm1h
dDoncG5nJ30pKS5kYXRhO3NhbWU9cj09PWxhc3Q/c2FtZSsxOjA7bGFzdD1yO2krKzthd2FpdCBz
bGVlcCg0MDAwKX1jb25zb2xlLmxvZygndmlld2VyIGNhbG0gYWZ0ZXInLERhdGUubm93KCktdCwn
cGljdHVyZXMnLGksJ3NhbWUnLHNhbWUpfWF3YWl0IHNob3QoJ2xvb2sucG5nJyk7e2NvbnN0IHU9
bmV3IFVSTCgoYXNrZWQuYXQoLTEpPz8nJykucmVwbGFjZSgvJnNpbmNlPVxkKy8sJycpKTtmcy53
cml0ZUZpbGVTeW5jKG91dCsnL3NjcmVlbnMuanNvbicsSlNPTi5zdHJpbmdpZnkoYXdhaXQgc2Ny
ZWVucygpKSk7ZnMud3JpdGVGaWxlU3luYyhvdXQrJy9yZXF1ZXN0cy50eHQnLHNlZW4uam9pbign
XG4nKSl9Zm9yKGNvbnN0IGEgb2YgSlNPTi5wYXJzZShwcm9jZXNzLmVudi5BQ1RJT05TfHwnW10n
KSlhd2FpdCBhY3QoYSk7YXdhaXQgc2xlZXAoMTUwMCk7YXdhaXQgc2hvdCgnYmVmb3JlLnBuZycp
O2NvbnNvbGUubG9nKCdvcGVuIHNjcmVlbicsYXNrZWQuYXQoLTEpKTtpZihwcm9jZXNzLmVudi5P
TkxZX0xPT0spcmV0dXJuIGVuZCgwKTsKY29uc3QgdGltZXM9e3NhdmVzOltdLGZyYW1lczpbXX0s
dDA9RGF0ZS5ub3coKTtsZXQgZ289dHJ1ZSxuPTA7Y29uc3QgZmlsbT0oYXN5bmMoKT0+e3doaWxl
KGdvKXtjb25zdCBhdD1EYXRlLm5vdygpO2NvbnN0IGs9U3RyaW5nKG4rKykucGFkU3RhcnQoNCwn
MCcpKycuanBnJzthd2FpdCBzaG90KGssODApO3RpbWVzLmZyYW1lcy5wdXNoKFthdC10MCxrXSk7
YXdhaXQgc2xlZXAoTWF0aC5tYXgoMCwyNTAtKERhdGUubm93KCktYXQpKSl9fSkoKTsKYXdhaXQg
c2xlZXAoMjAwMCk7Zm9yKGxldCBpPTE7aTw9K2NvdW50O2krKyl7dGltZXMuc2F2ZXMucHVzaChb
RGF0ZS5ub3coKS10MCxpXSk7ZnMud3JpdGVGaWxlU3luYyhmLG9yaWcucmVwbGFjZShmaW5kLHB1
dChpKSkpO2F3YWl0IHNsZWVwKDQwMDAwKTthd2FpdCBzaG90KGBhZnRlci0ke2l9LnBuZ2ApfQpn
bz1mYWxzZTthd2FpdCBmaWxtO3RpbWVzLmVuZD1EYXRlLm5vdygpLXQwO2ZzLndyaXRlRmlsZVN5
bmMob3V0KycvdGltZXMuanNvbicsSlNPTi5zdHJpbmdpZnkodGltZXMpKTtjb25zdCB4PShhd2Fp
dCBzY3JlZW5zKCkpLmZpbmQoeD0+eC5zY3JlZW49PSdyb3V0ZTovZXJyb3JzL25vdC1mb3VuZCcp
O2NvbnNvbGUubG9nKCdjYXJkIGF0IHRoZSBlbmQnLHg/LmNvbmRpdGlvbiwnb3BlbiBzY3JlZW4n
LGFza2VkLmF0KC0xKSk7ZW5kKDApfSkoKS5jYXRjaChlPT57Y29uc29sZS5sb2coJ2ZhaWxlZCcs
ZSk7ZW5kKDEpfSk7Cg==
B

set +e
A=$Q/apps/shadcn-store; cd $A || exit 1
fonts(){ echo "-- fonts in $1"; find "$1" -type f \( -iname '*.woff*' -o -iname '*.ttf' -o -iname '*.otf' \) -printf '%P %s\n' 2>/dev/null | sort | sed -n '1,40p'; }
ls -d .next 2>/dev/null; rm -rf .next
( env NEXT_TELEMETRY_DISABLED=1 setsid node_modules/.bin/next dev --port 7311 --hostname localhost > $OUT/fill.txt 2>&1 & echo $! > $Q/fill.pid )
for i in $(seq 100); do curl -sf -o /dev/null http://localhost:7311/errors/unauthorized && break; sleep 1; done
for u in / /settings/account /settings/connections /settings/notifications; do curl -s -o /dev/null -w "$u %{http_code}\n" http://localhost:7311$u; done
kill -- -$(cat $Q/fill.pid) 2>/dev/null || kill $(cat $Q/fill.pid); sleep 3; tar -cf $Q/filled.tar .next; fonts $A/.next
export WEB=$Q/bin/web-$new DSF=1 ONLY_LOOK=1; p=7320
for state in empty filled; do for v in main new; do p=$((p+1)); export DUI=$Q/bin/dui-${!v} APPHOME=$Q/homes/$state-$v; rm -rf .next "$APPHOME"; mkdir -p $APPHOME
[ $state = filled ] && tar -xf $Q/filled.tar; o=$OUT/$state-$v
echo "== .next $state, build $v ${!v}"; echo "font files in .next before map: $(find .next -name '*.woff*' 2>/dev/null | wc -l)"
timeout 580 node $Q/film.js 1440x920 $p "$o" 0 > $o.log 2>&1 || true; cat $o.log | cut -c1-300
run=$(sed -n 's/^RUN //p' $o.log | head -1); [ -f "$run" ] && run=$(dirname "$run"); fonts "$run"
find "$run" -type f -size -3M -printf '%P\n' | head -60 > $o.files; sleep 2; done; done
cd $OUT; ls -la */ | head -60
