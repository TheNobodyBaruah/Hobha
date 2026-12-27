//! Putting the results of two searches together.

use hobha_context::merge;

#[test]
fn ctx_02_what_both_searches_find_comes_first() {
    let words = vec!["a", "b", "c"];
    let meaning = vec!["d", "c", "e"];
    assert_eq!(merge(&[words, meaning]), ["c", "a", "d", "b", "e"]);
}

#[test]
fn ctx_02_one_search_alone_keeps_its_order() {
    assert_eq!(merge(&[vec![3, 1, 2], vec![]]), [3, 1, 2]);
    assert!(merge::<u8>(&[]).is_empty());
}
