# Fedora: sudo dnf install clang lld llvm make
# Without lld and llvm: the Rust that ../firmware/build.sh gets has both.
RUST = ../firmware/.toolchain/rustup/toolchains/*/lib/rustlib/*/bin
LLD := $(or $(shell command -v ld.lld),$(firstword $(wildcard $(RUST)/gcc-ld/ld.lld)),ld.lld)
OBJCOPY := $(or $(shell command -v llvm-objcopy),$(firstword $(wildcard $(RUST)/llvm-objcopy)),llvm-objcopy)
CFLAGS = --target=thumbv7em-none-eabi -mcpu=cortex-m4 -mfloat-abi=soft -Os \
         -ffreestanding -fno-builtin -fno-unwind-tables -fno-asynchronous-unwind-tables \
         -Wall -Wextra -Werror

all: dumper.BF dumper2.BF

# dumper: first radio. dumper2: second radio, the same program in the factory data block.
dumper.o: dumper.c
	clang $(CFLAGS) -c $< -o $@

dumper2.o: dumper.c
	clang $(CFLAGS) -DIN_DATA_BLOCK -c $< -o $@

%.elf: %.o %.ld
	$(LLD) -T $*.ld --gc-sections $< -o $@

%.bin: %.elf
	$(OBJCOPY) -O binary $< $@

dumper.BF: dumper.bin make_bf.py
	python3 make_bf.py dumper.bin dumper.BF

dumper2.BF: dumper2.bin make_bf.py
	python3 make_bf.py --data-block dumper2.bin dumper2.BF

clean:
	rm -f dumper.o dumper.elf dumper.bin dumper.BF dumper2.o dumper2.elf dumper2.bin dumper2.BF
.PHONY: all clean
.PRECIOUS: %.elf
