#!/bin/sh
# Run inside a disposable container with FreeRDP shadow, Xvfb and the viewer probe.
set -eu
: "${DVV_RDP_BINARY:?set the path of the rdp_probe example executable}"
test -e /.dockerenv
umask 077
f=$(mktemp -d)
export HOME="$f" DISPLAY=:56
Xvfb "$DISPLAY" -screen 0 320x240x24 -nolisten tcp >"$f/x.log" 2>&1 &
xpid=$!
trap 'kill "${pid:-}" "$xpid" 2>/dev/null || true; rm -rf "$f"' EXIT
export RDP_HOST=127.0.0.1 RDP_USER=dvvaudit RDP_PORT=33452 RDP_SECS=1 RUST_LOG=info
RDP_PASS=$(openssl rand -hex 24)
export RDP_PASS
winpr-hash -u "$RDP_USER" -p "$RDP_PASS" -f sam >"$f/sam"
peer() {
    if [ -n "${pid:-}" ]; then kill "$pid"; wait "$pid" || true; fi
    cat >"$f/groups.cnf" <<EOF
openssl_conf = openssl_init
[openssl_init]
ssl_conf = ssl_sect
[ssl_sect]
system_default = transport
[transport]
Groups = $1
EOF
    OPENSSL_CONF="$f/groups.cnf" freerdp-shadow-cli "/port:$RDP_PORT" /bind-address:127.0.0.1 \
        "/sec:$2" "/sam-file:$f/sam" > "$f/peer.log" 2>&1 < /dev/null &
    pid=$!
    sleep 1
    kill -0 "$pid"
}
run_case() {
    printf 'case %s\n' "$1"
    export RDP_PROFILE="$2" RDP_CERT_PIN="$3"
    [ "$3" != missing ] || unset RDP_CERT_PIN
    # An idle desktop can stop sending events. Bound the probe independently.
    timeout 8 "$DVV_RDP_BINARY" > "$f/app.log" 2>&1 || test "$?" = 124
    grep -Fi "$4" "$f/app.log" >/dev/null || { grep -Ei 'state:|error:|first frame|handshake completed' "$f/app.log" | tail -10; exit 1; }
    sed -n '/TLS peer handshake completed/p;/network level authentication succeeded/p;/FIRST FRAME/p;/state: Disconnected/p' "$f/app.log" | sed -E 's/\x1B\[[0-9;]*[mK]//g'
    if [ "$4" != 'FIRST FRAME' ]; then
        if grep -Eq 'network level authentication succeeded|FIRST FRAME' "$f/app.log"; then exit 1; fi
    fi
}
freerdp-shadow-cli /version | head -1
peer X25519MLKEM768 nla
pin=$(openssl x509 -in "$f/.config/freerdp/shadow/shadow.crt" -pubkey -noout | openssl pkey -pubin -outform DER | openssl dgst -sha256 | awk '{print $NF}')
run_case hybrid protected "$pin" 'FIRST FRAME'
run_case reconnect protected "$pin" 'FIRST FRAME'
run_case unknown-peer protected missing 'CA-verified'
run_case changed-pin protected 0000000000000000000000000000000000000000000000000000000000000000 'changed'
peer X25519 nla
run_case classical-only protected "$pin" 'handshake'
run_case explicit-compatibility compatibility "$pin" 'FIRST FRAME'
peer X25519MLKEM768 tls
run_case tls-only protected "$pin" 'network level authentication'
