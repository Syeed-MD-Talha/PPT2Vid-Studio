//! Opt-in integration check using actual local model assets.
use rust_kitten_tts::{KittenEngine, SAMPLE_RATE};

#[test]
#[ignore = "requires local native libraries and model assets; run setup.ps1 first"]
fn real_model_and_repeated_calls_produce_finite_audio() -> anyhow::Result<()> {
    let assets =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/models/mini");
    let mut engine = KittenEngine::load(&assets, 2)?;
    for voice in ["Jasper", "Luna"] {
        let mut samples = 0;
        engine.synthesize_chunks("Welcome to the Rust speech test.", voice, 0.9, |chunk| {
            assert!(chunk.iter().all(|s| s.is_finite()));
            assert!(chunk.iter().any(|s| s.abs() > 0.001));
            samples += chunk.len();
            Ok(())
        })?;
        assert!(samples > SAMPLE_RATE as usize / 2);
    }
    assert!(engine
        .synthesize_chunks("hello", "Missing", 1.0, |_| Ok(()))
        .is_err());
    assert!(engine
        .synthesize_chunks("hello", "Jasper", 0.0, |_| Ok(()))
        .is_err());
    assert!(engine
        .synthesize_chunks("hello", "Jasper", f32::NAN, |_| Ok(()))
        .is_err());
    assert!(engine
        .synthesize_chunks("  ", "Jasper", 1.0, |_| Ok(()))
        .is_err());
    let cancelled = std::sync::atomic::AtomicBool::new(true);
    let output = std::env::temp_dir().join(format!("kitten-cancel-{}.wav", std::process::id()));
    assert!(engine
        .synthesize_to_wav_cancellable("Cancelled speech.", "Jasper", 1.0, &output, &cancelled)
        .is_err());
    assert!(
        !output.exists(),
        "Cancelled requests must not create output"
    );
    Ok(())
}
