// SPDX-License-Identifier: GPL-2.0-or-later
// d1native: renderer front end <-> draw execution
#pragma once
#include "d1.h"
#include "gcn_translate.h"

enum { ST_OK, ST_GAPS, ST_FAIL };
typedef struct ShaderEnt {
    u64 addr, fetch;
    u64 key;  // ~0: the first translation; else the texture-type signature of a variant
    u64 sig;  // texture types (and int/float) this translation was made for
    int stage, status;
    u32 dwords;
    // translation (kept for drawing)
    uint32_t* spirv;
    size_t spirv_words;
    GcnResource images[GCN_MAX_RES], samplers[GCN_MAX_RES];
    int nimages, nsamplers;
    u32 outputs;
    int writes_depth;
    // flattened scalar loads (GcnFlat): filled per draw by the renderer
    GcnFlat* flat;
    int nflat, nvsh, unflat;
    u32 flat_dwords;
    uint16_t vsh[GCN_MAX_FLAT_VSHARP];
    // samples of the code it was made from: the game loads shaders into memory it reuses, so a
    // later shader at the same address must not get this translation
    u32 chk[16], fchk[4];
    u32 fdwords;
    int dead;
    u64 link;  // PS: hash of its input setup
    struct ShaderEnt* canon;  // the same code translated before at another address: its module is shared
    void* module;  // VkShaderModule, made on first draw
} ShaderEnt;
int d1_draw_flatten(void);  // shaders are translated with flattened loads

// binding layout of the one descriptor set every draw uses
#define BIND_VS_IMG 0
#define BIND_PS_IMG 16
#define BIND_VS_SMP 32
#define BIND_PS_SMP 48
#define BIND_COUNT 64
#define STAGE_MAX_RES 16

typedef struct {
    u32 op;            // PM4 draw opcode
    u32 count;         // vertex or index count
    u64 index_addr;    // indexed draws
    u32 index_size;    // 2 or 4
    u32 instances;
} DrawInfo;

typedef struct { const u32* user; } DescCtx;
int d1_desc_value(void* ctx, const GcnRef* r, int dwords, u32 out[8]);

// draw.c
void d1_draw_execute(const u32* ctx, const u32* sh, const u32* uc, ShaderEnt* vs, ShaderEnt* ps, const DrawInfo* di);
int d1_draw_ce_dump(u64 addr, const void* src, u64 len);
void d1_draw_note_stream(u64 addr, u64 bytes);
int d1_draw_cp_write(u64 addr, const void* src, u64 len, int label);
int d1_draw_dma(u64 dst, u64 src, u64 n, int fill, u32 val);
void d1_draw_dma_read(u64 a, void* out, u64 len);
int d1_draw_dma_overlap(u64 a, u64 len);
void d1_draw_flush_why(int why);
u64 d1_draw_flush_async(void);
void d1_draw_wait_done(u64 v);
void d1_draw_capture_save(const char* dir);
void d1_draw_flush(void);
