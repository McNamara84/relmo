#!/usr/bin/env bash
# Looks for known vulnerabilities in an image (made with "docker save") and in the packages that
# RELMO is built from. Fails if there is a serious one that an update would fix, as in ELMO.
set -euo pipefail

image="$(realpath "${1:?Usage: scan.sh <image.tar>}")"
source="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
trivy=aquasec/trivy:0.76.2@sha256:8f6bb947dbc528902e11f2f5be52f7b519f6a39d5d148f41166f2040499768fb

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
