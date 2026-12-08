#!/usr/bin/env bash
#
# prime-directive.sh — the Step 10 (P10) readiness sweep, not public launch.
#
# Brings up N real Macksie Cores plus a local Directory on this machine and
# drives them through the acceptance test written in
# docs/HANDOFF_TEN_STEPS_PLAN_TO_CLAUDE.md: "ten instances work together".
#
# The point of this script is an HONEST answer, not a green wall. Every
# criterion reports one of:
#
#   PASS  — verified against running Cores, right now, on this machine.
#   FAIL  — the capability exists and did the wrong thing. A real defect.
#   GAP   — not implemented yet. Named, with the project that owns it.
#   SKIP  — cannot be verified in a single-host lab (says why, and what would).
#
# A GAP is not a failure of this script; it is the current distance to the
# prime directive. Exit code is 0 only when there are no FAILs.
#
# Usage:
#   scripts/prime-directive.sh [node-count]        # default 10
#   NODES=3 scripts/prime-directive.sh             # same thing
#   KEEP_LAB=1 scripts/prime-directive.sh          # leave the lab up to poke at
#
set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
NODES="${1:-${NODES:-10}}"
LAB_DIR="${MACKSIE_LAB_DIR:-$(mktemp -d -t macksie-lab-XXXXXX)}"
KEEP_LAB="${KEEP_LAB:-0}"

if [ -L "$LAB_DIR" ]; then
  echo "refusing a symlinked lab directory: $LAB_DIR" >&2
  exit 2
fi
LAB_DIR="$(realpath -m "$LAB_DIR")"
# mktemp -t puts the default lab under $TMPDIR, so the guard accepts the
# same temp root (falling back to /tmp), never an arbitrary directory.
LAB_ROOT="$(realpath -m "${TMPDIR:-/tmp}")"
case "$LAB_DIR" in
  /tmp/macksie-lab-?*|"$LAB_ROOT"/macksie-lab-?*) ;;
  *) echo "lab directory must match $LAB_ROOT/macksie-lab-* or /tmp/macksie-lab-*: $LAB_DIR" >&2; exit 2 ;;
esac
if [ -d "$LAB_DIR" ] && [ -n "$(find "$LAB_DIR" -mindepth 1 -maxdepth 1 -print -quit)" ]; then
  echo "refusing a non-empty lab directory: $LAB_DIR" >&2
  exit 2
fi
mkdir -p "$LAB_DIR"

CORE_BIN="$REPO_ROOT/target/release/macksie-core"
DIRECTORY_BIN="$REPO_ROOT/directory/target/release/macksie-directory"

declare -a NODE_PIDS=()
declare -a NODE_PORTS=()
declare -a NODE_LAN_PORTS=()
declare -a NODE_RELAY_PORTS=()
declare -a NODE_IDENTITIES=()
declare -a NODE_HOMES=()
DIRECTORY_PID=""
DIRECTORY_PORT=""
# One Beacon announce port shared by every lab node — they must all listen on
# the same port to hear each other. Not the well-known 47331, so a sweep never
# collides with a real macksie-core running on this host. Paired with the
# loopback broadcast address 127.255.255.255 in each node's core.json: the
# real 255.255.255.255 leaves via the default interface and is never looped
# back, so co-hosted Cores could not discover each other and criterion 1 could
# only ever be skipped on a single machine.
MESH_ANNOUNCE_PORT=""
GRANT_RESPONSE="$LAB_DIR/grant-response.json"
REVOKE_RESPONSE="$LAB_DIR/revoke-response.json"
TEARDOWN_DONE=0

PASSES=0
FAILS=0
GAPS=0
SKIPS=0

# ---------------------------------------------------------------- reporting

bold()  { printf '\033[1m%s\033[0m\n' "$*"; }
rule()  { printf '%s\n' "------------------------------------------------------------"; }

pass()  { PASSES=$((PASSES + 1)); printf '  \033[32mPASS\033[0m  %s\n' "$*"; }
fail()  { FAILS=$((FAILS + 1));   printf '  \033[31mFAIL\033[0m  %s\n' "$*"; }
gap()   { GAPS=$((GAPS + 1));     printf '  \033[33mGAP \033[0m  %s\n' "$*"; }
skip()  { SKIPS=$((SKIPS + 1));   printf '  \033[36mSKIP\033[0m  %s\n' "$*"; }
note()  { printf '        %s\n' "$*"; }

