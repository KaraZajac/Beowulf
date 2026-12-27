/* The last 512 bytes of the factory data block. make_bf.py fills everything before it with
 * instructions that do nothing, so a call to anywhere in the block ends up at `start`. */
MEMORY
{
  TAIL (rx) : ORIGIN = 0x1FFFF200, LENGTH = 512
}
ENTRY(start)
SECTIONS
{
  .text : { KEEP(*(.text.start)) *(.text*) *(.rodata*) } > TAIL
  /DISCARD/ : { *(.ARM.*) *(.comment*) *(.note*) }
  .data : { *(.data*) *(.bss*) *(COMMON) } > TAIL
  ASSERT(SIZEOF(.data) == 0, "the dumper must not need RAM variables")
}
