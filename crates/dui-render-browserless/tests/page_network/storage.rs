use super::*;
#[test]
fn compare_keys_without_reading_later_array_entries() {
    let seen = evaluate(
        r#"
 const reads = [];
 const one = [1,2], two = [2,3];
 Object.defineProperty(one,1,{ get(){reads.push("late"); return 2;} });
 const bytes = new Uint8Array([9,1,2,3]).subarray(1);
 const range = IDBKeyRange.bound(1,3,true,false);
 return [
 indexedDB.cmp(one,two),reads,indexedDB.cmp(bytes,new Uint8Array([1,2,3])),
 indexedDB.cmp("𐀀","\uE000"),indexedDB.cmp(new Date(0), "0"),
 [1,2,3,4].map(k=>range.includes(k))];
 "#,
        json!({}),
        &[],
    );
    assert_eq!(seen, json!([-1, [], 0, -1, -1, [false, true, true, false]]));
}
#[test]
fn observation_limit_keeps_the_first_position_and_counts_later_reads() {
    let report = run(
        r#"
 localStorage.setItem("a","value");
 localStorage.getItem("a");
 void sessionStorage.missing;
 void document.cookie;
 for(let i=0;i<520;i++)localStorage.getItem("key"+i);
 void localStorage.a;
 "#,
        json!({}),
        &[],
    );
    let reads = report["storageReads"]
        .as_array()
        .expect("observed storage reads");
    assert_eq!(reads.len(), 512);
    assert_eq!(
        reads[0],
        json!({"area":"localStorage","key":"a","valueType":"string","present":true,"count":2})
    );
    assert_eq!(reads[1]["valueType"], "undefined");
    assert_eq!(reads[2]["area"], "cookie");
    assert!(reads[2]["keyUnproven"].is_string());
    assert_eq!(reads[511]["key"], "key508");
}
