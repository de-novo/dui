set +e -o pipefail
python3 - <<'P'
p='crates/dui/tests/followed_page/developer_server.rs'; s=open(p).read()
a='                let message = format!("data: {word}\\n\\n");\n                stream.write_all'
assert s.count(a)==1; open(p,'w').write(s.replace(a,'                thread::sleep(Duration::from_millis(100));\n'+a))
P
git diff | tee $OUT/diff.txt
for i in 1 2 3 4 5; do cargo test --locked -p dui --test followed_page -- greeting::a_page 2>&1 | grep -E "^test |^Card|^error|panicked|test result" | tee -a $OUT/results.txt; done
echo "failed $(grep -c 'test result: FAILED' $OUT/results.txt) of 5"
