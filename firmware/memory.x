/* AT32F421C8T7: 64K flash total, split by the stock KDH_Bootloader into
 * a 4K bootloader region (0x08000000-0x08001000, left untouched) and a
 * 60K application region starting at 0x080010000
 */
MEMORY
{
  FLASH : ORIGIN = 0x08001000, LENGTH = 60K
  RAM   : ORIGIN = 0x20000000, LENGTH = 16K
  /* 6.25 KB of that are for what comes from the memory chip, one part at a time. The linker adds the parts up, so it needs room for all of them here: extra.x */
  EXTRA : ORIGIN = 0x20000D00, LENGTH = 64K
  /* Behind them the stack ends, and it only gets down here while the radio starts. Afterwards it's the place for errands (core/src/extra.rs). */
  ERRAND : ORIGIN = 0x20002600, LENGTH = 1K
}
