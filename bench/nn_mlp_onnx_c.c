#include <stdint.h>
#include <math.h>

static double sigmoid(double x) {
    return 1.0 / (1.0 + exp(0.0 - x));
}

static double forward(double x0, double x1) {
    double h0 = sigmoid(3.267552137374878 * x0 + 3.249527931213379 * x1 - 5.1879262924194336);
    double h1 = sigmoid(-0.09005314856767654 * x0 + -0.16216085851192474 * x1 + 0.32317245006561279);
    double h2 = sigmoid(3.4925620555877686 * x0 + 3.5287067890167236 * x1 - 5.555478572845459);
    double h3 = sigmoid(6.859613418579102 * x0 + 6.844845771789551 * x1 - 3.1268637180328369);
    double out_pre = -6.743321418762207 * h0 + -1.2210400104522705 * h1 + -7.189264297485352 * h2 + 11.259636878967285 * h3 - 4.0738840103149414;
    return sigmoid(out_pre);
}

int main(void) {
    double acc = 0.0;
    for (int64_t i = 0; i < 250000; i++) {
        acc += forward(0.0, 0.0);
        acc += forward(0.0, 1.0);
        acc += forward(1.0, 0.0);
        acc += forward(1.0, 1.0);
    }
    return ((int64_t)acc) % 10000;
}
