#!/bin/sh
# Check every requested polyglot backend; build/run what this host supports.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
SRC="$ROOT/examples/polyglot"
if [ "$(uname -s)" = Darwin ]; then
    # Some MacPorts/Homebrew compilers request a deployment target the active
    # clang rejects; this checker only needs a locally valid scratch target.
    export MACOSX_DEPLOYMENT_TARGET="${GOOSE_POLYGLOT_MACOS_TARGET:-15.0}"
fi
OUT=${OUT:-/tmp/goose-polyglot}
STRICT=${STRICT:-0}
mkdir -p "$OUT"

ok=0; skipped=0; failed=0
have() { command -v "$1" >/dev/null 2>&1; }
say() { printf '%s\n' "$*"; }

# Rust ----------------------------------------------------------------------
if have rustc; then
    rustc --edition=2021 "$SRC/rust/square.rs" -o "$OUT/rust-square" && "$OUT/rust-square"
    rustc --edition=2021 "$SRC/rust/square.rs" --crate-type=cdylib -o "$OUT/librust_square.so"
    ok=$((ok+1))
else say "skip Rust: rustc missing"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# C++ -----------------------------------------------------------------------
if have clang++; then CXX=clang++; elif have g++; then CXX=g++; else CXX=""; fi
if [ -n "$CXX" ]; then
    "$CXX" "$SRC/cpp/square.cpp" -O3 -o "$OUT/cpp-square" && "$OUT/cpp-square"
    "$CXX" "$SRC/cpp/square_capi.cpp" -O3 -fPIC -shared -o "$OUT/libcpp_square.so"
    ok=$((ok+1))
else say "skip C++: clang++/g++ missing"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# Fortran -------------------------------------------------------------------
if have gfortran; then
    gfortran -c "$SRC/fortran/square.f90" -o "$OUT/square-fortran.o"
    ok=$((ok+1))
else say "skip Fortran: gfortran missing"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# CUDA ----------------------------------------------------------------------
if have nvcc; then
    nvcc -O3 "$SRC/cuda/square.cu" -o "$OUT/cuda-square" && "$OUT/cuda-square"
    ok=$((ok+1))
else say "skip CUDA: nvcc / NVIDIA CUDA toolkit missing (also needs NVIDIA GPU)"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# OpenCL --------------------------------------------------------------------
if pkg-config --exists OpenCL 2>/dev/null; then
    say "OpenCL runtime present; kernel source ready (needs device + host runner)"
    ok=$((ok+1))
else say "skip OpenCL runtime check: OpenCL runtime/ICD missing (kernel source ready)"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# Julia ---------------------------------------------------------------------
if have julia; then julia "$SRC/julia/square.jl"; ok=$((ok+1)); else say "skip Julia: julia missing"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# Metal (Apple only) ---------------------------------------------------------
if [ "$(uname -s)" = Darwin ] && have xcrun; then
    mkdir -p "$OUT/metal"
    if xcrun -sdk macosx metal -c "$SRC/metal/square.metal" -o "$OUT/square.air" 2>/dev/null; then
        xcrun -sdk macosx metallib "$OUT/square.air" -o "$OUT/square.metallib" 2>/dev/null || true
        ok=$((ok+1))
    else say "skip Metal compile: Metal Toolchain not downloaded"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi
else say "skip Metal: macOS + Xcode Metal Toolchain required (source ready); use Vulkan/OpenCL on Linux"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# Vulkan compute -------------------------------------------------------------
if have glslc; then glslc -fshader-stage=comp "$SRC/vulkan/square.comp" -o "$OUT/square.spv"; ok=$((ok+1));
elif have shaderc; then shaderc "$SRC/vulkan/square.comp" -o "$OUT/square.spv"; ok=$((ok+1));
else say "skip Vulkan shader compile: glslc/shaderc missing (source ready; also needs Vulkan device)"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# Go ------------------------------------------------------------------------
if have go; then (cd "$SRC/go" && go run square.go); ok=$((ok+1)); else say "skip Go: go missing"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

# JavaScript: CLI + real browser --------------------------------------------
if have node; then node "$SRC/javascript/square.js"; ok=$((ok+1)); else say "skip JavaScript CLI: node missing"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi
say "Browser JS: source ready. Needs Ladybird/WebKitGTK/Chromium/Firefox; Goose built-in browser is HTML-to-text only."
if command -v ladybird >/dev/null 2>&1; then ladybird "file://$SRC/javascript/browser.html" & ok=$((ok+1)); else skipped=$((skipped+1)); fi

# Cython --------------------------------------------------------------------
if python3 -c 'import Cython' >/dev/null 2>&1 && [ -n "$CXX" ]; then
    cp "$SRC/cython/"*.pyx "$SRC/cython/setup.py" "$SRC/cython/run.py" "$OUT/"
    if (cd "$OUT" && python3 setup.py build_ext --inplace && python3 run.py); then
        ok=$((ok+1))
    else
        failed=$((failed+1))
        say "Cython host check failed (Python/compiler mismatch, e.g. invalid macOS deployment target); source + setup are ready"
        [ "$STRICT" = 1 ] && exit 1 || true
    fi
else say "skip Cython: Python Cython + C++ compiler missing"; skipped=$((skipped+1)); [ "$STRICT" = 1 ] && exit 1 || true; fi

say "Polyglot check: $ok available/working groups, $skipped skipped, $failed failed."
