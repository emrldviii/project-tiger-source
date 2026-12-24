// SPDX-License-Identifier: GPL-2.0-or-later
// d1rate.c's clock hooks on the executable's own code: installed over a copy of it, the game's helpers
// are called as the game calls them, before and after a live rate change. Needs D1_EBOOT.
#define _GNU_SOURCE
#ifdef NDEBUG
#error This standalone regression requires assertions; compile with -UNDEBUG.
#endif
#include <assert.h>
#include <stdio.h>
#include <sys/mman.h>

#include "../src/d1rate.c"

void d1_log(const char* fmt, ...) { (void)fmt; }
Module* d1_module_by_addr(u64 a) { static Module m; (void)a; return &m; }
int d1_mem_valid(u64 addr, u64 len) { return addr && len; }
int d1_tele_tick(void) { return 0; }
void d1_tele_note_tick_hook(void) {}

static void load(FILE* f, u64 addr) {
    static u64 done[256];
    static unsigned n;
    for (unsigned i = 0; i < n; i++)
        if (done[i] == addr) return;
    assert(n < 256);
    done[n++] = addr;
    assert(mmap((void*)addr, 0x10000, PROT_READ | PROT_WRITE | PROT_EXEC,
                MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0) == (void*)addr);
    if (addr - EB >= 0x1700000) return;  // data: zero
    assert(!fseek(f, (long)(0x4000 + addr - EB), SEEK_SET) && fread((void*)addr, 1, 0x10000, f) == 0x10000);
}

int main(void) {
    const char* path = getenv("D1_EBOOT");
    if (!path || !*path) {
        puts("clock_hooks_test: SKIP (D1_EBOOT not set)");
        return 0;
    }
    // Only the 64 KiB pieces the hooks touch: Windows keeps some of the low addresses for itself
    FILE* f = fopen(path, "rb");
    assert(f);
    static const u64 fixed[] = {0x241190, 0x2A2F6F, 0x434C88, 0x46CDD4, 0x585ECD, 0x591632, 0x6638F0,
                                CADENCE_PTR, CLOCK_PTR};
    const unsigned nfixed = sizeof fixed / sizeof *fixed, nsince = sizeof k_d1clock_since / sizeof *k_d1clock_since;
    for (unsigned i = 0; i < nfixed + nsince; i++) {
        u64 va = i < nfixed ? fixed[i] : k_d1clock_since[i - nfixed];
        load(f, (EB + va) & ~0xFFFFull);
        load(f, (EB + va + 15) & ~0xFFFFull);
    }
    fclose(f);
    u8* at = (u8*)EB;
    static struct { u32 live, rate; float period; s32 tick; } clk = {1, 60, 1.0f / 60, 6000};
    static u64 cadence[16];
    u64 p = (u64)(uintptr_t)&clk;
    memcpy(at + CLOCK_PTR, &p, 8);
    p = (u64)(uintptr_t)cadence;
    memcpy(at + CADENCE_PTR, &p, 8);

    // a game function that returns (tick - stored) x period with a tail jump
    static u8 obj[0x300];
    const s32 stamp = 5400;  // 10 s ago at 60
    memset(obj + 0x1E4, 0xFF, 4);  // no slot is the excluded one
    obj[0x1F8] = 1;
    memcpy(obj + 0x1FC, &stamp, 4);
    PS4_SYSV_ABI float (*age)(u8*, int) = (PS4_SYSV_ABI float (*)(u8*, int))(uintptr_t)(EB + 0x6638F0);
    PS4_SYSV_ABI float (*seconds)(void) = (PS4_SYSV_ABI float (*)(void))(uintptr_t)(EB + 0x5916B0);
    const float age0 = age(obj, 0), sec0 = seconds();

    install_clock_continuity();
    assert(g_clock_hooks_ok && !d1_detour_seal());
    assert(age(obj, 0) == age0 && seconds() == sec0);  // no change: the same bits

    apply_rate_locked(30);
    assert(clk.rate == 30);
    assert(fabsf(age(obj, 0) - 10) < 0.001f && fabsf(seconds() - 100) < 0.001f);
    clk.tick += 60;  // 2 s at 30
    assert(fabsf(age(obj, 0) - 12) < 0.001f && fabsf(seconds() - 102) < 0.001f);
    // the game's set_tick, then a rate change: both from the new tick
    ((PS4_SYSV_ABI void (*)(u32))(uintptr_t)(EB + 0x591700))(900);
    apply_rate_locked(60);
    assert(clk.tick == 900 && fabsf(seconds() - 30) < 0.001f);
    puts("clock_hooks_test: PASS");
    return 0;
}
