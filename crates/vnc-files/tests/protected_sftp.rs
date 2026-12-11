use parking_lot::Mutex;
use std::sync::Arc;
use vnc_files::{FileTransferConfig, HostKeyStore, SftpSession, SshAuth};

#[tokio::test]
#[ignore = "requires the disposable OpenSSH SFTP fixture"]
async fn protected_file_listing() {
    let mut cfg = FileTransferConfig::new("127.0.0.1", "dvvaudit");
    cfg.ssh.port = std::env::var("DVV_TEST_PORT").unwrap().parse().unwrap();
    cfg.ssh.protected = true;
    cfg.ssh.auth = SshAuth::Password(std::env::var("DVV_TEST_PASSWORD").unwrap());
    let mut pins = HostKeyStore::new();
    pins.trust(
        &cfg.ssh.host,
        cfg.ssh.port,
        "ssh-ed25519",
        &std::env::var("DVV_TEST_PIN").unwrap(),
        0,
    );
    let session = SftpSession::connect(cfg, Arc::new(Mutex::new(pins)))
        .await
        .unwrap();
    let expected = std::env::var("DVV_SFTP_DIRECTORY").unwrap();
    let files = session.list_dir(&expected).await.unwrap();
    assert!(files.iter().any(|f| f.name == "protected-fixture"));
    session.close().await.unwrap();
    println!("SFTP listed protected-fixture on the authenticated peer");
}
