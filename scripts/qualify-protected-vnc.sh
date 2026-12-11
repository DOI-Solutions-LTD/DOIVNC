#!/bin/sh
# Run inside a disposable Fedora TigerVNC container with the test binary mounted.
set -eu
: "${DVV_TEST_BINARY:?set the path of the protected_vnc integration test executable}"
test -e /.dockerenv
[ "$(id -u)" -eq 0 ]
umask 077
useradd --no-create-home dvvaudit
DVV_TEST_PASSWORD=$(openssl rand -hex 24)
printf 'dvvaudit:%s\n' "$DVV_TEST_PASSWORD" | chpasswd
export DVV_TEST_PASSWORD
printf '%s\n' 'auth required pam_unix.so' 'account required pam_unix.so' > /etc/pam.d/dvv-fixture
mkdir -p /tmp/.X11-unix
chmod 1777 /tmp/.X11-unix
fixture=$(mktemp -d)
cleanup() {
    if [ -n "${server_pid:-}" ]; then
        kill "$server_pid" 2>/dev/null || true
        wait "$server_pid" 2>/dev/null || true
    fi
    rm -f /etc/pam.d/dvv-fixture
    userdel dvvaudit
    rm -rf "$fixture"
}
trap cleanup EXIT
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-384 -nodes -keyout "$fixture/key.pem" -out "$fixture/cert.pem" -days 1 -subj /CN=localhost >/dev/null 2>&1
pin=$(openssl x509 -in "$fixture/cert.pem" -pubkey -noout | openssl pkey -pubin -outform DER | openssl dgst -sha256 | awk '{print $NF}')
peer() {
    mode=$1
    cipher=$2
    if [ -n "${server_pid:-}" ]; then kill "$server_pid"; wait "$server_pid" || true; fi
    Xvnc :51 -localhost -geometry 128x96 -rfbport 5951 -desktop "DOI disposable desktop" -SecurityTypes "$mode" -PAMService dvv-fixture -PlainUsers dvvaudit -X509Cert "$fixture/cert.pem" -X509Key "$fixture/key.pem" -GnuTLSPriority "$cipher" >"$fixture/xvnc.log" 2>&1 &
    server_pid=$!
    sleep 1
    kill -0 "$server_pid" || { tail -10 "$fixture/xvnc.log"; exit 1; }
}
run_case() {
  printf 'case %s\n' "$1"
  export DVV_TEST_PIN="$2" DVV_TEST_EXPECT="$3" DVV_TEST_PROFILE="$4" DVV_TEST_PORT=5951
  [ "$2" != missing ] || unset DVV_TEST_PIN
  "$DVV_TEST_BINARY" --ignored --exact running_vnc_session --nocapture >"$fixture/case.log" 2>&1 || { tail -18 "$fixture/case.log"; tail -10 "$fixture/xvnc.log"; exit 1; }
  sed -n '/TLS peer handshake completed/p;/RFB connected and decoded/p;/same protected session reconnected/p;/RFB rejected before/p;/test result:/p' "$fixture/case.log" | sed -E 's/\x1B\[[0-9;]*[mK]//g'
}
Xvnc -version 2>&1 | grep 'TigerVNC'
gnutls-cli --version | head -1
peer X509Plain NORMAL:-GROUP-ALL:+GROUP-X25519-MLKEM768
run_case hybrid "$pin" frame protected
export DVV_RECONNECT_MARKER="$fixture/first-frame"
run_case reconnect "$pin" frame protected &
client_pid=$!
for tick in $(seq 1 100); do
    [ ! -e "$DVV_RECONNECT_MARKER" ] || break
    sleep 0.05
done
test -e "$DVV_RECONNECT_MARKER"
peer X509Plain NORMAL:-GROUP-ALL:+GROUP-X25519-MLKEM768
wait "$client_pid"
unset DVV_RECONNECT_MARKER
if [ -n "${DVV_RECOVERY_BINARY:-}" ]; then
    DVV_TEST_MASTER=$(openssl rand -hex 24)
    export DVV_TEST_MASTER DVV_TEST_PORT=5951 DVV_TEST_PIN="$pin"
    "$DVV_RECOVERY_BINARY" --ignored --exact reopen_protected_profile_and_connect --nocapture
fi
run_case unknown-peer missing "CA-verified" protected
run_case changed-pin 0000000000000000000000000000000000000000000000000000000000000000 "identity has changed" protected
peer X509Plain NORMAL:-GROUP-ALL:+GROUP-X25519
run_case classical-group "$pin" "tls" protected
peer Plain NORMAL
run_case cleartext missing "X509Plain" protected
peer None NORMAL
run_case anonymous missing "requires VeNCrypt" protected
run_case explicit-compatibility missing frame none
