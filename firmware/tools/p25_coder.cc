// P25's voice coder for tools/p25_net.py and the test signals: sound (8,000 samples a second, two bytes each) in, eight words of two bytes for each 20 milliseconds out. The coder itself is Pavel Yazev's, in OP25 (GPL-3.0):
//   git clone --depth 1 https://github.com/boatbod/op25 && cd op25/op25/gr-op25_repeater/lib/imbe_vocoder && g++ -O2 -I. -o coder .../tools/p25_coder.cc *.cc
#include <cstdio>
#include "imbe_vocoder.h"
int main() {
    imbe_vocoder coder;
    int16_t words[8], sound[160];
    while (fread(sound, 2, 160, stdin) == 160) {
        coder.imbe_encode(words, sound);
        fwrite(words, 2, 8, stdout);
    }
}
