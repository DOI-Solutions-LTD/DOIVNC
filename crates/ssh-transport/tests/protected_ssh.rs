use std::sync::Arc;

use parking_lot::Mutex;
use ssh_transport::{connect_and_authenticate, HostKeyStore, SshAuth, SshConfig};

/// The fixture owns its sshd, disposable account and out-of-band host key.
#[tokio::test]
#[ignore = "requires a disposable OpenSSH server on loopback"]
async fn running_ssh_channel() {
    let port = std::env::var("DVV_TEST_PORT")
        .unwrap()
        .parse::<u16>()
        .unwrap();
    let mut cfg = SshConfig::new("127.0.0.1", "dvvaudit");
    cfg.port = port;
    cfg.protected = std::env::var("DVV_TEST_PROFILE").unwrap() == "protected";
    cfg.auth = SshAuth::Password(std::env::var("DVV_TEST_PASSWORD").unwrap());
    let mut pins = HostKeyStore::new();
    if let Ok(pin) = std::env::var("DVV_TEST_PIN") {
        pins.trust(&cfg.host, port, "ssh-ed25519", &pin, 0);
    }
    let expected = std::env::var("DVV_TEST_EXPECT").unwrap();
    let result = connect_and_authenticate(&cfg, Arc::new(Arc::new(Mutex::new(pins)))).await;
    if expected != "channel" {
        let reason = match result {
            Ok(_) => panic!("session unexpectedly authenticated"),
            Err(e) => e.to_string(),
        };
        assert!(
            reason.to_lowercase().contains(&expected.to_lowercase()),
            "{reason}"
        );
        println!("SSH connection refused: {reason}");
        return;
    }
    let handle = result.unwrap();
    let mut channel = handle.channel_open_session().await.unwrap();
    channel
        .exec(true, "printf protected-fixture")
        .await
        .unwrap();
    let mut output = Vec::new();
    while let Some(message) = channel.wait().await {
        if let russh::ChannelMsg::Data { data } = message {
            output.extend_from_slice(&data);
        }
    }
    assert_eq!(output, b"protected-fixture");
    println!("SSH command returned protected-fixture");
}