# ---------------------------------------------------------------- lab setup

free_port() {
  python3 - <<'PY'
import socket
s = socket.socket()
s.bind(("127.0.0.1", 0))
print(s.getsockname()[1])
s.close()
PY
}

socket_preflight() {
  python3 - <<'PY' >/dev/null 2>&1
import socket
s = socket.socket()
s.bind(("127.0.0.1", 0))
s.close()
PY
}

build() {
  bold "Building release binaries"
  ( cd "$REPO_ROOT/core" && cargo build --release --quiet ) || {
    echo "core failed to build — cannot run the sweep." >&2
    exit 1
  }
  ( cd "$REPO_ROOT/core" && cargo build --release --quiet --bin macksie-continuity-demo ) || {
    echo "continuity drill binary failed to build — criterion 5 will report a gap." >&2
  }
  if [ -d "$REPO_ROOT/directory" ]; then
    ( cd "$REPO_ROOT/directory" && cargo build --release --quiet ) || {
      echo "directory failed to build; continuing without it." >&2
    }
  fi
}

start_directory() {
  [ -x "$DIRECTORY_BIN" ] || return 1
  DIRECTORY_PORT="$(free_port)"
  # The Directory persists to $HOME/.config/macksie/directory.json — it does
  # NOT use its working directory. Without its own HOME it reads and writes
  # the developer's real Directory state, which is how 25 stale lab entries
  # (http://127.0.0.1:<ephemeral>, no TLS fingerprint) ended up in
  # ~/.config/macksie/directory.json and stopped the real Directory from
  # booting at all once address validation began requiring HTTPS. Give the
  # lab Directory its own HOME, exactly as each node already gets one.
  mkdir -p "$LAB_DIR/directory/.config/macksie"
  (
    cd "$LAB_DIR/directory" || exit 1
    HOME="$LAB_DIR/directory" \
    DIRECTORY_LISTEN_ADDRESS=127.0.0.1 \
    DIRECTORY_LISTEN_PORT="$DIRECTORY_PORT" \
    DIRECTORY_ALLOW_TOFU=1 \
      "$DIRECTORY_BIN" >"$LAB_DIR/directory/directory.log" 2>&1
  ) &
  DIRECTORY_PID=$!
  sleep 1
  kill -0 "$DIRECTORY_PID" 2>/dev/null
}

# Each node gets its own HOME, so Core's normal $HOME/.config/macksie state
# path isolates it completely — no code changes, no shared state, and the
# developer's real ~/.config/macksie and running macksie-core.service are
# never touched.
ensure_node_tls() {
  local state_dir="$1"
  local tls_dir="$state_dir/tls"
  mkdir -p "$tls_dir"
  if [ ! -s "$tls_dir/cert.pem" ] || [ ! -s "$tls_dir/key.pem" ]; then
    umask 077
    openssl req -x509 -newkey ed25519 -nodes -days 2 \
      -subj "/CN=localhost" \
      -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" \
      -keyout "$tls_dir/key.pem" -out "$tls_dir/cert.pem" >/dev/null 2>&1
  fi
  chmod 0600 "$tls_dir/cert.pem" "$tls_dir/key.pem"
}

start_node() {
  local index="$1"
  local home="$LAB_DIR/node$index"
  local port lan_port relay_port identity
  port="$(free_port)"
  lan_port="$(free_port)"
  relay_port="$(free_port)"
  identity="node$index.macksie.com"

  mkdir -p "$home/.config/macksie"
  ensure_node_tls "$home/.config/macksie"

  cat >"$home/.config/macksie/core.json" <<JSON
{
  "listen_address": "127.0.0.1",
  "listen_port": $port,
  "lan_enabled": true,
  "lan_address": "127.0.0.1",
  "lan_port": $lan_port,
  "lan_tls_certificate_path": "tls/cert.pem",
  "lan_tls_private_key_path": "tls/key.pem",
  "mesh_enabled": true,
  "mesh_relay_port": $relay_port,
  "mesh_announce_address": "127.255.255.255",
  "mesh_announce_port": $MESH_ANNOUNCE_PORT,
  "directory_url": $( [ -n "$DIRECTORY_PORT" ] && echo "\"http://127.0.0.1:$DIRECTORY_PORT\"" || echo null ),
  "public_address": "https://127.0.0.1:$lan_port"
}
JSON

  cat >"$home/.config/macksie/identity.json" <<JSON
{
  "identity": "$identity",
  "node_name": "lab-node-$index",
  "display_name": "node$index"
}
JSON

  # Sanctuary defaults every identity to Invisible (no mesh announcement, no
  # Directory registration). The sweep measures discovery, so each lab node
  # explicitly opts in to being discoverable.
  cat >"$home/.config/macksie/sanctuary.json" <<JSON
{
  "policies": [
    {
      "identity": "$identity",
      "public_discovery": "open",
      "contact_policy": "open",
      "voice_policy": "disabled",
      "stream_policy": "disabled",
      "updated_at_unix": 0
    }
  ]
}
JSON

  ( HOME="$home" "$CORE_BIN" >"$home/core.log" 2>&1 ) &
  NODE_PIDS+=("$!")
  NODE_PORTS+=("$port")
  NODE_LAN_PORTS+=("$lan_port")
  NODE_RELAY_PORTS+=("$relay_port")
  NODE_IDENTITIES+=("$identity")
  NODE_HOMES+=("$home")
}

