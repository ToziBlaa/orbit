#!/usr/bin/env bash
# Vérifie que l'étiquette de version (v0.2.0) correspond à la version de Cargo.toml.
set -euo pipefail
VERSION="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
if [ "${GITHUB_REF_TYPE:-}" = "tag" ] && [ "${GITHUB_REF_NAME#v}" != "$VERSION" ]; then
  echo "L'étiquette ${GITHUB_REF_NAME} ne correspond pas à la version $VERSION de Cargo.toml" >&2
  exit 1
fi
echo "Version $VERSION"
