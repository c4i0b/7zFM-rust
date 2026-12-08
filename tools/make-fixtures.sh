#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p tests/fixtures
stage=/tmp/7zfm-rust-fixtures
rm -rf "$stage"
mkdir -p "$stage/dir" "$stage/empty"
printf 'hello from the fixture\n' > "$stage/hello.txt"
printf 'nested\n' > "$stage/dir/nested.txt"
newline_name=$(printf 'line1\nline2.txt')
printf 'newline\n' > "$stage/$newline_name"
printf 'unicode\n' > "$stage/ünïcödé-Ω.txt"
printf 'turkish\n' > "$stage/Türkçe-şğ.txt"
rm -f tests/fixtures/sample.7z tests/fixtures/sample.slt.txt
( cd "$stage" && 7zz a "$OLDPWD/tests/fixtures/sample.7z" hello.txt dir empty "$newline_name" 'ünïcödé-Ω.txt' 'Türkçe-şğ.txt' ) > /dev/null
7zz l -slt tests/fixtures/sample.7z > tests/fixtures/sample.slt.txt
