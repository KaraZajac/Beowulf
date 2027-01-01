/* The three things that the emulated radio does millions of times. In Python they took more than half of every test.

   - How much time the processor's work takes: Unicorn calls `block` at the beginning of every block of the program (p25_radio.py).
   - Bytes for the display, two for each dot, and the question before each of them whether it may be sent (radio.py).

   Everything else goes on to Python, and whatever is rare. It's exactly the same as without this file, only faster: `test_the_fast_parts` compares them to the last bit. */
#include <stdint.h>

enum { FLASH = 0x08000000, PLACES = 0x10000 / 2, RAM = 0x20000000, LOOSE = 0x4000 / 2, WIDE = 160, HIGH = 128, STATUS = 0x3808, DATA = 0x380C };

struct display {
    int32_t painting; /* the display is chosen, and what comes now are dots */
    int32_t half;     /* the first byte of a dot, or -1 */
    int32_t x, y, x0, x1;
    uint16_t dots[WIDE * HIGH];
};

struct shared {
    double now;            /* microseconds since the radio was turned on */
    double due;            /* when the timer for digital voices rings */
    double *cost;          /* for every second byte of the flash: the cycles of the block that begins there, or 0 if nobody knows */
    double *spent;         /* and the cycles that interrupts have spent in it */
    double busy[64];       /* the cycles each interrupt has had, and the main loop as number 0 */
    int32_t who;           /* which of them is at work */
    int32_t look;          /* something waits to interrupt it: 1 the quick interrupt, 2 the slow one */
    void (*ask)(uint64_t at, uint32_t size);
    double access, dot;    /* how long the processor takes for an access, and a byte on its way to the display */
    double sent;           /* when the last byte will be there */
    struct display *display;
    uint64_t (*read)(void *uc, uint64_t at, unsigned size, void *);
    void (*write)(void *uc, uint64_t at, unsigned size, uint64_t value, void *);
    double *loose;         /* like `cost`, for the program in the working memory. Python forgets it whenever something new may be there */
};

void block(void *uc, uint64_t at, uint32_t size, struct shared *s)
{
    (void)uc;
    uint64_t place = (at - FLASH) >> 1, loose = (at - RAM) >> 1;
    /* The slow one interrupts nobody but the main loop. */
    if ((place < PLACES || loose < LOOSE) && (!s->look || (s->look == 2 && s->who))) {
        double cycles = place < PLACES ? s->cost[place] : s->loose[loose], then = s->now + cycles / 120;
        if (cycles > 0 && then < s->due) {
            s->now = then;
            s->busy[s->who] += cycles;
            if (s->who && place < PLACES)
                s->spent[place] += cycles;
            return;
        }
    }
    s->ask(at, size);
}

uint64_t reads(void *uc, uint64_t at, unsigned size, struct shared *s)
{
    if (at != STATUS)
        return s->read(uc, at, size, 0);
    s->now += s->access;
    return 2;
}

void writes(void *uc, uint64_t at, unsigned size, uint64_t value, struct shared *s)
{
    struct display *d = s->display;
    if (at != DATA || !d->painting) {
        s->write(uc, at, size, value, 0);
        return;
    }
    /* While one byte is on its way the next one can wait already. */
    s->now += s->access;
    if (s->now < s->sent - s->dot)
        s->now = s->sent - s->dot;
    s->sent = (s->now > s->sent ? s->now : s->sent) + s->dot;
    if (d->half < 0) {
        d->half = value & 0xFF;
        return;
    }
    if (d->x >= 0 && d->x < WIDE && d->y >= 0 && d->y < HIGH)
        d->dots[d->y * WIDE + d->x] = d->half << 8 | (value & 0xFF);
    d->half = -1;
    if (++d->x > d->x1) {
        d->x = d->x0;
        d->y++;
    }
}
