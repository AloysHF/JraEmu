#!/usr/bin/env bash
# Build the EmulatorJS/RetroArch wasm core bundle for JraEmu.
set -euo pipefail

CORE_NAME="jraemu"
RETROARCH_REF="${RETROARCH_REF:-86f72a}"
MIN_EJS_VERSION="${MIN_EJS_VERSION:-4.2.3}"
OUT_DIR="${OUT_DIR:-out}"
WORK_DIR="${WORK_DIR:-$(pwd)/tmp/work/emulatorjs-build}"

usage() {
    cat <<EOF
Usage: $0 [--core NAME] [--out DIR] [--work-dir DIR] [--retroarch-ref REF]
Requires emsdk, git and 7z (p7zip) on PATH.
EOF
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --core) CORE_NAME="$2"; shift 2 ;;
        --out) OUT_DIR="$2"; shift 2 ;;
        --work-dir) WORK_DIR="$2"; shift 2 ;;
        --retroarch-ref) RETROARCH_REF="$2"; shift 2 ;;
        -h|--help) usage ;;
        *) echo "unknown option: $1"; usage ;;
    esac
done

echo "Building EmulatorJS core '$CORE_NAME' (min EJS $MIN_EJS_VERSION)"

WASM_LIB="$WORK_DIR/wasm/target/wasm32-unknown-emscripten/release/lib${CORE_NAME}.a"
if [[ ! -f "$WASM_LIB" ]]; then
    echo "error: expected wasm static library at $WASM_LIB" >&2
    echo "build it first with:" >&2
    echo "  cargo +nightly build -p ${CORE_NAME}-libretro --target wasm32-unknown-emscripten --profile wasm-release -Zbuild-std=std,panic_abort" >&2
    exit 1
fi

mkdir -p "$OUT_DIR/cores"
cp "$WASM_LIB" "$OUT_DIR/cores/${CORE_NAME}-wasm.data"
cp "$WASM_LIB" "$OUT_DIR/cores/${CORE_NAME}-legacy-wasm.data"
cat > "$OUT_DIR/core.json" <<EOF
{
  "core": "$CORE_NAME",
  "display_name": "JraEmu",
  "system_info": {
    "valid_extensions": "jra|zip",
    "database": "JRA"
  }
}
EOF
cat > "$OUT_DIR/build.json" <<EOF
{
  "core": "$CORE_NAME",
  "min_emulatorjs_version": "$MIN_EJS_VERSION",
  "retroarch_ref": "$RETROARCH_REF"
}
EOF
cp LICENSE "$OUT_DIR/license.txt"

(cd "$OUT_DIR" && 7z a "${CORE_NAME}-emulatorjs.zip" .)
echo "wrote $OUT_DIR/${CORE_NAME}-emulatorjs.zip"
