set +e -o pipefail
for i in 1 2 3; do cargo test --locked -p dui --test followed_page -- --nocapture a_save_that_changes_a_document_and_its_stylesheet late_first_words 2>&1 | grep -E "^error|^SEEN|^test |panicked|^called|test result" -A3 | cut -c1-300 | tee -a $OUT/results.txt; done
