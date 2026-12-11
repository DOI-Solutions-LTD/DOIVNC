use std::process::Command;

use tempfile::tempdir;
use vnc_store::{CertPin, CredentialStore, HostProfile, Store, StoredCredentials};

#[test]
#[ignore = "requires the disposable TigerVNC server and its client test executable"]
fn reopen_protected_profile_and_connect() {
    let dir = tempdir().unwrap();
    let port = std::env::var("DVV_TEST_PORT")
        .unwrap()
        .parse::<u16>()
        .unwrap();
    let master = std::env::var("DVV_TEST_MASTER").unwrap();
    let id = {
        let store = Store::open(Some(dir.path().to_owned())).unwrap();
        let profile = HostProfile {
            address: "127.0.0.1".into(),
            port,
            security_pref: Some("protected".into()),
            ..HostProfile::default()
        };
        store.save_host(&profile).unwrap();
        store
            .save_cert_pin(&CertPin {
                host: profile.address.clone(),
                port,
                scheme: "tls".into(),
                sha256_spki: std::env::var("DVV_TEST_PIN").unwrap(),
                subject: "disposable TigerVNC peer".into(),
                first_trusted_at: 0,
                last_seen_at: 0,
                security_type: Some("vencrypt".into()),
            })
            .unwrap();
        let credentials = CredentialStore::new_with_file_backend(dir.path().to_owned());
        credentials.unlock(&master).unwrap();
        credentials
            .save(
                &profile.id,
                &StoredCredentials {
                    vencrypt_user: Some("dvvaudit".into()),
                    vencrypt_pass: Some(std::env::var("DVV_TEST_PASSWORD").unwrap()),
                    ..StoredCredentials::default()
                },
            )
            .unwrap();
        profile.id
    };
    let store = Store::open(Some(dir.path().to_owned())).unwrap();
    let profile = store.get_host(&id).unwrap().unwrap();
    assert!(profile.protected());
    let pin = store
        .get_cert_pin(&profile.address, profile.port, "tls")
        .unwrap()
        .unwrap();
    let credentials = CredentialStore::new_with_file_backend(dir.path().to_owned());
    assert!(credentials.unlock("incorrect disposable master").is_err());
    credentials.unlock(&master).unwrap();
    let recovered = credentials.load(&id).unwrap().unwrap();
    let status = Command::new(std::env::var_os("DVV_TEST_BINARY").unwrap())
        .env_remove("DVV_TEST_MASTER")
        .env("DVV_TEST_PORT", profile.port.to_string())
        .env("DVV_TEST_PROFILE", profile.security_pref.unwrap())
        .env("DVV_TEST_PIN", pin.sha256_spki)
        .env("DVV_TEST_USER", recovered.vencrypt_user.unwrap())
        .env("DVV_TEST_PASSWORD", recovered.vencrypt_pass.unwrap())
        .env("DVV_TEST_EXPECT", "frame")
        .args(["--ignored", "--exact", "running_vnc_session", "--nocapture"])
        .status()
        .unwrap();
    assert!(status.success());
}
