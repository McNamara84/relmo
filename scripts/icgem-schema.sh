#!/usr/bin/env bash
# Fetches the schema of ICGEM into a new directory, so that the tests can check the files
# about models of the gravity field:
#
#   scripts/icgem-schema.sh /tmp/icgem-schema
#   ICGEM_SCHEMA=/tmp/icgem-schema cargo test --package relmo-core
#
# The schema has no license, so it must not become a part of this repository.
set -euo pipefail

directory=${1:?"usage: $0 <new directory>"}
commit=cbf7ddadefd7519deae461814b9c00ea28934334
datacite=$(cd "$(dirname "$0")/.." && pwd)/crates/relmo-core/tests/schemas/datacite-4.7

git init --quiet "$directory"
cd "$directory"
git fetch --quiet --depth 1 https://github.com/Daetha/ICGEMxsd "$commit"
git checkout --quiet FETCH_HEAD

# It refers to the schema of DataCite, which is a submodule there and a part of our tests.
kernels=external/datacite-schema/source/meta
mkdir -p "$kernels"
ln -s "$datacite" "$kernels/kernel-4"
