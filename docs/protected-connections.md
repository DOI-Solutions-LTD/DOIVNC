# Protected remote connections

Quick Connect and new VNC, RDP and SSH profiles require protection. Existing saved profiles with an automatic or named legacy method keep their saved settings. Choose Compatibility in a saved profile to connect to a peer that needs it. Use this viewer or a later release for protected profiles. Earlier releases predate this policy.

| Protocol | Protected transport | Peer and user authentication | Explicit compatibility |
| --- | --- | --- | --- |
| VNC | VeNCrypt X509Plain over TLS 1.3, X25519MLKEM768 and AES-256-GCM | A trusted CA and hostname, or a previously provisioned SHA-256 fingerprint of the DER SubjectPublicKeyInfo. The viewer verifies the server before sending the account name or password. | The saved security method controls legacy VNC password, None, Apple, RSA-AES and other VeNCrypt subtypes. |
| RDP | Direct TLS 1.3, X25519MLKEM768 and AES-256-GCM. The protected client refuses RD Gateway, legacy TLS and logon fallback. | The same TLS identity policy, followed by mandatory CredSSP. The qualified desktop uses NTLMv2. The client omits the pre-TLS user cookie and refuses TLS-only servers before sending account credentials. | The saved RDP settings control the allowed logon and TLS methods. |
| SSH terminal, tunnel and SFTP | mlkem768x25519-sha256 and aes256-gcm@openssh.com | A provisioned SSH host-key fingerprint and the saved account method. The OpenSSH fixture used an Ed25519 host key and a disposable password. Unknown and changed keys stop authentication. | The saved compatibility profile uses the SSH library's available algorithms and host-key enrollment flow. |

Provision a private server's public-key fingerprint using an authenticated source. For TLS the measured fingerprint is `openssl x509 -in server.crt -pubkey -noout | openssl pkey -pubin -outform DER | openssl dgst -sha256`. Use the server's configured hostname or IP address and port as the pin's endpoint. The SSH host key has its own store and fingerprint format.

The protected transports currently use ML-KEM-768 hybrid groups. The pinned rustls 0.23.46 AWS-LC provider exposes standalone ML-KEM-1024 and no P-384/ML-KEM-1024 hybrid. The qualified ECDSA TLS and Ed25519 SSH peer signatures, CredSSP/NTLMv2, and the SSH public-key user methods are classical identity surfaces. Kerberos is a separate feature in rdp-auth. A Kerberos domain and hardware-backed user keys were outside this controlled matrix.

## Reproduce the running-client checks

Compile the application drivers and probes on the build host.

```sh
cargo check --locked -p deskvncviewer
cargo build --locked -p rdp-core --example rdp_probe
cargo test --locked --no-run -p vnc-core --test protected_vnc
cargo test --locked --no-run -p vnc-store --test protected_vnc_recovery
cargo test --locked --no-run -p ssh-transport --test protected_ssh
cargo test --locked --no-run -p vnc-files --test protected_sftp
```

Mount the checkout read-only at `/build` in each disposable peer container. The fixtures create temporary local identities and listen on loopback. Run these commands in a clean container, with `/build/target` containing the Linux executables. The VNC case uses Fedora 44 with TigerVNC, hybrid-capable GnuTLS, PAM and OpenSSL. The RDP case uses FreeRDP shadow, WinPR utilities, OpenSSL and Xvfb. The SSH case uses OpenSSH with hybrid KEX, its internal SFTP subsystem, and OpenSSL.

```sh
cd /build
DVV_TEST_BINARY=$(find target/debug/deps -maxdepth 1 -type f -executable -name 'protected_vnc-[0-9a-f]*' -print -quit) \
DVV_RECOVERY_BINARY=$(find target/debug/deps -maxdepth 1 -type f -executable -name 'protected_vnc_recovery-*' -print -quit) \
    scripts/qualify-protected-vnc.sh

DVV_RDP_BINARY=/build/target/debug/examples/rdp_probe scripts/qualify-protected-rdp.sh

DVV_TEST_BINARY=$(find target/debug/deps -maxdepth 1 -type f -executable -name 'protected_ssh-*' -print -quit) \
DVV_SFTP_BINARY=$(find target/debug/deps -maxdepth 1 -type f -executable -name 'protected_sftp-*' -print -quit) \
    scripts/qualify-protected-ssh.sh
```

The VNC and RDP checks read delivered frames. The SSH check reads a command's output, and the SFTP check reads a directory listing. The vault check closes and reopens the profile database and the encrypted credential file. It rejects a wrong master password and uses the recovered profile, pin and account to open the same desktop.
