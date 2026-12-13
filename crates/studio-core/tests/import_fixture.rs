use studio_core::import::extract_pptx;
#[test]
fn five_slides_have_stable_ids_text_notes_and_honest_group_fallback() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/five-slides.pptx");
    let first = extract_pptx(&fixture).unwrap();
    let second = extract_pptx(&fixture).unwrap();
    assert_eq!(first.len(), 5);
    for (i, (a, b)) in first.iter().zip(second.iter()).enumerate() {
        assert_eq!(a.index, i);
        assert_eq!(a.id, b.id);
        assert!(!a.notes.is_empty());
        assert!(!a.text.is_empty());
        assert!(a
            .elements
            .iter()
            .all(|e| ["highlight_only", "staged_reveal"].contains(&e.reveal_capability.as_str())));
    }
    assert!(first[1].warnings.iter().any(|w| w.contains("Grouped")));
    assert!(first[3].warnings.iter().any(|w| w.contains("Charts")));
}
