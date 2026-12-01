// **C++ support** — freestanding C++ inside the no_std Rust kernel.
// Compiled clang++ `-ffreestanding -fno-exceptions -fno-rtti -nostdlib`.
// Real C++ class, templates, virtual dispatch, constructor/destructor,
// `new`/`delete`. Bridged to Rust via `extern "C"`.
#include <cstdint>
#include <cstddef>

// ---- minimal C++ runtime shims -------------------------------------------

extern "C" {

// no libc: provide memcpy/memset; kernel/compiler-builtins also has them
void *memcpy(void *d, const void *s, size_t n) {
    auto *dd = (uint8_t *)d; auto *ss = (const uint8_t *)s;
    for (size_t i = 0; i < n; i++) dd[i] = ss[i];
    return d;
}
void *memset(void *d, int c, size_t n) {
    auto *dd = (uint8_t *)d;
    for (size_t i = 0; i < n; i++) dd[i] = (uint8_t)c;
    return d;
}
void *memmove(void *d, const void *s, size_t n) {
    auto *dd = (uint8_t *)d; auto *ss = (const uint8_t *)s;
    if (dd < ss) { for (size_t i=0;i<n;i++) dd[i]=ss[i]; }
    else { for (size_t i=n;i>0;i--) dd[i-1]=ss[i-1]; }
    return d;
}

int strcmp(const char *a, const char *b) { while (*a && *a==*b) {a++;b++;} return (int)(unsigned char)*a - (int)(unsigned char)*b; }
size_t strlen(const char *s) { size_t n=0; while(s[n]) n++; return n; }

// C++ runtime
void __cxa_pure_virtual() { for (;;) { __asm__ volatile("hlt"); } }
int __cxa_atexit(void (*)(void *), void *, void *) { return 0; }
void __cxa_finalize(void *) { }
// guard for thread-safe statics (single-threaded kernel)
int __cxa_guard_acquire(uint64_t *g) { return *g == 0 ? 1 : 0; }
void __cxa_guard_release(uint64_t *g) { *g = 1; }
void __cxa_guard_abort(uint64_t *) { }
// stack protector
void __stack_chk_fail(void) { for (;;) { __asm__ volatile("hlt"); } }
uintptr_t __stack_chk_guard = 0xDEADC0DE;

} // extern "C"

// ---- operator new/delete (route to a kernel hook) ------------------------
extern "C" void *goose_cxx_alloc(size_t n);
extern "C" void goose_cxx_free(void *p);

void *operator new(size_t n) { return goose_cxx_alloc(n ? n : 1); }
void *operator new[](size_t n) { return goose_cxx_alloc(n ? n : 1); }
void operator delete(void *p) noexcept { goose_cxx_free(p); }
void operator delete[](void *p) noexcept { goose_cxx_free(p); }
void operator delete(void *p, size_t) noexcept { goose_cxx_free(p); }
void operator delete[](void *p, size_t) noexcept { goose_cxx_free(p); }

// ---- A real C++ class hierarchy + templates ------------------------------

namespace goose {

template <typename T>
struct Vec {
    T *data = nullptr; size_t len = 0, cap = 0;
    ~Vec() { if (data) { goose_cxx_free(data); data=nullptr; len=cap=0; } }
    void push(T v) {
        if (len == cap) { size_t nc = cap ? cap*2 : 4; T *nd=(T*)goose_cxx_alloc(nc*sizeof(T));
            for (size_t i=0;i<len;i++) nd[i]=data[i]; if (data) goose_cxx_free(data); data=nd; cap=nc; }
        data[len++] = v;
    }
    T sum() const { T t{}; for (size_t i=0;i<len;i++) t += data[i]; return t; }
};

struct Widget {
    const char *name;
    Widget(const char *n) : name(n) { }
    virtual ~Widget() = default;
    virtual uint32_t render_color() const = 0;   // pure virtual
    virtual const char *kind() const { return "widget"; }
};

struct Button : Widget {
    uint32_t color;
    Button(const char *n, uint32_t c) : Widget(n), color(c) { }
    uint32_t render_color() const override { return color; }
    const char *kind() const override { return "button"; }
};

struct GenieButton : Button {
    uint32_t hover_color;
    GenieButton(const char *n, uint32_t c, uint32_t h) : Button(n, c), hover_color(h) { }
    uint32_t render_color() const override { return hover_color; }   // override
    const char *kind() const override { return "genie-button"; }
};

struct CppApp {
    Vec<uint32_t> samples;
    Widget *root = nullptr;
    uint32_t constructed = 0xC0FFEE;
    CppApp() { samples.push(4); samples.push(8); samples.push(15); samples.push(16); }
};

} // namespace goose

// ---- extern "C" bridge to Rust -------------------------------------------

extern "C" {

const char *goose_cpp_hello() {
    return "C++ (freestanding, no_std) running inside Rust kernel";
}

uint32_t goose_cpp_version() { return 2021; }

// C++ class + virtual dispatch + templates + new/delete self-test.
uint32_t goose_cpp_selftest() {
    using namespace goose;
    uint32_t ok = 0;

    CppApp *app = new CppApp();
    if (app->constructed == 0xC0FFEE) ok |= 1;          // constructor ran
    if (app->samples.sum() == 43) ok |= 2;              // template Vec + sum

    Button *b = new GenieButton("start", 0x2563EB, 0x38BDF8);
    if (b->render_color() == 0x38BDF8) ok |= 4;         // virtual override (GenieButton)
    if (__builtin_strcmp(b->kind(), "genie-button") == 0) ok |= 8;  // virtual kind
    // virtual dispatch through base pointer
    Widget *w = b; if (w->render_color() == 0x38BDF8) ok |= 16;

    delete b;                                           // virtual dtor + operator delete
    delete app;                                         // dtor + free
    return ok;
}

// a simple C++ "window/app" provider for the OS UI
const char *goose_cpp_app_title() { return "C++ App"; }
uint32_t goose_cpp_app_color() { return 0x0000599C; }   // C++ blue

} // extern "C"
