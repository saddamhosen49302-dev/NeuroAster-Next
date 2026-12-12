#include <stdint.h>
void aster_mmio_write32(int64_t addr, int64_t val) {
    *(volatile uint32_t*)(uintptr_t)addr = (uint32_t)val;
}
int64_t aster_mmio_read32(int64_t addr) {
    return (int64_t)(*(volatile uint32_t*)(uintptr_t)addr);
}
