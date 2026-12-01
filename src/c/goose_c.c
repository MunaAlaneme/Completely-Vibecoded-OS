/* **C support** — freestanding C inside the no_std kernel.
 * clang `--target=i686-unknown-none-elf -ffreestanding -nostdlib`. Bridged to
 * Rust via `extern "C"`. Also `.exe` apps can be C. */
#include <stdint.h>
#include <stddef.h>

/* mem* / strlen provided by kernel compiler-builtins + C++ shim; not duplicated here. */

const char *goose_c_hello(void) { return "C (freestanding, no_std) inside Rust kernel"; }
uint32_t goose_c_version(void) { return 99; }

/* real C app provider */
const char *goose_c_app_title(void) { return "C App"; }
uint32_t goose_c_app_color(void) { return 0x00A8B9CC; }   /* C gray-blue */

/* a small C "window app" entry */
int goose_c_app_main(void) { return 0; }
