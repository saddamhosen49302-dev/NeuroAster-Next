#include <stdint.h>

static double input_0(int64_t t) { return (t % 10) < 5 ? 0.5 : 0.0; }
static double input_1(int64_t t) { (void)t; return 0.15; }
static double input_2(int64_t t) { return (t % 3) == 0 ? 0.6 : 0.0; }

int main(void) {
    double v0 = 0.0, v1 = 0.0, v2 = 0.0;
    const double decay = 0.9, thresh = 1.0;
    int64_t spikes = 0;
    for (int64_t t = 0; t < 5000000; t++) {
        v0 = (v0 + input_0(t)) * decay;
        v1 = (v1 + input_1(t)) * decay;
        v2 = (v2 + input_2(t)) * decay;
        if (v0 >= thresh) { v0 = 0.0; spikes += 1; }
        if (v1 >= thresh) { v1 = 0.0; spikes += 2; }
        if (v2 >= thresh) { v2 = 0.0; spikes += 4; }
    }
    return (int)(spikes % 10000);
}
