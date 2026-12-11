#!/bin/sh
# Run inside a disposable OpenSSH container with the SSH transport test mounted.
set -eu
: "${DVV_TEST_BINARY:?set the path of the protected_ssh test executable}"
test -e /.dockerenv
[ "$(id -u)" -eq 0 ]
umask 077
useradd --no-create-home dvvaudit
DVV_TEST_PASSWORD=$(openssl rand -hex 24)
printf 'dvvaudit:%s\n' "$DVV_TEST_PASSWORD" | chpasswd
export DVV_TEST_PASSWORD
fixture=$(mktemp -d)
cleanup() {
    if [ -n "${server_pid:-}" ]; then
        kill "$server_pid" 2>/dev/null || true
        wait "$server_pid" 2>/dev/null || true
    fi
    userdel dvvaudit
    rm -rf "$fixture"
}
trap cleanup EXIT
install -d -m755 /run/sshd
ssh-keygen -q -N '' -t ed25519 -f "$fixture/host"
pin=$(ssh-keygen -lf "$fixture/host.pub" | awk '{print $2}')
peer() {
    if [ -n "${server_pid:-}" ]; then kill "$server_pid"; wait "$server_pid" || true; fi
    /usr/sbin/sshd -D -e -f /dev/null -o ListenAddress=127.0.0.1 -p 22451 \
      -h "$fixture/host" -o "KexAlgorithms=$1" -o Ciphers=aes256-gcm@openssh.com \
      -o "Subsystem=sftp internal-sftp" -o AllowUsers=dvvaudit -o PasswordAuthentication=yes -o LogLevel=DEBUG1 \
      > "$fixture/peer.log" 2>&1 &
    server_pid=$!
    sleep 1; kill -0 "$server_pid"
}
run_case() {
    printf 'case %s\n' "$1"
    export DVV_TEST_PORT=22451 DVV_TEST_PROFILE="$2" DVV_TEST_PIN="$3" DVV_TEST_EXPECT="$4"
    [ "$3" != missing ] || unset DVV_TEST_PIN
    "$DVV_TEST_BINARY" --ignored --exact running_ssh_channel --nocapture
}
peer mlkem768x25519-sha256
run_case hybrid protected "$pin" channel
grep -E 'kex: (algorithm|host key algorithm|server->client cipher)' "$fixture/peer.log" | head -3
run_case reconnect protected "$pin" channel
if [ -n "${DVV_SFTP_BINARY:-}" ]; then
    DVV_SFTP_DIRECTORY=$(mktemp -d)
    export DVV_SFTP_DIRECTORY DVV_TEST_PIN="$pin" DVV_TEST_PORT=22451
    touch "$DVV_SFTP_DIRECTORY/protected-fixture"
    chmod 755 "$DVV_SFTP_DIRECTORY"
    "$DVV_SFTP_BINARY" --ignored --exact protected_file_listing --nocapture
    rm -rf "$DVV_SFTP_DIRECTORY"
fi
run_case unknown-peer protected missing "provisioned host key"
run_case changed-key protected SHA256:1111111111111111111111111111111111111111111 "changed"
peer curve25519-sha256
run_case classical-only protected "$pin" "algorithm"
run_case explicit-compatibility compatibility "$pin" channel