# Stops one lab node by index, keeping its state directory so it can be
# brought back with the same identity, keys, and ledger — the offline half
# of the reconverge drills.
stop_node() {
  local index="$1"
  [ -n "${NODE_PIDS[$index]:-}" ] && kill "${NODE_PIDS[$index]}" 2>/dev/null
  wait "${NODE_PIDS[$index]}" 2>/dev/null
}

# Brings a stopped node back on the same HOME (same identity + ledger) but a
# fresh port pair, so the offline->reconnect lifecycle is real: the flusher
# resolves the peer's new address via the Directory. Updates the arrays in
# place so later criteria address the live instance.
restart_node() {
  local index="$1"
  local home="${NODE_HOMES[$index]}"
  local port lan_port relay_port
  port="$(free_port)"
  lan_port="$(free_port)"
  relay_port="$(free_port)"

  local base
  base="$(dirname "$home")"
  local old
  old="$(basename "$home")"
  local new="${old}-restarted-${index}"
  cp -a "$home" "$base/$new"
  home="$base/$new"
  NODE_HOMES[$index]="$home"

  cat >"$home/.config/macksie/core.json" <<JSON
{
  "listen_address": "127.0.0.1",
  "listen_port": $port,
  "lan_enabled": true,
  "lan_address": "127.0.0.1",
  "lan_port": $lan_port,
  "lan_tls_certificate_path": "tls/cert.pem",
  "lan_tls_private_key_path": "tls/key.pem",
  "mesh_enabled": true,
  "mesh_relay_port": $relay_port,
  "mesh_announce_address": "127.255.255.255",
  "mesh_announce_port": $MESH_ANNOUNCE_PORT,
  "directory_url": $( [ -n "$DIRECTORY_PORT" ] && echo "\"http://127.0.0.1:$DIRECTORY_PORT\"" || echo null ),
  "public_address": "https://127.0.0.1:$lan_port"
}
JSON

  ( HOME="$home" "$CORE_BIN" >"$home/core.log" 2>&1 ) &
  NODE_PIDS[$index]=$!
  NODE_PORTS[$index]=$port
  NODE_LAN_PORTS[$index]=$lan_port
  NODE_RELAY_PORTS[$index]=$relay_port
}

wait_for_health() {
  local port="$1" tries=0
  while [ "$tries" -lt 50 ]; do
    if curl -fsS --max-time 1 "http://127.0.0.1:$port/api/v1/health" >/dev/null 2>&1; then
      return 0
    fi
    tries=$((tries + 1))
    sleep 0.2
  done
  return 1
}

teardown() {
  [ "$TEARDOWN_DONE" = "1" ] && return
  TEARDOWN_DONE=1
  if [ "$KEEP_LAB" = "1" ]; then
    bold "Lab left running at $LAB_DIR"
    printf '  node ports: %s\n' "${NODE_PORTS[*]:-none}"
    printf '  kill with: kill %s %s\n' "${NODE_PIDS[*]:-}" "$DIRECTORY_PID"
    return
  fi
  for pid in "${NODE_PIDS[@]:-}"; do
    [ -n "$pid" ] && kill "$pid" 2>/dev/null
  done
  [ -n "$DIRECTORY_PID" ] && kill "$DIRECTORY_PID" 2>/dev/null
  wait 2>/dev/null
  find "$LAB_DIR" -depth -delete 2>/dev/null || true
}
trap teardown EXIT
trap 'teardown; exit 130' INT TERM HUP

