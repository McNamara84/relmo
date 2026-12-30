#!/usr/bin/env bash
# Looks for known vulnerabilities in an image (made with "docker save") and in the packages that
# RELMO is built from. Fails if there is a serious one that an update would fix, as in ELMO.
set -euo pipefail

image="$(realpath "${1:?Usage: scan.sh <image.tar>}")"
source="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
trivy=aquasec/trivy:0.77.0@sha256:6c905f47039ccead7e05e9c452b9a880e02d5a410d7eb6b70fa71fd9f7f54a36

scan() {
  docker run --rm --volume relmo-trivy:/root/.cache/trivy \
    --volume "$image:/image.tar:ro" \
    --volume "$source/Cargo.lock:/source/Cargo.lock:ro" \
    --volume "$source/package-lock.json:/source/package-lock.json:ro" \
    "$trivy" "$@" --scanners vuln --severity HIGH,CRITICAL --ignore-unfixed --exit-code 1 \
    --skip-version-check --no-progress
}

scan image --input /image.tar
scan fs --include-dev-deps /source
