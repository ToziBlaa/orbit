#!/usr/bin/env bash
# Test de fumée : lance le serveur local d'Orbit et vérifie que l'interface et l'API répondent.
# Utilisation : après `cargo build --release`, depuis la racine du projet.
set -euo pipefail

BIN="${ORBIT_CLI:-target/release/orbit-cli}"
[ -f "$BIN.exe" ] && BIN="$BIN.exe"
PORT=7979
DATA="$(mktemp -d)"
export ORBIT_DATA="$DATA"

"$BIN" serve "$PORT" >/dev/null 2>&1 &
PID=$!
trap 'kill $PID 2>/dev/null || true; rm -rf "$DATA"' EXIT

for _ in $(seq 1 30); do
  curl -fs "http://127.0.0.1:$PORT/api/ping" >/dev/null && break
  sleep 1
done

check() { # description, commande
  if eval "$2" >/dev/null 2>&1; then echo "  ok   $1"; else echo "  ECHEC $1"; exit 1; fi
}

check "serveur local" "curl -fs http://127.0.0.1:$PORT/api/ping"
check "interface servie" "curl -fs http://127.0.0.1:$PORT/ | grep -q Orbit"
check "état de la bibliothèque" "curl -fs http://127.0.0.1:$PORT/api/state | grep -q '\"games\"'"
check "navigateur de fichiers" "curl -fs 'http://127.0.0.1:$PORT/api/fs?path=' | grep -q '\"entries\"'"
check "réglages (mises à jour auto par défaut)" "curl -fs http://127.0.0.1:$PORT/api/state | grep -q '\"auto_update\":true'"
check "recherche de métadonnées" "curl -fs -X POST -H 'Content-Type: application/json' -d '{\"title\":\"Hollow Knight\"}' http://127.0.0.1:$PORT/api/search | grep -qi 'hollow knight'"
echo "Test de fumée réussi."
