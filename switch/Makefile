# Runs inside the devkitPro image; use ../build-switch.sh.
include $(DEVKITPRO)/libnx/switch_rules

OUT    := ../selvage
LIBGAME := ../target/aarch64-unknown-none/release/libgame_ffi.a
ARCH   := -march=armv8-a+crc+crypto -mtune=cortex-a57 -mtp=soft -fPIE
PKG    := $(DEVKITPRO)/portlibs/switch/bin/aarch64-none-elf-pkg-config
CFLAGS := -O2 -Wall -Wextra -ffunction-sections $(ARCH) -D__SWITCH__ \
          -I$(DEVKITPRO)/libnx/include -I$(DEVKITPRO)/portlibs/switch/include
LIBS   := $(shell $(PKG) --static --libs sdl2) -L$(DEVKITPRO)/libnx/lib -lnx -lm

all: $(OUT).nro

build/main.o: source/main.c source/game.h Makefile
	@mkdir -p build
	$(CC) $(CFLAGS) -c $< -o $@

$(OUT).elf: build/main.o $(LIBGAME)
	$(CXX) -specs=$(DEVKITPRO)/libnx/switch.specs $(ARCH) -Wl,--gc-sections $^ $(LIBS) -o $@

$(OUT).nacp: Makefile
	nacptool --create "SELVAGE" "Homebrew" "0.5.1" $@

$(OUT).nro: $(OUT).elf $(OUT).nacp icon.jpg
	elf2nro $< $@ --icon=icon.jpg --nacp=$(OUT).nacp
