/* Minimal Goose runtime shim for a freestanding no_std i386 kernel.
   The Goose program we link is pure computation; no data-stacks, no threads,
   no I/O, no libc. We provide just the handful of runtime symbols the
   generated C references. GS_RUNTIME_VERSION must match `goose version`. */
typedef __SIZE_TYPE__ size_t;

__attribute__((noreturn)) void gs_panic(const char *msg) {
    (void)msg;
    /* route to a tight loop; kernel provides its own panic separately */
    for (;;) { __asm__ __volatile__("cli; hlt"); }
}

/* runtime version emitted by the Goose compiler; keep in sync */
void gs_rt_start_ce832afee04f(int argc, char **argv, unsigned long reserve,
                              unsigned long gap, unsigned long budget,
                              long mainregions, long workerregions) {
    (void)argc; (void)argv; (void)reserve; (void)gap; (void)budget;
    (void)mainregions; (void)workerregions;
}
void gs_rt_stop(void) { }

/* static arena for the Goose runtime's data-stack reservation; our linked
   Goose program is pure and never allocates, this just satisfies gs_program_init. */
static unsigned char g_pool[512 * 1024];
static size_t g_off = 0;
void *aligned_alloc(size_t alignment, size_t size) {
    if (alignment == 0) alignment = 1;
    size_t cur = g_off;
    size_t aligned = (cur + alignment - 1) & ~(alignment - 1);
    if (aligned + size > sizeof(g_pool)) return (void*)0;
    g_off = aligned + size;
    return (void*)&g_pool[aligned];
}
void *malloc(size_t size) { return aligned_alloc(1, size); }
void *calloc(size_t n, size_t size) { return aligned_alloc(1, n * size); }
void *realloc(void *p, size_t size) { (void)p; return aligned_alloc(1, size); }
void free(void *p) { (void)p; }
void *gs_raise_main_stack(void *stack) { (void)stack; return (void*)0; }
