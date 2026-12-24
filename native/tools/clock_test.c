// SPDX-License-Identifier: GPL-2.0-or-later
// The engine clock across live rate changes (src/d1clock.h): the game's own bits without a change,
// continuity across changes, the capped segment list, and restarts. With D1_EBOOT, every listed site.
#ifdef NDEBUG
#error This standalone regression requires assertions; compile with -UNDEBUG.
#endif
#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../src/d1clock.h"

static D1Clock c;
static struct { uint32_t live, rate; float period; int32_t tick; } clk;  // the game's clock struct

static void set_rate(uint32_t n) {
    d1clock_write_begin(&c);
    d1clock_change(&c, clk.tick, clk.rate, n);
    clk.rate = n;
    clk.period = 1.0f / (float)n;
    d1clock_write_end(&c);
}
static void start(uint32_t n, int32_t tick) {  // reset, or set_tick from the network
    d1clock_write_begin(&c);
    d1clock_restart(&c);
    d1clock_write_end(&c);
    clk.rate = n;
    clk.period = 1.0f / (float)n;
    clk.tick = tick;
}
static void run(double seconds) { clk.tick += (int32_t)lround(seconds * clk.rate); }
static int same(float a, float b) { return !memcmp(&a, &b, 4); }
static int near_(double a, double b) { return fabs(a - b) < 0.01; }
static void game_bits(float n) {
    assert(same(d1clock_elapsed(&c, &clk, n), n * clk.period));
    assert(same(d1clock_ticks(&c, &clk, n), n));
}

static void eboot_sites(const char* path) {
    FILE* f = fopen(path, "rb");
    assert(f);
    static uint8_t image[0xBBD000];
    assert(!fseek(f, 0x4000, SEEK_SET) && fread(image, 1, sizeof image, f) == sizeof image);
    fclose(f);
    for (unsigned i = 0; i < sizeof k_d1clock_since / sizeof *k_d1clock_since + 2; i++) {
        unsigned n = sizeof k_d1clock_since / sizeof *k_d1clock_since;
        uint32_t va = i < n ? k_d1clock_since[i] : i == n ? D1_CLOCK_ROUND_SITE : D1_CLOCK_MUL_THUNK;
        int32_t d;
        memcpy(&d, image + va + 1, 4);
        uint32_t to = va + 5 + (uint32_t)d;
        assert(image[va] == 0xE8 || image[va] == 0xE9);
        if (i == n) assert(to == D1_CLOCK_ROUND);
        else assert(to == D1_CLOCK_MUL || (i < n && to == D1_CLOCK_MUL_THUNK));
        if (i && i < n) assert(va > k_d1clock_since[i - 1]);  // sorted, none twice
    }
    for (unsigned i = 0; i < sizeof k_d1clock_inline / sizeof *k_d1clock_inline; i++)
        assert(!memcmp(image + k_d1clock_inline[i].va, k_d1clock_inline[i].code, k_d1clock_inline[i].len));
}

int main(void) {
    // no change: the game's own product and time, bit for bit, negative and huge counts too
    start(60, 123457);
    static const float counts[] = {-600, -1, 0, 1, 7, 59.5f, 3600, 123457, 2e9f};
    for (unsigned i = 0; i < sizeof counts / sizeof *counts; i++) game_bits(counts[i]);
    assert(same(d1clock_now(&c, &clk), (float)clk.tick * clk.period));
    double sec;
    assert(!d1clock_span(&c, 0, clk.tick, &sec));
    set_rate(60);  // not a change
    assert(!c.n);

    // 60 -> 30 -> 144 -> 60: the time of day and a timer's progress don't move
    start(60, 0);
    run(100);
    const int32_t stamp = clk.tick;  // a timer starts
    run(5);
    double day = 105, age = 5;
    static const uint32_t rates[] = {30, 144, 60};
    for (int i = 0; i < 3; i++) {
        float before = d1clock_now(&c, &clk), timer = d1clock_elapsed(&c, &clk, (float)(clk.tick - stamp));
        set_rate(rates[i]);
        assert(near_(d1clock_now(&c, &clk), before) && near_(before, day));
        assert(near_(d1clock_elapsed(&c, &clk, (float)(clk.tick - stamp)), timer) && near_(timer, age));
        run(10);
        day += 10;
        age += 10;
        assert(near_(d1clock_now(&c, &clk), day));
        assert(near_(d1clock_elapsed(&c, &clk, (float)(clk.tick - stamp)), age));
        assert(near_(d1clock_ticks(&c, &clk, (float)(clk.tick - stamp)) * clk.period, age));
        // the tick count itself means "now"
        assert(near_(d1clock_elapsed(&c, &clk, (float)clk.tick), day));
        // a span inside the current rate, and time still to come, stay the game's own
        game_bits(60);
        game_bits(-60);
        assert(!d1clock_span(&c, clk.tick - 60, clk.tick, &sec));
        assert(d1clock_span(&c, stamp, clk.tick, &sec) && near_(sec, age));
    }

    // four changes a second, any rate from 10 to 60: exact for 4.5 hours, bounded after 12
    for (int hours = 3; hours <= 12; hours *= 4) {
        const int changes = hours * 3600 * 4;
        static int32_t stamps[12 * 3600 * 4];
        static double at[12 * 3600 * 4];
        double total = 0, worst = 0;
        start(60, 0);
        srand(1);
        for (int i = 0; i < changes; i++) {
            set_rate(10 + rand() % 51);
            stamps[i] = clk.tick;
            at[i] = total;
            const int ticks = (int)clk.rate / 4;
            clk.tick += ticks;
            total += (double)ticks / clk.rate;
            assert(c.n <= D1_CLOCK_SEGS);
        }
        assert(near_(d1clock_now(&c, &clk), total));
        for (int i = 0; i < changes; i++) {
            double err = fabs(d1clock_elapsed(&c, &clk, (float)(clk.tick - stamps[i])) - (total - at[i]));
            if (err > worst) worst = err;
        }
        printf("clock_test: %d h of changes, worst timer error %.3f s\n", hours, worst);
        fflush(stdout);
        assert(worst < (hours == 3 ? 0.02 : 3));
    }

    // two changes on one tick
    start(60, 0);
    run(10);
    set_rate(30);
    set_rate(120);
    run(1);
    assert(near_(d1clock_now(&c, &clk), 11));

    // a new world, and set_tick from the network: the game's values again
    start(30, 0);
    game_bits(900);
    set_rate(60);
    start(60, 5000);
    assert(!c.n && same(d1clock_now(&c, &clk), 5000 * clk.period));
    set_rate(30);
    run(2);
    assert(near_(d1clock_now(&c, &clk), 5000.0 / 60 + 2));
    // the tick going back without a restart starts over at the game's own value
    clk.tick = 10;
    set_rate(60);
    assert(near_(d1clock_now(&c, &clk), 10.0 / 30));

    const char* eboot = getenv("D1_EBOOT");
    if (eboot && *eboot) eboot_sites(eboot);
    else puts("clock_test: D1_EBOOT not set, site list not checked against the executable");
    puts("clock_test: PASS");
    return 0;
}
