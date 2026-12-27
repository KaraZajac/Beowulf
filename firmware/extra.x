/* The part of the program that lies in the memory chip (core/src/extra.rs), and the 4 KB of working memory it runs in. That's between what the
 * program always remembers, which ends below it, and the stack, which never reaches down to it: emu/test_firmware.py measures that.
 * STORE isn't a place at all: tools/elf2bin.py takes out what's there. */
SECTIONS
{
  .extra ORIGIN(EXTRA) :
  {
    __extra_start = .;
    *(.extra .extra.*);
    . = ALIGN(4);
    __extra_end = .;
  } > EXTRA AT > STORE
} INSERT AFTER .uninit;

/* What it remembers is at the end: extra::REMEMBERS. */
__extra_state = ORIGIN(EXTRA) + LENGTH(EXTRA) - 608;
ASSERT(__ebss <= ORIGIN(EXTRA), "what the program remembers reaches into the place of the part from the memory chip");
ASSERT(__extra_end <= __extra_state, "the part for the memory chip is too large");
