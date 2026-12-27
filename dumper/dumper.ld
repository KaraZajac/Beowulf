/* The first 1 KB of the application area, and nothing more. */
MEMORY
{
  SECTOR (rx) : ORIGIN = 0x08001000, LENGTH = 1K
}
ENTRY(start)
SECTIONS
{
  .text : { KEEP(*(.vectors)) *(.text*) *(.rodata*) } > SECTOR
  /DISCARD/ : { *(.ARM.*) *(.comment*) *(.note*) }
  .data : { *(.data*) *(.bss*) *(COMMON) } > SECTOR
  ASSERT(SIZEOF(.data) == 0, "the dumper must not need RAM variables")
}