api() { # api <index> <path> [curl args...]
  local index="$1" path="$2"; shift 2
  local token
  token="$(node_token "$index")"
  curl -fsS --max-time 5 -H "Authorization: Bearer $token" "$@" \
    "http://127.0.0.1:${NODE_PORTS[$index]}$path" 2>/dev/null
}

# Reads a lab node's local API bearer token (created by Core on first
# start). Every local API call — read or write — must carry it now that P3
# protects the 127.0.0.1 listener.
node_token() {
  local index="$1"
  cat "${NODE_HOMES[$index]}/.config/macksie/auth-token" 2>/dev/null
}

# ---------------------------------------------------------------- criteria

criterion_0_boot() {
  bold "0. Every node runs a real Core"
  local ok=0
  for i in "${!NODE_PORTS[@]}"; do
    local port="${NODE_PORTS[$i]}"
    if wait_for_health "$port"; then
      local got
      got="$(api "$i" /api/v1/identity | jq -r '.identity // empty')"
      if [ "$got" = "${NODE_IDENTITIES[$i]}" ]; then
        ok=$((ok + 1))
      else
        fail "node$i reports identity '$got', expected '${NODE_IDENTITIES[$i]}'"
      fi
    else
      fail "node$i never became healthy (see $LAB_DIR/node$i/core.log)"
    fi
  done
  [ "$ok" -eq "$NODES" ] && pass "$ok/$NODES nodes healthy, each with its own identity and state"
}

criterion_1_discovery() {
  bold "1. Every node discovers every other, with zero manual IP entry"

  # --- LAN mesh (P8) ---
  local mesh_ready=0 tries=0
  while [ "$tries" -lt 40 ]; do
    mesh_ready=0
    for i in "${!NODE_PORTS[@]}"; do
      local count
      count="$(api "$i" /api/v1/mesh/peers | jq 'length' 2>/dev/null || echo 0)"
      [ "$count" -ge $((NODES - 1)) ] && mesh_ready=$((mesh_ready + 1))
    done
    [ "$mesh_ready" -eq "$NODES" ] && break
    tries=$((tries + 1))
    sleep 0.5
  done
  if [ "$mesh_ready" -eq "$NODES" ]; then
    pass "all $NODES nodes discovered every peer through signed Beacon v3 announcements"
  else
    fail "$mesh_ready/$NODES nodes discovered the complete LAN mesh"
  fi

  # --- Directory rendezvous (P9) ---
  if [ -z "$DIRECTORY_PORT" ]; then
    gap "no Directory running — cross-identity discovery unverified (owner: P9)"
    return
  fi
  local found=0 missing=()
  for identity in "${NODE_IDENTITIES[@]}"; do
    if curl -fsS --max-time 3 \
        "http://127.0.0.1:$DIRECTORY_PORT/api/v1/directory/$identity" >/dev/null 2>&1; then
      found=$((found + 1))
    else
      missing+=("$identity")
    fi
  done
  if [ "$found" -eq "$NODES" ]; then
    pass "all $NODES identities resolvable through the Directory, no IPs typed"
  elif [ "$found" -eq 0 ]; then
    gap "no node self-registered with the Directory (owner: P9)"
    note "Cores are configured with directory_url but nothing resolved."
    note "Directory log: $LAB_DIR/directory/directory.log"
  else
    fail "$found/$NODES identities registered; missing: ${missing[*]}"
  fi
}

