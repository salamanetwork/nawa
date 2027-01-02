#!/bin/sh
# Compiles the fixtures: their layout assertions are checked while compiling.
# Usage: sh check.sh <output directory>
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?output directory}
clang -std=c11 -Wall -Wextra -Werror -c "$here/fixtures.c" -o "$out/fixtures.o"
clang++ -std=c++17 -Wall -Wextra -Werror -c "$here/wrapper.cpp" -o "$out/wrapper.o"
rustc --edition 2021 --crate-type staticlib -D warnings "$here/library.rs" -o "$out/libnfat_rs.a"
echo "NFAT fixtures compile"
