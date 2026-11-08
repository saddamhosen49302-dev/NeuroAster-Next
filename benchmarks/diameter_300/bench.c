#include <stdio.h>
int main(void) {
    const double D = 300.0;
    const double R = D / 2.0;
    const double PI = 3.141592653589793;
    const double area = PI * R * R;
    double result = 0.0;
    for (long i = 0; i < 100000000L; i++) {
        result += area / 1000000.0;
    }
    printf("%.6f\n", result);
    return 0;
}