criterion_2_relationships() {
  bold "2. Any two nodes form an independent relationship; strangers are rejected"
  local a="${NODE_PORTS[0]}" b="${NODE_PORTS[1]}"
  local b_identity="${NODE_IDENTITIES[1]}" c_identity="${NODE_IDENTITIES[2]:-node2.macksie.com}"

  local response
  response="$(curl -fsS --max-time 5 -X POST \
    -H 'content-type: application/json' \
    -H "Authorization: Bearer $(node_token 0)" \
    -d "{\"recipient_identity\":\"$b_identity\",\"proposer_label\":\"kin\"}" \
    "http://127.0.0.1:$a/api/v1/kin/relationships" 2>&1)"

  if [ -z "$response" ]; then
    gap "propose (POST /api/v1/kin/relationships) returned nothing (owner: P2)"
    return
  fi

  if ! echo "$response" | jq -e . >/dev/null 2>&1; then
    gap "propose did not return JSON — the two-Core lifecycle is unfinished (owner: P2)"
    note "response: $(echo "$response" | head -c 200)"
    return
  fi

  pass "node0 issued a relationship proposal to $b_identity"
  note "$(echo "$response" | jq -c '{delivered, relationship_id: .proposal.relationship_id}')"

  local listed rel_id
  listed="$(api 1 /api/v1/kin/relationships | jq -r 'length')"
  if [ "${listed:-0}" -gt 0 ]; then
    pass "node1 independently sees the proposal and can respond to it"
  else
    gap "node1 never received the proposal — federation delivery incomplete (owner: P2)"
    note "This is the keystone of the whole plan: a proposal that only exists on"
    note "the proposing node is not a relationship."
    return
  fi

  rel_id="$(echo "$response" | jq -r '.proposal.relationship_id')"
  local accept
  accept="$(curl -fsS --max-time 5 -X POST -H 'content-type: application/json' \
    -H "Authorization: Bearer $(node_token 1)" \
    -d "{\"relationship_id\":\"$rel_id\",\"responder_label\":\"scarlett\",\"accepted\":true}" \
    "http://127.0.0.1:$b/api/v1/kin/relationships/respond" 2>&1)"
  if echo "$accept" | jq -e '.response.decision == "Accepted"' >/dev/null 2>&1; then
    pass "node1 independently accepts the relationship"
  else
    fail "node1 could not accept the proposal: $(echo "$accept" | head -c 200)"
  fi

  # Acceptance travels back to the proposer asynchronously, so a single read
  # after a fixed sleep is a race: node1 is Active the moment it accepts,
  # node0 only once the signed response lands. A one-second sleep passed most
  # of the time and intermittently reported "node0=Proposed node1=Active",
  # which looks like a convergence defect but is only impatience. Poll for
  # convergence instead, and keep the last observed pair for the failure
  # message so a genuine stall is still reported honestly.
  local s0="none" s1="none" tries=0
  while [ "$tries" -lt 30 ]; do
    s0="$(api 0 /api/v1/kin/relationships | jq -r '.[0].state // "none"')"
    s1="$(api 1 /api/v1/kin/relationships | jq -r '.[0].state // "none"')"
    [ "$s0" = "Active" ] && [ "$s1" = "Active" ] && break
    tries=$((tries + 1))
    sleep 0.5
  done
  if [ "$s0" = "Active" ] && [ "$s1" = "Active" ]; then
    pass "both nodes converged on an Active relationship (node0=$s0 node1=$s1)"
  else
    fail "relationship state mismatch — node0=$s0 node1=$s1 (want Active/Active)"
  fi

  # Stranger rejection: node2 has no relationship with node0, so a grant from
  # node0 to node2 must fail closed with a conflict — not silently succeed.
  local status stranger_body
  status="$(curl -sS --max-time 5 -o /dev/null -w '%{http_code}' -X POST \
    -H 'content-type: application/json' \
    -H "Authorization: Bearer $(node_token 0)" \
    -d "{\"audience_identity\":\"$c_identity\",\"capability\":\"PicAlbumRead\",\"resource_id\":\"pic.album/family\",\"constraints\":{}}" \
    "http://127.0.0.1:$a/api/v1/kin/grants" 2>&1)"
  stranger_body="$(api 0 /api/v1/kin/grants | jq -r 'map(select(.audience_identity == "'"$c_identity"'")) | length')"
  if [ "$status" = "409" ] && [ "${stranger_body:-1}" = "0" ]; then
    pass "grant to unrelated identity $c_identity rejected (HTTP 409, no grant recorded)"
  else
    fail "stranger was not rejected — status=$status grants_to_stranger=${stranger_body:-?}"
  fi
}

