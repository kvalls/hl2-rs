use super::glob;

#[test]
fn names_match_like_retail_with_only_a_trailing_star() {
    assert!(glob("lab_door", "LAB_DOOR"), "case-insensitive");
    assert!(glob("lab*", "lab_door") && glob("*", "") && glob("*", "anything"));
    assert!(
        glob("lab*door", "lab_window"),
        "whatever follows the star is ignored"
    );
    assert!(!glob("lab_door*", "lab"), "the name must cover the prefix");
    assert!(!glob("lab_door", "lab_door2"));
}
