/* The parts of the program that lie in the memory chip (core/src/extra.rs), all for the same 6.25 KB of working memory. That's between what the
 * program always remembers, which ends below it, and the stack, which never reaches down to it: emu/test_firmware.py measures that.
 * They have to be an OVERLAY: only then the linker doesn't let one part use another one's bridges into the program, which aren't there then. tools/elf2bin.py looks after
 * every jump all the same. Where they're loaded from, 0x90000000, isn't a place at all: elf2bin.py takes out what's there. */
SECTIONS
{
  OVERLAY ORIGIN(EXTRA) : AT(0x90000000)
  {
    .extra0 { KEEP(*(.extra0.doors)); *(.extra0 .extra0.*); . = ALIGN(4); }
    .extra1 { KEEP(*(.extra1.doors)); *(.extra1 .extra1.*); . = ALIGN(4); }
    .extra2 { KEEP(*(.extra2.doors)); *(.extra2 .extra2.*); . = ALIGN(4); }
    .extra3 { KEEP(*(.extra3.doors)); *(.extra3 .extra3.*); . = ALIGN(4); }
    .extra4 { KEEP(*(.extra4.doors)); *(.extra4 .extra4.*); . = ALIGN(4); }
    .extra5 { KEEP(*(.extra5.doors)); *(.extra5 .extra5.*); . = ALIGN(4); }
    .extra6 { KEEP(*(.extra6.doors)); *(.extra6 .extra6.*); . = ALIGN(4); }
    .extra7 { KEEP(*(.extra7.doors)); *(.extra7 .extra7.*); . = ALIGN(4); }
    .extra8 { KEEP(*(.extra8.doors)); *(.extra8 .extra8.*); . = ALIGN(4); }
    .extra9 { KEEP(*(.extra9.doors)); *(.extra9 .extra9.*); . = ALIGN(4); }
    .extra10 { KEEP(*(.extra10.doors)); *(.extra10 .extra10.*); . = ALIGN(4); }
    .extra11 { KEEP(*(.extra11.doors)); *(.extra11 .extra11.*); . = ALIGN(4); }
    .extra12 { KEEP(*(.extra12.doors)); . = ALIGN(4); }
    .extra13 { KEEP(*(.extra13.doors)); *(.extra13 .extra13.*); . = ALIGN(4); }
    .extra14 { KEEP(*(.extra14.doors)); *(.extra14 .extra14.*); . = ALIGN(4); }
    .extra15 { KEEP(*(.extra15.doors)); *(.extra15 .extra15.*); . = ALIGN(4); }
    .extra16 { KEEP(*(.extra16.doors)); *(.extra16 .extra16.*); . = ALIGN(4); }
    .extra19 { KEEP(*(.extra19.doors)); *(.extra19 .extra19.*); . = ALIGN(4); }
  } > EXTRA
  /* Errands: small ones that run for a moment in the lowest kilobyte of the stack, whatever is in the other place. */
  OVERLAY ORIGIN(ERRAND) : AT(0x90400000)
  {
    .errand17 { KEEP(*(.errand17.doors)); *(.errand17 .errand17.*); . = ALIGN(4); }
    .errand18 { KEEP(*(.errand18.doors)); *(.errand18 .errand18.*); . = ALIGN(4); }
  } > ERRAND
} INSERT AFTER .uninit;

ASSERT(__ebss <= ORIGIN(EXTRA), "what the program remembers reaches into the place of the parts from the memory chip");
ASSERT(SIZEOF(.extra0) <= 6400, "part 0 for the memory chip is too large");
ASSERT(SIZEOF(.extra1) <= 6400, "part 1 for the memory chip is too large");
ASSERT(SIZEOF(.extra2) <= 6400, "part 2 for the memory chip is too large");
ASSERT(SIZEOF(.extra3) <= 6400, "part 3 for the memory chip is too large");
ASSERT(SIZEOF(.extra4) <= 6400, "part 4 for the memory chip is too large");
ASSERT(SIZEOF(.extra5) <= 6400, "part 5 for the memory chip is too large");
ASSERT(SIZEOF(.extra6) <= 6400, "part 6 for the memory chip is too large");
ASSERT(SIZEOF(.extra7) <= 6400, "part 7 for the memory chip is too large");
ASSERT(SIZEOF(.extra8) <= 6400, "part 8 for the memory chip is too large");
ASSERT(SIZEOF(.extra9) <= 6400, "part 9 for the memory chip is too large");
ASSERT(SIZEOF(.extra10) <= 6400, "part 10 for the memory chip is too large");
ASSERT(SIZEOF(.extra11) <= 6400, "part 11 for the memory chip is too large");
ASSERT(SIZEOF(.extra13) <= 6400, "part 13 for the memory chip is too large");
ASSERT(SIZEOF(.extra14) <= 6400, "part 14 for the memory chip is too large");
ASSERT(SIZEOF(.extra15) <= 6400, "part 15 for the memory chip is too large");
ASSERT(SIZEOF(.extra16) <= 6400, "part 16 for the memory chip is too large");
ASSERT(SIZEOF(.extra19) <= 6400, "part 19 for the memory chip is too large");
ASSERT(SIZEOF(.errand17) <= 1024, "errand 17 for the memory chip is too large");
ASSERT(SIZEOF(.errand18) <= 1024, "errand 18 for the memory chip is too large");
