#[test]
#[ignore = "requires cargo run --release -p studio-core --bin reveal-smoke"]
fn clean_states_hide_future_nodes_and_final_pixels_match_original() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/reveal-smoke");
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("report.json")).unwrap()).unwrap();
    let first = image::open(root.join(report["stages"][0]["image"].as_str().unwrap()))
        .unwrap()
        .to_rgb8();
    let last = image::open(root.join(report["stages"][5]["image"].as_str().unwrap()))
        .unwrap()
        .to_rgb8();
    let original = image::open(root.join("original/page-1.png"))
        .unwrap()
        .to_rgb8();
    assert_eq!(last.dimensions(), original.dimensions());
    assert_eq!(
        last.as_raw(),
        original.as_raw(),
        "Final reveal must match faithful source raster"
    );
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/workflow-six-nodes.pptx");
    let slide = studio_core::import::extract_pptx(&source)
        .unwrap()
        .remove(0);
    for (index, name) in [
        "Clinician",
        "Triage",
        "Scheduler",
        "Coder",
        "Sandbox",
        "Verifier",
    ]
    .iter()
    .enumerate()
    {
        let bbox = slide
            .elements
            .iter()
            .find(|e| e.text == *name)
            .unwrap()
            .bbox
            .as_ref()
            .unwrap();
        let x = ((bbox.x + bbox.w * 0.2) * first.width() as f64) as u32;
        let y = ((bbox.y + bbox.h * 0.2) * first.height() as f64) as u32;
        if index == 0 {
            assert_eq!(first.get_pixel(x, y), last.get_pixel(x, y));
        } else {
            assert_eq!(
                first.get_pixel(x, y).0,
                [20, 35, 45],
                "Future node {name} was already visible"
            );
            assert_ne!(first.get_pixel(x, y), last.get_pixel(x, y));
        }
    }
}
