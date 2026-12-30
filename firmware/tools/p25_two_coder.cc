// P25 Phase 2's half-rate voice coder for tools/p25_two_net.py and emu/moon2.p25: sound (8,000 samples a second, two bytes each) in, 7 bytes for each 20 milliseconds out, the coder's 49 bits, the first on
// top. The coder itself is Max Parke's, in OP25 (GPL-3.0):
//   git clone --depth 1 https://github.com/boatbod/op25 && cd op25/op25/gr-op25_repeater/lib
//   gcc -O2 -w -c mbelib.c ambe.c && g++ -O2 -w -I. -o two-coder .../tools/p25_two_coder.cc ambe_encoder.cc p25p2_vf.cc rs.cc imbe_vocoder/*.cc mbelib.o ambe.o
#include <cstdio>
#include <cstdint>
#include "imbe_vocoder/imbe_vocoder.h"
#include "op25_imbe_frame.h"
#include "mbelib.h"
#include "ambe.h"
#include "p25p2_vf.h"
#include "ambe_encoder.h"
int main() {
    ambe_encoder coder;
    coder.set_49bit_mode();
    int16_t sound[160];
    uint8_t bits[72];
    while (fread(sound, 2, 160, stdin) == 160) {
        coder.encode(sound, bits);
        uint8_t out[7] = {0};
        for (int i = 0; i < 49; i++)
            out[i / 8] |= (bits[i] & 1) << (7 - i % 8);
        fwrite(out, 1, 7, stdout);
    }
}
