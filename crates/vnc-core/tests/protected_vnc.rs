mod common;

use common::{
    options, spawn_session, MockConfig, MockServer, DEFAULT_TIMEOUT, SEC_NONE, SEC_VENCRYPT,
};
use vnc_core::{PinScheme, SessionEvent, VncOptions};

#[tokio::test]
async fn protected_rejects_unencrypted_connections() {
    for methods in [&[SEC_NONE][..], &[SEC_VENCRYPT][..]] {
        let server = MockServer::start(MockConfig::new().security(methods)).await;
        let mut opts = options(server.port());
        opts.vnc_mut().security_pref = Some(VncOptions::PROTECTED.into());
        opts.reconnect.enabled = false;
        let (session, mut events) = spawn_session(opts);
        let reason = events
            .wait(DEFAULT_TIMEOUT, "prohibited security rejection", |ev| {
                if let SessionEvent::Error(reason) = ev {
                    Some(reason.to_owned())
                } else {
                    None
                }
            })
            .await;
        assert!(
            reason.contains("security") || reason.contains("X509Plain"),
            "{reason}"
        );
        assert!(!events.any(|e| matches!(e, SessionEvent::CredentialsRequired(_))));
        session.shutdown();
    }
}

/// Runs against the disposable TigerVNC server configured by the operator.
#[tokio::test]
#[ignore = "requires a disposable TigerVNC server on loopback"]
async fn running_vnc_session() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .try_init();
    let port = std::env::var("DVV_TEST_PORT")
        .unwrap()
        .parse::<u16>()
        .unwrap();
    let reconnect_marker = std::env::var_os("DVV_RECONNECT_MARKER");
    let mut opts = options(port);
    opts.vnc_mut().security_pref = Some(std::env::var("DVV_TEST_PROFILE").unwrap());
    opts.reconnect.enabled = reconnect_marker.is_some();
    opts.cert_pins
        .set(PinScheme::Tls, std::env::var("DVV_TEST_PIN").ok());
    opts.credentials.username =
        Some(std::env::var("DVV_TEST_USER").unwrap_or_else(|_| "dvvaudit".into()));
    opts.credentials.password = std::env::var("DVV_TEST_PASSWORD").ok();
    let expected = std::env::var("DVV_TEST_EXPECT").unwrap();
    let (session, mut events) = spawn_session(opts);
    if expected == "frame" {
        events.wait_connected(DEFAULT_TIMEOUT).await;
        let (rects, _) = events.wait_framebuffer(DEFAULT_TIMEOUT).await;
        assert!(!rects.is_empty());
        println!(
            "RFB connected and decoded {} framebuffer rectangle(s)",
            rects.len()
        );
        if let Some(marker) = reconnect_marker {
            std::fs::write(marker, b"frame").unwrap();
            events
                .wait_state(DEFAULT_TIMEOUT, "reconnect", |s| {
                    matches!(s, vnc_core::SessionState::Reconnecting { .. }).then_some(())
                })
                .await;
            events.wait_connected(DEFAULT_TIMEOUT).await;
            let (rects, _) = events.wait_framebuffer(DEFAULT_TIMEOUT).await;
            assert!(!rects.is_empty());
            println!("The same protected session reconnected and decoded a new framebuffer");
        }
    } else {
        let reason = events
            .wait(DEFAULT_TIMEOUT, "expected connection rejection", |ev| {
                if let SessionEvent::Error(reason) = ev {
                    Some(reason.to_owned())
                } else {
                    None
                }
            })
            .await;
        assert!(
            reason.to_lowercase().contains(&expected.to_lowercase()),
            "{reason}"
        );
        assert!(!events.any(|e| matches!(e, SessionEvent::CredentialsRequired(_))));
        println!("RFB rejected before credential prompt: {reason}");
    }
    session.shutdown();
}
