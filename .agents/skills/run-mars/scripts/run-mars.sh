#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ]; then
    echo "usage: $0 <cobol-file> [-- extra-compile-args...]" >&2
    exit 2
fi

cobol_file="$1"
shift

if [ ! -f "$cobol_file" ]; then
    echo "error: file not found: $cobol_file" >&2
    exit 1
fi

abs_cobol_file="$(cd "$(dirname "$cobol_file")" && pwd)/$(basename "$cobol_file")"

extra_args=()
if [ "${1:-}" = "--" ]; then
    shift
    extra_args=("$@")
elif [ "$#" -gt 0 ]; then
    extra_args=("$@")
fi

repo_root="$(cd "$(dirname "$0")/../../../.." && pwd)"
tmpdir="$(mktemp -d)"
cleanup() {
    rm -rf "$tmpdir"
}
trap cleanup EXIT

asm_file="$tmpdir/out.asm"

run_in_env() {
    if command -v cargo >/dev/null 2>&1 && command -v Mars >/dev/null 2>&1; then
        "$@"
    else
        nix develop "$repo_root" --command "$@"
    fi
}

(
    cd "$repo_root"
    if [ "${#extra_args[@]}" -gt 0 ]; then
        run_in_env cargo run --quiet -- compile "$abs_cobol_file" "${extra_args[@]}" -o "$asm_file"
    else
        run_in_env cargo run --quiet -- compile "$abs_cobol_file" -o "$asm_file"
    fi
)

(
    cd "$tmpdir"
    run_in_env Mars nc "$asm_file"
)
