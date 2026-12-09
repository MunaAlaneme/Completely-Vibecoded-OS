# Polyglot: Rust + C++ + Fortran + CUDA + OpenCL + Julia + Metal + Vulkan + Go + JavaScript + Cython

Every example computes `square(x)` / `x * x`. The point is **language interop and backend scaffolding**, not magic “all languages inside the kernel.”

```sh
sh tools/check_polyglot.sh      # build/run whatever this host supports; report skips
STRICT=1 sh tools/check_polyglot.sh   # fail if anything is missing
```

## Recommended architecture
- **Rust:** core shell + safe native apps; expose `extern "C"` / `cdylib`.
- **C++:** native libraries/rendering/physics; expose a **C ABI shim** (`extern "C"`).
- **Fortran:** numerical `.so`; use `bind(C)`.
- **CUDA:** NVIDIA-only GPU kernels; needs CUDA toolkit + NVIDIA driver/GPU; CPU fallback.
- **OpenCL:** portable GPU/CPU kernels; needs runtime + ICD + device; CPU fallback.
- **Julia:** numerical service or `libjulia`; needs Julia runtime.
- **Metal:** **macOS/Apple GPU only**; inside this Linux x86/x64 VM use Vulkan/OpenCL/CUDA instead.
- **Vulkan compute:** SPIR-V compute shader; needs Vulkan driver/device; `glslc` + host runner for execution.
- **Go:** sidecar services / CLI / networking; `cgo_square.go.txt` shows linking `librust_square.so`.
- **JavaScript:** real browser needs Ladybird/WebKitGTK/Chromium/Firefox; **Goose’s built-in browser is HTML-to-text**, not JS/CSS. `browser.html` is real-browser source.
- **Cython:** Python extension; `setup.py` + `square.pyx`; needs Python + Cython + C/C++ compiler; host compiler must match Python’s build.

## C ABI sketch
```c
double cpp_square(double x);   /* C++ extern "C" */
double rust_square(double x);  /* Rust #[no_mangle] extern "C" */
double fortran_square(double); /* Fortran bind(C) */
```

## Target note
This Goose Linux image builds **x86 + x64 only**. CUDA needs native NVIDIA hardware; Metal needs macOS; Vulkan/OpenCL need real drivers; CUDA/OpenCL/Metal/Vulkan shaders are not executed by QEMU’s basic VGA path.
