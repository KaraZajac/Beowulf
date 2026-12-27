/*
 * UV-5RM flash dumper: a program small enough for the first 1 KB of the
 * application area. It sends the processor's flash out of the programming
 * port, over and over, so the PC can start listening at any time.
 *
 * It never writes flash and never touches the radio chip, so it can't transmit.
 *
 * Why 1 KB: Baofeng's bootloader erases one 1 KB sector for each 1 KB block it
 * receives. Send it one block and the other 59 KB of factory firmware stay put.
 *
 * Processor: Artery AT32F421C8T7. Register addresses and bits are from Artery's
 * SVD. The port setup (PA9, 8 MHz internal clock, divider 69) is the one amoxu's
 * bootloader dumper used on a real UV-5RM.
 *
 * With IN_DATA_BLOCK it becomes dumper2, for the 4 KB data block at 0x1FFFE400. That
 * leaves the whole factory firmware in place. The firmware starts as usual, and runs
 * into this program the first time it calls something in the data block.
 */
#include <stdint.h>

#define REG(a)      (*(volatile uint32_t *)(a))

#define CRM_CTRL    REG(0x40021000) /* bit 0 HICKEN, bit 1 HICKSTBL */
#define CRM_CFG     REG(0x40021004) /* 1:0 SCLKSEL, 3:2 SCLKSTS, 13:4 bus dividers */
#define CRM_AHBEN   REG(0x40021014) /* bit 17 GPIOA, bit 22 GPIOF */
#define CRM_APB2EN  REG(0x40021018) /* bit 14 USART1 */
#define GPIOA_CFGR  REG(0x48000000)
#define GPIOA_MUXH  REG(0x48000024)
#define GPIOF_CFGR  REG(0x48001400)
#define GPIOF_ODT   REG(0x48001414)
#define USART1_STS  REG(0x40013800) /* bit 7 TDBE: ready for the next byte */
#define USART1_DT   REG(0x40013804)
#define USART1_BAUD REG(0x40013808)
#define USART1_CT1  REG(0x4001380C) /* bit 13 UEN, bit 3 TEN */
#define USART1_CT2  REG(0x40013810)
#define USART1_CT3  REG(0x40013814)
#define WDT_CMD     REG(0x40003000)
#define CRM_MISC2   REG(0x40021054) /* bit 9: internal clock as system clock at 48 MHz */
#define GPIOB_CLR   REG(0x48000428)

#define FLASHLIGHT  (1u << 7)       /* PF7 */
#define BLOCK       128u

static void put(uint8_t b)
{
    while (!(USART1_STS & (1u << 7))) {
    }
    USART1_DT = b;
}

/* Sends four bytes, lowest first, and adds them to a zlib-style CRC-32. */
static uint32_t put_word(uint32_t w, uint32_t crc)
{
    for (int i = 0; i < 4; i++) {
        uint8_t b = (uint8_t)w;
        put(b);
        crc ^= b;
        for (int k = 0; k < 8; k++)
            crc = (crc >> 1) ^ (0xEDB88320u & (0u - (crc & 1u)));
        w >>= 8;
    }
    return crc;
}

/* One frame per block: A5 5A, address, length, data, CRC-32 of all but the A5 5A. */
static void send(uint32_t addr, uint32_t len)
{
    while (len) {
        uint32_t n = len < BLOCK ? len : BLOCK;
        put(0xA5);
        put(0x5A);
        uint32_t crc = put_word(addr, 0xFFFFFFFFu);
        crc = put_word(n, crc);
        for (uint32_t i = 0; i < n; i += 4)
            crc = put_word(REG(addr + i), crc);
        put_word(~crc, 0);

        addr += n;
        len -= n;
        WDT_CMD = 0xAAAA;           /* in case the watchdog is running */
        if (!(addr & 0xFFF))
            GPIOF_ODT ^= FLASHLIGHT; /* blink: one change every 4 KB */
    }
}

__attribute__((noreturn, used)) static void go(void)
{
#ifdef IN_DATA_BLOCK
    /* The factory firmware is already running here. Put back what it may have changed. */
    GPIOB_CLR = 1u << 7;            /* speaker off */
    GPIOF_ODT &= ~(1u << 6);        /* power latch off, so the knob can switch the radio off */
#endif

    /* Run from the internal clock at 8 MHz, whatever the bootloader left. Without the first line a
     * bootloader that runs it at 48 MHz would make the port six times too fast. */
    CRM_MISC2 &= ~(1u << 9);
    CRM_CTRL |= 1u;
    while (!(CRM_CTRL & 2u)) {
    }
    CRM_CFG &= ~3u;
    while (CRM_CFG & 0xCu) {
    }
    CRM_CFG &= ~0x3FF0u;

    CRM_AHBEN |= (1u << 17) | (1u << 22);
    CRM_APB2EN |= 1u << 14;

    /* PA9 is the port's transmit pin (function 1); PF7 is the flashlight. */
    GPIOA_MUXH = (GPIOA_MUXH & ~(0xFu << 4)) | (1u << 4);
    GPIOA_CFGR = (GPIOA_CFGR & ~(3u << 18)) | (2u << 18);
    GPIOF_CFGR = (GPIOF_CFGR & ~(3u << 14)) | (1u << 14);

    /* 115200 baud, 8 data bits, no parity, 1 stop bit, transmit only. */
    USART1_CT1 = 0;
    USART1_CT2 = 0;
    USART1_CT3 = 0;
    USART1_BAUD = 69;               /* 8,000,000 / 115,200 */
    USART1_CT1 = (1u << 13) | (1u << 3);

    /* Everything goes twice before the next thing is read, the parts that matter first, so a
     * surprise in the small areas can't cost us any of them. */
    static const struct { uint32_t addr, len; } parts[] = {
        { 0x08000000u, 0x10000 },   /* all 64 KB: bootloader, this, factory code */
        { 0x1FFFE400u, 0x1000 },    /* factory data block that ships with the firmware */
        { 0x1FFFF800u, 0x200 },     /* option bytes */
        { 0x1FFFF7E0u, 0x14 },      /* flash size and chip ID, as far as the manual describes them */
    };
    for (;;) {
        for (uint32_t i = 0; i < 8; i++)
            send(parts[i / 2].addr, parts[i / 2].len);
    }
}

/* Interrupts off before anything else, and in dumper2 at the very front: see dumper2.ld. */
__attribute__((naked, section(".text.start"), used)) void start(void)
{
    __asm volatile("cpsid i\n b %c0" :: "i"(go));
}

#ifndef IN_DATA_BLOCK
/* What the bootloader looks at: a stack pointer in RAM, then where to start. */
__attribute__((section(".vectors"), used))
const uintptr_t vectors[2] = { 0x20004000u, (uintptr_t)start };
#endif
