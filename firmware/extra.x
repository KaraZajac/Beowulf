/* The parts of the program that lie in the memory chip (core/src/extra.rs), all for the same 4 KB of working memory. That's between what the
 * program always remembers, which ends below it, and the stack, which never reaches down to it: emu/test_firmware.py measures that.
 * They have to be an OVERLAY: only then the linker doesn't let one part use another one's bridges into the program, which aren't there then. tools/elf2bin.py looks after
 * every jump all the same. Where they're loaded from, 0x90000000, isn't a place at all: elf2bin.py takes out what's there. */
SECTIONS
{
  OVERLAY 0x20001000 : AT(0x90000000)
  {
    .extra0 { KEEP(*(.extra0.doors)); *(.extra0 .extra0.*); . = ALIGN(4); }
    .extra1 { KEEP(*(.extra1.doors)); *(.extra1 .extra1.*); . = ALIGN(4); }
    .extra2 { KEEP(*(.extra2.doors)); *(.extra2 .extra2.*); . = ALIGN(4); }
  } > EXTRA
} INSERT AFTER .uninit;

ASSERT(__ebss <= ORIGIN(EXTRA), "what the program remembers reaches into the place of the parts from the memory chip");
ASSERT(SIZEOF(.extra0) <= 4096, "part 0 for the memory chip is too large");
ASSERT(SIZEOF(.extra1) <= 4096, "part 1 for the memory chip is too large");
ASSERT(SIZEOF(.extra2) <= 4096, "part 2 for the memory chip is too large");
