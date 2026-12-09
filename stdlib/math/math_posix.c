#include <stdint.h>

uint8_t aster_clamp_u8(uint8_t val, uint8_t min_val, uint8_t max_val) {
    if (val < min_val) return min_val;
    if (val > max_val) return max_val;
    return val;
}

uint8_t aster_div_u8(uint8_t num, uint8_t den) {
    return (den == 0) ? 0 : (uint8_t)(num / den);
}
