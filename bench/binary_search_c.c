#include <stdint.h>
int64_t search(int64_t target, int64_t size) {
    int64_t lo = 0, hi = size - 1;
    while (lo <= hi) {
        int64_t mid = (lo + hi) / 2;
        if (mid == target) return mid;
        if (mid < target) lo = mid + 1;
        else hi = mid - 1;
    }
    return -1;
}
int main(void) {
    int64_t sum = 0, i = 0;
    while (i < 1000000) { sum += search(i % 1000, 1000); i++; }
    return (int)sum;
}
