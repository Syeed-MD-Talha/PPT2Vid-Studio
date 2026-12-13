#[cfg(windows)]
#[test]
#[ignore = "requires an interactive Windows Credential Manager session"]
fn windows_credential_manager_round_trip_without_touching_provider_keys() {
    let account = format!("smoke-{}", uuid::Uuid::new_v4());
    let entry = keyring::Entry::new("PPT2Vid Studio Test", &account).unwrap();
    entry
        .set_password("local-integration-test-only-not-an-api-key")
        .unwrap();
    let retrieved = entry.get_password();
    let cleanup = entry.delete_credential();
    assert_eq!(
        retrieved.unwrap(),
        "local-integration-test-only-not-an-api-key"
    );
    cleanup.unwrap();
    assert!(matches!(entry.get_password(), Err(keyring::Error::NoEntry)));
}
