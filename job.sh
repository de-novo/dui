# Two tests of the followed page 20 times each beside the others, with a print of who asks and who hears what.
cd "$GITHUB_WORKSPACE" 2>/dev/null || true; git rev-parse HEAD
npm ci --no-audit --no-fund >"$OUT/npm.txt" 2>&1 || tail -5 "$OUT/npm.txt"
rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown > $OUT/toolchain.txt 2>&1
cargo run --locked -p dui-check --example worker-rules -- --write 2>&1 | tail -1
base64 -d > /tmp/patch.py <<'P'
aW1wb3J0IHJlCmRlZiBzdWIocCxwYWlycyk6CiAgICBzPW9wZW4ocCkucmVhZCgpCiAgICBmb3Ig
YSxiIGluIHBhaXJzOgogICAgICAgIGFzc2VydCBzLmNvdW50KGEpPT0xLChwLGEscy5jb3VudChh
KSk7IHM9cy5yZXBsYWNlKGEsYikKICAgIG9wZW4ocCwndycpLndyaXRlKHMpClY9J2NyYXRlcy9k
dWkvc3JjL3ZpZXdlci9saXZlLycKc3ViKFYrJ2ZvbGxvd2VyLnJzJyxbCignJycgICAgcHViKHN1
cGVyKSBmbiB0YWtlKCZtdXQgc2VsZiwgc3RlcDogUGFnZVN0ZXAsIGtub3duOiAmU2VydmVkSW5w
dXRzKSAtPiBib29sIHsKJycnLCcnJyAgICBwdWIoc3VwZXIpIGZuIHRha2UoJm11dCBzZWxmLCBz
dGVwOiBQYWdlU3RlcCwga25vd246ICZTZXJ2ZWRJbnB1dHMpIC0+IGJvb2wgewogICAgICAgIGxl
dCBuYW1lID0gbWF0Y2ggJnN0ZXAgewogICAgICAgICAgICBQYWdlU3RlcDo6SGVhcmQod29yZHMp
ID0+IGZvcm1hdCEoIkhlYXJkIHt3b3Jkczo/fSIpLAogICAgICAgICAgICBQYWdlU3RlcDo6UmVm
dXNlZChyZWFzb24pID0+IGZvcm1hdCEoIlJlZnVzZWQge3JlYXNvbn0iKSwKICAgICAgICAgICAg
UGFnZVN0ZXA6OlVuY2hhbmdlZChfKSA9PiAiVW5jaGFuZ2VkIi5pbnRvKCksCiAgICAgICAgICAg
IFBhZ2VTdGVwOjpTZXR0bGVkKG91dGNvbWUsIF8sIF8pID0+IGZvcm1hdCEoIlNldHRsZWQgezo/
fSIsIG91dGNvbWUucGljdHVyZS5hc19yZWYoKS5lcnIoKSksCiAgICAgICAgICAgIFBhZ2VTdGVw
OjpFYXJseSguLikgPT4gIkVhcmx5Ii5pbnRvKCksCiAgICAgICAgICAgIFBhZ2VTdGVwOjpPcGVu
ZWQoLi4pID0+ICJPcGVuZWQiLmludG8oKSwKICAgICAgICAgICAgUGFnZVN0ZXA6Okxpc3RlbnMo
XykgPT4gIkxpc3RlbnMiLmludG8oKSwKICAgICAgICAgICAgUGFnZVN0ZXA6OlBlbmRpbmcgPT4g
IlBlbmRpbmciLmludG8oKSwKICAgICAgICAgICAgUGFnZVN0ZXA6OkNvbXB1dGluZyB7IC4uIH0g
PT4gIkNvbXB1dGluZyIuaW50bygpLAogICAgICAgICAgICBQYWdlU3RlcDo6UXVpZXQgPT4gIlF1
aWV0Ii5pbnRvKCksCiAgICAgICAgfTsKICAgICAgICBsZXQgYmVmb3JlID0gKHNlbGYuaGVhcnMs
IHNlbGYuYmVoaW5kLmlzX3NvbWUoKSk7CiAgICAgICAgbGV0IHN0YXlzID0gc2VsZi50YWtlX3N0
ZXAoc3RlcCwga25vd24pOwogICAgICAgIHRyYWNlKCZmb3JtYXQhKCJTVEVQIHtuYW1lfSBoZWFy
cy9iZWhpbmQge2JlZm9yZTo/fSAtPiB7Oj99IHN0YXlzPXtzdGF5c30iLCAoc2VsZi5oZWFycywg
c2VsZi5iZWhpbmQuaXNfc29tZSgpKSkpOwogICAgICAgIHN0YXlzCiAgICB9CgogICAgZm4gdGFr
ZV9zdGVwKCZtdXQgc2VsZiwgc3RlcDogUGFnZVN0ZXAsIGtub3duOiAmU2VydmVkSW5wdXRzKSAt
PiBib29sIHsKJycnKSwKKCcnJy8vLyBXaGF0IHdhcyBmb3VuZCBvdXQgYWJvdXQgYSBwYWdlIHVu
dGlsIGl0IGVuZGVkLgonJycsJycncHViKHN1cGVyKSBmbiB0cmFjZSh0ZXh0OiAmc3RyKSB7CiAg
ICBsZXQgbm93ID0gc3RkOjp0aW1lOjpTeXN0ZW1UaW1lOjpub3coKS5kdXJhdGlvbl9zaW5jZShz
dGQ6OnRpbWU6OlVOSVhfRVBPQ0gpOwogICAgZXByaW50bG4hKCJUUkFDRSB7fSBkdWkge3RleHR9
Iiwgbm93Lm1hcCh8bm93fCBub3cuYXNfbWlsbGlzKCkpLnVud3JhcF9vcl9kZWZhdWx0KCkpOwp9
CgovLy8gV2hhdCB3YXMgZm91bmQgb3V0IGFib3V0IGEgcGFnZSB1bnRpbCBpdCBlbmRlZC4KJycn
KSwKXSkKcz1vcGVuKFYrJ3BhZ2UucnMnKS5yZWFkKCkKZm9yIGEsYiBpbiBbKCcnJyAgICAgICAg
aW5uZXIuY2hhbmdlKGNhbmNlbCwgfHN0YXRlfCBzdGF0ZS5wYWdlID0gT3Blbm5lc3M6Ok9wZW5p
bmcpOwonJycsJycnICAgICAgICBzdXBlcjo6Zm9sbG93ZXI6OnRyYWNlKCJPUEVOUyIpOwogICAg
ICAgIGlubmVyLmNoYW5nZShjYW5jZWwsIHxzdGF0ZXwgc3RhdGUucGFnZSA9IE9wZW5uZXNzOjpP
cGVuaW5nKTsKJycnKSwoJycnICAgICAgICBpc19rZXB0X3JpZ2h0ID0gZmFsc2U7CiAgICAgICAg
Ly8gQSBwYWdlIHRoYXQgZW5kZWQnJycsJycnICAgICAgICBpc19rZXB0X3JpZ2h0ID0gZmFsc2U7
CiAgICAgICAgc3VwZXI6OmZvbGxvd2VyOjp0cmFjZSgmZm9ybWF0ISgiRU5EUyB7Oj99IiwgZW5k
LmFzX3JlZigpLm1hcCh8KGZvdW5kLCBlbmQpfCAoZm9ybWF0ISgie2VuZDo/fSIpLCBmb3VuZC53
YXNfb3BlbiwgZm91bmQubWlzc2VkLmlzX3NvbWUoKSwgZm91bmQubG9zdC5pc19zb21lKCksIGZv
dW5kLm92ZXJ0YWtlbi5pc19zb21lKCksIGZvdW5kLnJlZnVzZWQuY2xvbmUoKSkpKSk7CiAgICAg
ICAgLy8gQSBwYWdlIHRoYXQgZW5kZWQnJycpXToKICAgIGFzc2VydCBzLmNvdW50KGEpPT0xLGE7
IHM9cy5yZXBsYWNlKGEsYikKb3BlbihWKydwYWdlLnJzJywndycpLndyaXRlKHMpClI9J2NyYXRl
cy9kdWktcmVuZGVyLWJyb3dzZXJsZXNzL3NyYy9mb2xsb3cucnMnCnM9b3BlbihSKS5yZWFkKCkK
YT0nJycgICAgICAgIGxldCBmYWN0OiBWYWx1ZSA9IHNlcmRlX2pzb246OmZyb21fc3RyKGxpbmUp
Lm9rKCk/OwonJycKYXNzZXJ0IHMuY291bnQoYSk9PTEKcz1zLnJlcGxhY2UoYSxhKycnJyAgICAg
ICAgaWYgZmFjdFsiZm9sbG93Il0uaXNfc3RyaW5nKCkgewogICAgICAgICAgICBsZXQgbm93ID0g
c3RkOjp0aW1lOjpTeXN0ZW1UaW1lOjpub3coKS5kdXJhdGlvbl9zaW5jZShzdGQ6OnRpbWU6OlVO
SVhfRVBPQ0gpOwogICAgICAgICAgICBsZXQgdGV4dCA9IGxpbmUuY2hhcnMoKS50YWtlKDEyMCku
Y29sbGVjdDo6PFN0cmluZz4oKTsKICAgICAgICAgICAgZXByaW50bG4hKCJUUkFDRSB7fSB3b3Jr
ZXIge3RleHR9Iiwgbm93Lm1hcCh8bm93fCBub3cuYXNfbWlsbGlzKCkpLnVud3JhcF9vcl9kZWZh
dWx0KCkpOwogICAgICAgIH0KJycnKQpvcGVuKFIsJ3cnKS53cml0ZShzKQpEPSdjcmF0ZXMvZHVp
L3Rlc3RzL2ZvbGxvd2VkX3BhZ2UvZGV2ZWxvcGVyX3NlcnZlci5ycycKcz1vcGVuKEQpLnJlYWQo
KQpUPScnJ2VwcmludGxuISgiVFJBQ0Uge30gc2VydmVyIHt9Iiwgc3RkOjp0aW1lOjpTeXN0ZW1U
aW1lOjpub3coKS5kdXJhdGlvbl9zaW5jZShzdGQ6OnRpbWU6OlVOSVhfRVBPQ0gpLnVud3JhcCgp
LmFzX21pbGxpcygpLCAlcyk7CicnJwphPScnJyAgICAgICAgc2VsZi53YWl0X2Zvcl9yZWxlYXNl
KCZwYXRoKTsKICAgICAgICBsZXQgZGVsYXknJycKYXNzZXJ0IHMuY291bnQoYSk9PTEKcz1zLnJl
cGxhY2UoYSwnICAgICAgICAnK1QlJ2Zvcm1hdCEoImFza2VkIHtwYXRofSBwYWdlPXtpc19wYWdl
fSIpJythKQptPXJlLnNlYXJjaChyJyAgICBwdWIgZm4gdGVsbFwoJnNlbGYsIFteKV0qXCkgXHtc
bicscyk7IGFzc2VydCBtCnY9cmUuc2VhcmNoKHIndGVsbFwoJnNlbGYsIChcdyspJyxtWzBdKVsx
XQpzPXMucmVwbGFjZShtWzBdLG1bMF0rJyAgICAgICAgJytUJSgnZm9ybWF0ISgidGVsbHMge30g
dG8ge30iLCAlcywgc2VsZi5zdHJlYW1zLmxvY2soKS51bndyYXAoKS5sZW4oKSknJXYpKQphPScg
ICAgICAgICAgICBzdHJlYW1zLnB1c2goc3RyZWFtKTtcbiAgICAgICAgICAgIHJldHVybjsnCmFz
c2VydCBzLmNvdW50KGEpPT0xCnM9cy5yZXBsYWNlKGEsJyAgICAgICAgICAgICcrVCUnInN0cmVh
bSBvcGVuIicrYSkKb3BlbihELCd3Jykud3JpdGUocykK
P
python3 -I /tmp/patch.py || exit 1
cargo test --locked -p dui --test followed_page --no-run 2>&1 | grep -A9 '^error\|Executable' | tee $OUT/build.txt
b=$(sed -n 's/.*(\(target[^)]*\)).*/\1/p' $OUT/build.txt | head -1); [ -x "$b" ] || { echo "no test program"; exit 1; }
b=$PWD/$b
A=stuck::a_repair_overtakes_a_loop_while_the_page_opens; B=plain_site::a_page_without_a_sheet_measures_its_inline_box_on_load_and_reload
cd crates/dui
# Two rounds of the other tests at a time on 4 processors: a slow machine as in the red runs.
touch $OUT/busy
for l in 1 2; do ( n=0; while [ -e $OUT/busy ]; do n=$((n+1)); "$b" --skip $A --skip $B > $OUT/others-$l-$n.txt 2>&1; done ) & others="${others:-} $!"; done
sleep 20
twenty() { for i in $(seq 20); do timeout 150 "$b" --exact $2 --nocapture > $OUT/$1-$i.txt 2>&1; echo "$1 $i exit $? $(date +%T) load $(cut -d' ' -f1 /proc/loadavg)"; done; }
twenty A $A & one=$!; twenty B $B & two=$!; wait $one $two
rm $OUT/busy; kill $others; tail -qn1 $OUT/others-*.txt | head; grep -h "FAILED\|panicked" $OUT/others-*.txt | head
gzip $OUT/others-*.txt
bad=$(grep -LE "test result: ok. 1 passed" $OUT/[AB]-*.txt | wc -l); echo "failed or stopped: $bad of 40"; echo done