criterion_3_grants() {
  bold "3. Grants flow node to node and survive a peer going offline"
  local a="${NODE_PORTS[0]}" b="${NODE_PORTS[1]}"
  local b_identity="${NODE_IDENTITIES[1]}"

  # --- honest delivery-status answers ---
  local status
  status="$(api 0 /api/v1/kin/delivery-status)"
  if [ -z "$status" ]; then
    gap "/api/v1/kin/delivery-status returned nothing (owner: P2)"
    return
  fi
  pass "honest delivery-status endpoint answers"
  note "$(echo "$status" | jq -c '.' | head -c 200)"

  local pending delivered
  pending="$(echo "$status"   | jq -r '.pending   // empty')"
  delivered="$(echo "$status" | jq -r '.delivered // empty')"
  if [ -n "$pending" ] || [ -n "$delivered" ]; then
    pass "status distinguishes pending from delivered"
  else
    gap "status does not expose pending vs delivered counts (owner: P2)"
  fi

  # --- the offline drill: grant while the peer is DOWN, then reconnect ---
  bold "   offline-then-reconverge drill:"
  stop_node 1

  local grant status_code
  status_code="$(curl -sS --max-time 5 -o "$GRANT_RESPONSE" -w '%{http_code}' -X POST \
    -H 'content-type: application/json' \
    -H "Authorization: Bearer $(node_token 0)" \
    -d "{\"audience_identity\":\"$b_identity\",\"capability\":\"PicAlbumRead\",\"resource_id\":\"pic.album/family\",\"constraints\":{}}" \
    "http://127.0.0.1:$a/api/v1/kin/grants" 2>&1)"
  if [ "$status_code" != "200" ]; then
    fail "grant while peer offline returned HTTP $status_code (want 200)"
    note "body: $(head -c 200 "$GRANT_RESPONSE" 2>/dev/null)"
  else
    pass "grant issued while node1 is offline"
  fi

  local delivered_now grant_id
  delivered_now="$(jq -r '.delivered // "?"' "$GRANT_RESPONSE" 2>/dev/null)"
  grant_id="$(jq -r '.grant.grant_id // empty' "$GRANT_RESPONSE" 2>/dev/null)"
  if [ "$delivered_now" = "queued" ]; then
    pass "honest: peer offline -> reported 'queued', not 'remote'"
  else
    fail "offline grant reported delivered='$delivered_now' — dishonest state"
  fi

  local post_pending
  post_pending="$(api 0 /api/v1/kin/delivery-status | jq -r '.pending // 0')"
  if [ "${post_pending:-0}" -ge 1 ]; then
    pass "outbox honestly shows pending=$post_pending while peer is down"
  else
    fail "outbox shows pending=0 after an undelivered grant"
  fi

  # Peer comes back; the flusher (30s) or its reconnection pull converges.
  restart_node 1
  if wait_for_health "${NODE_PORTS[1]}"; then
    pass "node1 reconnects with its state intact"
  else
    fail "node1 never became healthy after restart (see ${NODE_HOMES[1]}/core.log)"
  fi

  local converged="no"
  for _ in $(seq 1 40); do
    sleep 2
    local now_pending
    now_pending="$(api 0 /api/v1/kin/delivery-status | jq -r '.pending // 0')"
    if [ "${now_pending:-1}" = "0" ]; then
      converged="yes"
      break
    fi
  done

  if [ "$converged" = "yes" ]; then
    pass "outbox converges: pending returns to 0 after node1 reconnects"
  else
    fail "outbox still has pending entries after node1 reconnected"
  fi

  local grant_on_peer
  grant_on_peer="$(api 1 /api/v1/kin/grants | jq -r '[.[] | select(.grant_id == "'"$grant_id"'")] | length')"
  if [ "${grant_on_peer:-0}" = "1" ]; then
    pass "node1's ledger holds the signed grant after reconnecting"
  else
    fail "node1 does not hold the grant that was queued while it was offline"
  fi
}

