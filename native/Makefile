# SPDX-License-Identifier: GPL-2.0-or-later
# d1native - standalone loader for the Destiny 1 PS4 executable (Linux x86-64 only)
#
#   make                                  build ./d1native
#   make NAMES=~/src/project-tiger-shadps4/src/core/aerolib/aerolib.inl
#                                         ...with readable function names in the logs
#   ./d1native /path/to/CUSA00219         run against your own copy of the game
#   ./gcndis <capture dir>                disassemble a frame capture's shaders (also built by make)

CC ?= gcc
CFLAGS ?= -O2 -g
CFLAGS += -fPIE -std=gnu11 -Wall -Wextra -Wno-unused-parameter -Wno-format-truncation -Wno-missing-field-initializers -mstackrealign -fno-omit-frame-pointer -Ibuild -Isrc
LDFLAGS += -pthread -pie -ldl -lm
NAMES ?=
SRCS := src/loader.c src/fsr.c src/d1rate.c src/detour.c src/d1guard.c src/settings.c src/ui.c src/d1mouse.c src/d1tele.c src/shadnet.c src/gcn_tile.c src/hle_kernel.c src/hle_system.c src/hle_av.c src/hle_gpu.c src/input.c src/hle_net.c src/gpu_capture.c \
        src/vk.c src/draw.c src/render.c src/gcn.c src/gcn_translate.c src/spirv.c

all: d1native gcndis gcnxlate

gcndis: tools/gcndis.c src/gcn.c src/gcn.h
	$(CC) -O2 -g -std=gnu11 -Wall -Wextra -o $@ tools/gcndis.c src/gcn.c

XLATE = src/gcn_translate.c src/spirv.c src/gcn.c
gcnxlate: tools/gcnxlate.c $(XLATE) src/gcn_translate.h src/spirv.h src/gcn.h
	$(CC) -O2 -g -std=gnu11 -Wall -Wextra -o $@ tools/gcnxlate.c $(XLATE) -lm

# One object per source (make -jN builds them side by side; headers are tracked by -MMD), linked
# with link-time optimisation so small helpers inline across files (memory checks in draw
# recording, for one). LTO= (empty) turns it off.
LTO ?= -flto=auto
OBJS := $(patsubst src/%.c,build/obj/%.o,$(SRCS)) build/obj/hle_table.o build/obj/nid_names.o build/obj/stub.o

build/obj/%.o: src/%.c | build/hle_table.c
	@mkdir -p build/obj
	$(CC) $(CFLAGS) $(LTO) -MMD -MP -c -o $@ $<
build/obj/hle_table.o: build/hle_table.c  # no LTO: it only takes addresses (declared loosely)
	@mkdir -p build/obj
	$(CC) $(CFLAGS) -c -o $@ $<
build/obj/nid_names.o: build/hle_table.c
	@mkdir -p build/obj
	$(CC) $(CFLAGS) $(LTO) -c -o $@ build/nid_names.c
build/obj/stub.o: src/stub.S
	@mkdir -p build/obj
	$(CC) $(CFLAGS) -c -o $@ $<

d1native: $(OBJS)
	$(CC) $(CFLAGS) $(LTO) -o $@ $(OBJS) $(LDFLAGS)

-include $(wildcard build/obj/*.d)

build/hle_table.c: gen_hle.py $(SRCS)
	@mkdir -p build
	python3 gen_hle.py build $(SRCS) $(if $(NAMES),--names $(NAMES))

# needs the Vulkan headers/loader (Fedora: vulkan-loader-devel)
xlate_vktest: tools/xlate_vktest.c $(XLATE) src/gcn_translate.h src/spirv.h src/gcn.h
	$(CC) -O2 -g -std=gnu11 -Wall -Wextra -Wno-missing-field-initializers -o $@ tools/xlate_vktest.c $(XLATE) -lvulkan -lm

clean:
	rm -rf build d1native gcndis gcnxlate xlate_vktest

.PHONY: all clean
