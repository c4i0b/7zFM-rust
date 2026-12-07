#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p tests/fixtures
stage=/tmp/7zfm-rust-fixtures
rm -rf "$stage"
mkdir -p "$stage/dir"
printf 'hello from the fixture\n' > "$stage/hello.txt"
printf 'nested\n' > "$stage/dir/nested.txt"
rm -f tests/fixtures/sample.7z tests/fixtures/sample.slt.txt
( cd "$stage" && 7zz a "$OLDPWD/tests/fixtures/sample.7z" hello.txt dir ) > /dev/null
7zz l -slt tests/fixtures/sample.7z > tests/fixtures/sample.slt.txt