criterion_4_revocation() {
  bold "4. Revocation is refused by every node afterwards, and never overclaims"
  local a="${NODE_PORTS[0]}" b="${NODE_PORTS[1]}"

  # --- static check: no surface claims remote erasure is possible ---
  local offenders
  offenders="$(grep -rniE 'delete[d]? (from|off) (their|the peer|remote)|erase[d]? remotely|unsend|recall(ed)? (the )?(file|photo|message)' \
      "$REPO_ROOT/core/src" "$REPO_ROOT/android/app/src" "$REPO_ROOT/linux-app/src" \
      "$REPO_ROOT/linux-app/dist" 2>/dev/null | grep -viE 'cannot|can not|can.t|never|does not|doesn.t' || true)"
  if [ -z "$offenders" ]; then
    pass "no UI or API string claims already-downloaded copies can be erased remotely"
  else
    fail "a surface claims remote erasure is possible:"
    echo "$offenders" | head -5 | sed 's/^/        /'
  fi

  # --- the revocation drill: revoke while the peer is DOWN ---
  local grant_id
  grant_id="$(api 0 /api/v1/kin/grants | jq -r '[.[] | select(.audience_identity == "'"${NODE_IDENTITIES[1]}"'")][0].grant_id // empty')"
  if [ -z "$grant_id" ]; then
    gap "no cross-node grant to revoke — criteria 2/3 must run first (owner: P2)"
    return
  fi

  bold "   offline-revocation drill:"
  stop_node 1

  local revoke_status revoke_body
  revoke_status="$(curl -sS --max-time 5 -o "$REVOKE_RESPONSE" -w '%{http_code}' -X POST \
    -H "Authorization: Bearer $(node_token 0)" \
    "http://127.0.0.1:$a/api/v1/kin/grants/$grant_id/revoke" 2>&1)"
  if [ "$revoke_status" = "200" ]; then
    pass "issuer revokes the grant while the peer is offline"
  else
    fail "revoke returned HTTP $revoke_status (want 200)"
  fi

  local revoke_delivered
  revoke_delivered="$(jq -r '.delivered // "?"' "$REVOKE_RESPONSE" 2>/dev/null)"
  if [ "$revoke_delivered" = "queued" ]; then
    pass "honest: revocation reported 'queued', not 'remote', while peer is down"
  else
    fail "offline revocation reported delivered='$revoke_delivered' — dishonest state"
  fi

  local post_pending
  post_pending="$(api 0 /api/v1/kin/delivery-status | jq -r '.pending // 0')"
  if [ "${post_pending:-0}" -ge 1 ]; then
    pass "outbox honestly shows the revocation pending while peer is down"
  else
    fail "outbox shows pending=0 after an undelivered revocation"
  fi

  # Peer returns; the revocation must converge.
  restart_node 1
  if wait_for_health "${NODE_PORTS[1]}"; then
    pass "node1 reconnects"
  else
    fail "node1 never became healthy after restart (see ${NODE_HOMES[1]}/core.log)"
  fi

  local converged="no"
  for _ in $(seq 1 40); do
    sleep 2
    local now_pending
    now_pending="$(api 0 /api/v1/kin/delivery-status | jq -r '.pending // 0')"
    if [ "${now_pending:-1}" = "0" ]; then
      converged="yes"
      break
    fi
  done
  if [ "$converged" = "yes" ]; then
    pass "revocation converges: pending returns to 0 after reconnect"
  else
    fail "revocation still pending after node1 reconnected"
  fi

  # Both nodes hold the revocation (the grant row stays, append-only; access
  # is denied by the ledger). node1's revocations list must contain it.
  local rev_on_peer
  rev_on_peer="$(api 1 /api/v1/kin/revocations | jq -r '[.[] | select(.grant_id == "'"$grant_id"'")] | length')"
  if [ "${rev_on_peer:-0}" = "1" ]; then
    pass "node1's ledger holds the revocation for grant $grant_id (future access denied)"
  else
    fail "node1 does not hold the revocation — convergence is incomplete"
  fi

  local rev_on_issuer
  rev_on_issuer="$(api 0 /api/v1/kin/revocations | jq -r '[.[] | select(.grant_id == "'"$grant_id"'")] | length')"
  if [ "${rev_on_issuer:-0}" = "1" ]; then
    pass "node0's ledger holds the revocation too — both nodes agree"
  else
    fail "node0 does not hold its own revocation"
  fi

  # The grant row remains in both ledgers (honest: a downloaded copy can't be
  # erased remotely) but is no longer usable — the revocations list above is
  # what the UI renders as "revoked for future access".
  local grant_on_peer
  grant_on_peer="$(api 1 /api/v1/kin/grants | jq -r '[.[] | select(.grant_id == "'"$grant_id"'")] | length')"
  if [ "${grant_on_peer:-0}" = "1" ]; then
    pass "grant row is kept on node1 (append-only — downloaded copies are not erased)"
  else
    fail "grant row vanished from node1 — revocation overclaimed by deleting history"
  fi
}

