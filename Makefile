# Goose OS / Option B convenience entry points.
#
#   make a          build the native Goose OS (aarch64/x86 Rust OS) image
#   make b          build Linux option B: fetch kernel, x86_64 + x86, shell
#   make b-check    report missing Linux build prerequisites
#   make b-fetch    download real Linux kernel source only
#   make b-shell    build/verify the Windows-11-style userspace shell
#   make b-iso      also attempt a bootable ISO (best effort)
#   make b-docker   build kernel + UI ISO in an x86_64 Linux container
#   make b-run      boot the x86_64 ISO in QEMU with the UI
#   make b-vbox     boot the x86_64 ISO in VirtualBox with the UI
#   make polyglot   check Rust/C++/Fortran/CUDA/OpenCL/Julia/Metal/Vulkan/Go/JS/Cython
#
# The real work lives in tools/build_linux.sh. If your `make` is the ancient
# macOS 3.81, invoke the scripts directly or use `gmake`.

SHELL := /bin/sh
ARCHS ?= x86_64 x86

.PHONY: help a b b-all b-check b-fetch b-shell b-iso b-docker b-run b-run-x86 \
        b-shot b-shot-x86 b-vbox b-vbox-x86 b-x86_64 b-x86 b-fetch-torvalds \
        run clean-linux polyglot

help:
	@echo "Goose OS build targets"
	@echo "  make a            native Goose OS image (python3 tools/build.py)"
	@echo "  make b            Linux option B: both arches + userspace shell"
	@echo "  make b-check      prerequisites report"
	@echo "  make b-fetch      fetch CachyOS kernel source"
	@echo "  make b-shell      build/verify linux/goose-shell"
	@echo "  make b-iso        best-effort bootable ISO"
	@echo "  make b-x86_64     Linux x86_64 only"
	@echo "  make b-x86        Linux i386 only"
	@echo "  make b-docker     build kernel+ISO in x86_64 Linux container"
	@echo "  make b-run        boot x86_64 ISO in QEMU (UI window)"
	@echo "  make b-run-x86    boot i386 ISO in QEMU"
	@echo "  make b-shot       capture x86_64 VM screen headlessly"
	@echo "  make b-shot-x86   capture i386 VM screen headlessly"
	@echo "  make b-vbox       boot x86_64 ISO in VirtualBox"
	@echo "  make b-vbox-x86   boot i386 ISO in VirtualBox"
	@echo "  make run          run the native OS (TABLET=none)"
	@echo "  env: LINUX_DIR=... KIND=cachyos|torvalds JOBS=N GMAKE=gmake"

a:
	python3 tools/build.py

b: b-all
b-all:
	ARCHS="$(ARCHS)" sh tools/build_linux.sh --all

b-check:
	sh tools/build_linux.sh --check

b-fetch:
	sh tools/build_linux.sh --fetch-only

b-shell:
	sh tools/build_linux.sh --shell-only

b-iso:
	ARCHS="$(ARCHS)" sh tools/build_linux.sh --all --iso

b-x86_64:
	sh tools/build_linux.sh --archs x86_64

b-x86:
	sh tools/build_linux.sh --archs x86

b-docker:
	sh tools/build_linux_docker.sh --archs x86_64 --iso

b-run:
	ARCH=x86_64 sh tools/run_linux_qemu.sh

b-run-x86:
	ARCH=x86 sh tools/run_linux_qemu.sh

b-shot:
	ARCH=x86_64 sh tools/qemu_shot.sh

b-shot-x86:
	ARCH=x86 sh tools/qemu_shot.sh

b-vbox:
	ARCH=x86_64 sh tools/run_linux_vbox.sh

b-vbox-x86:
	ARCH=x86 sh tools/run_linux_vbox.sh

b-fetch-torvalds:
	sh tools/get_linux_source.sh torvalds ./linux-src-torvalds

polyglot:
	sh tools/check_polyglot.sh

run:
	TABLET=none ./tools/run.sh

clean-linux:
	rm -rf out-linux-x86_64 out-linux-x86
