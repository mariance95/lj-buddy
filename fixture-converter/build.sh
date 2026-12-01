#!/usr/bin/env bash
# Compila LJ Buddy Fixture Converter y genera en dist/:
#   lj-buddy-fixture-converter.exe                         portable de Windows (no requiere instalación)
#   LJ-Buddy-Fixture-Converter-<versión>-windows.zip
#   LJ-Buddy-Fixture-Converter-<versión>-linux-amd64.tar.gz
set -euo pipefail
cd "$(dirname "$0")"
VERSION="${VERSION:-1.0.0}"
LDFLAGS="-s -w -X main.version=${VERSION}"
export CGO_ENABLED=0

go vet ./...
go test ./...

rm -rf dist && mkdir -p dist/linux

go run github.com/tc-hib/go-winres@v0.3.3 simply --arch amd64 \
  --icon ../artnet-translator/assets/icon.png --manifest gui \
  --product-name "LJ Buddy Fixture Converter" --file-description "LJ Buddy Fixture Converter" \
  --product-version "${VERSION}" --file-version "${VERSION}"

GOOS=windows GOARCH=amd64 go build -trimpath -ldflags "${LDFLAGS} -H windowsgui" -o dist/lj-buddy-fixture-converter.exe .
GOOS=linux GOARCH=amd64 go build -trimpath -ldflags "${LDFLAGS}" -o dist/linux/lj-buddy-fixture-converter .
rm -f rsrc_windows_*.syso

if command -v zip >/dev/null; then
  (cd dist && zip -q "LJ-Buddy-Fixture-Converter-${VERSION}-windows.zip" lj-buddy-fixture-converter.exe && zip -qj "LJ-Buddy-Fixture-Converter-${VERSION}-windows.zip" ../README.md ../../LICENSE)
fi
tar -czf "dist/LJ-Buddy-Fixture-Converter-${VERSION}-linux-amd64.tar.gz" -C dist/linux lj-buddy-fixture-converter -C ../.. README.md -C .. LICENSE
ls -lh dist
