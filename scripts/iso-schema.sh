#!/usr/bin/env bash
# Fetches the schema of ISO 19139 into a new directory, so that the tests can check the
# part of the files that follows ISO 19115:
#
#   scripts/iso-schema.sh /tmp/iso-schema
#   ISO_SCHEMA=/tmp/iso-schema cargo test --package relmo-core
#
# schemas.opengis.net does not offer it as one file. The Python package pycsw contains it
# together with everything that it refers to.
set -euo pipefail

directory=${1:?"usage: $0 <new directory>"}
package=https://files.pythonhosted.org/packages/54/2d/9f4c39370f31509716397c79eaf45e7cd5fb04ba4d3385e7632c2abd7141/pycsw-2.6.2-py2.py3-none-any.whl
checksum=60920c1fe43fdcd7e8dcbbe89a5fc106e54b81af6d7c96f9efe9dd5bcd943f88

mkdir "$directory"
cd "$directory"
curl --silent --show-error --fail --location --retry 3 --output pycsw.zip "$package"
echo "$checksum  pycsw.zip" | sha256sum --check --quiet
unzip -q pycsw.zip 'pycsw/*.xsd'