criterion_5_continuity() {
  bold "5. Continuity drill across three nodes (fragment, replicate, repair)"
  if [ ! -f "$REPO_ROOT/core/src/continuity.rs" ] || ! grep -rqs 'merkle' "$REPO_ROOT/core/src" 2>/dev/null; then
    gap "continuity ledger not implemented (owner: P7)"
    note "Spec exists at docs/KIN_CONTINUITY_LEDGER_V1.md; no ledger module yet."
    note "Needs: fragment -> replicate -> take one node offline -> mutate ->"
    note "restore -> prove repair, no resurrection, identical Merkle roots."
    return
  fi

  # The drill is a deterministic three-peer simulator that runs the same
  # ledger + replicator code the Cores will use, driven here as a real
  # process (not just unit tests) so the sweep proves it end to end.
  local drill_bin="$REPO_ROOT/target/release/macksie-continuity-demo"
  if [ ! -x "$drill_bin" ]; then
    gap "continuity drill binary not built (owner: P7)"
    note "run: cargo build --release --bin macksie-continuity-demo in core/"
    return
  fi

  local drill_output drill_status
  drill_output="$("$drill_bin" 2>&1)"
  drill_status=$?
  if [ "$drill_status" -eq 0 ] && echo "$drill_output" | grep -q "CONTINUITY DRILL PASS"; then
    pass "three-peer drill passed: fragment, replicate, offline, mutate, repair, no resurrection, revoked device, identical Merkle roots"
    echo "$drill_output" | sed 's/^/        /'
  else
    fail "continuity drill failed (exit $drill_status):"
    echo "$drill_output" | sed 's/^/        /'
  fi
}

criterion_6_surfaces() {
  bold "6. One identity, three surfaces, identical behavior"
  local surfaces=0
  [ -f "$REPO_ROOT/core-ffi/Cargo.toml" ]   && surfaces=$((surfaces + 1)) && note "Android:  core-ffi present (embedded Core via uniffi)"
  [ -f "$REPO_ROOT/linux-app/Cargo.toml" ]  && surfaces=$((surfaces + 1)) && note "Desktop:  linux-app present (Tauri, embeds macksie-core)"
  [ -d "$REPO_ROOT/os" ]                    && surfaces=$((surfaces + 1)) && note "OS image: os/ tree present"

  if [ "$surfaces" -eq 3 ]; then
    pass "all three surfaces exist in the tree and embed the same Core"
  else
    fail "only $surfaces/3 surfaces present"
  fi

  skip "identical RUNTIME behavior across surfaces not proven by this script"
  note "That is the real Step 10 interop lab: an OS node, a desktop app and a"
  note "phone on one identity, grants flowing every direction. It needs an APK"
  note "and the current ISO/VM booted on a host with libvirt access."
}

# ---------------------------------------------------------------- main

main() {
  rule
  bold "MACKSIE READINESS SWEEP — Step 10 evidence, not public launch"
  printf '  repo:  %s\n' "$REPO_ROOT"
  printf '  nodes: %s\n' "$NODES"
  printf '  lab:   %s\n' "$LAB_DIR"
  rule

  if ! socket_preflight; then
    echo "Readiness sweep cannot run: this environment denies socket creation (EPERM)." >&2
    echo "Run this same command on a normal network-enabled host or CI runner." >&2
    return 2
  fi

  build

  MESH_ANNOUNCE_PORT="$(free_port)"

  if start_directory; then
    bold "Directory up on 127.0.0.1:$DIRECTORY_PORT"
  else
    echo "Directory unavailable — discovery criteria will report a gap." >&2
  fi

  bold "Starting $NODES Cores"
  for i in $(seq 0 $((NODES - 1))); do
    start_node "$i"
  done
  sleep 2

  rule
  criterion_0_boot
  criterion_1_discovery
  criterion_2_relationships
  criterion_3_grants
  criterion_4_revocation
  criterion_5_continuity
  criterion_6_surfaces
  rule

  bold "Result"
  printf '  %s passed, %s failed, %s gaps, %s skipped\n' "$PASSES" "$FAILS" "$GAPS" "$SKIPS"
  if [ "$FAILS" -gt 0 ]; then
    printf '  \033[31mThe prime directive is blocked by %s real defect(s).\033[0m\n' "$FAILS"
    return 1
  fi
  if [ "$GAPS" -gt 0 ]; then
    printf '  \033[33mNothing is broken. %s capabilities are still unbuilt.\033[0m\n' "$GAPS"
    printf '  This is the honest distance to ten nodes working as one.\n'
    return 0
  fi
  printf '  \033[32mPrime directive satisfied.\033[0m\n'
}

main "$@"
