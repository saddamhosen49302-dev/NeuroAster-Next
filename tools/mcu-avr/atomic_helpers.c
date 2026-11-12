#include <stdint.h>

/* AVR atomic helpers — 64-bit libatomic fallbacks.

   On 8-bit AVR, gcc cannot inline __atomic_*_8 (64-bit RMW needs many
   instructions); it calls out to libatomic helpers. avr-libc does not
   ship 64-bit variants because the code size is prohibitive.

   On a single-core MCU, disable-IRQ + RMW is a fully correct atomic
   operation: no other core exists to race with. SREG save/restore
   preserves nested critical sections (a caller already inside
   __vector_13 or inside aster_save_irq()/restore_irq() pair keeps
   IRQs disabled on return).

   Signatures match gcc's libatomic ABI:
     int64_t __atomic_fetch_add_8(volatile void*, int64_t, int)
     int64_t __atomic_load_8(const volatile void*, int)
     void    __atomic_store_8(volatile void*, int64_t, int)
*/

static inline uint8_t _aster_enter_critical(void) {
    uint8_t sreg;
    __asm__ __volatile__ ("in %0, __SREG__\n\tcli" : "=r"(sreg) :: "memory");
    return sreg;
}

static inline void _aster_exit_critical(uint8_t sreg) {
    __asm__ __volatile__ ("out __SREG__, %0" :: "r"(sreg) : "memory");
}

int64_t __atomic_fetch_add_8(volatile void* ptr, int64_t val, int memorder) {
    (void)memorder;
    volatile int64_t* p = (volatile int64_t*)ptr;
    uint8_t s = _aster_enter_critical();
    int64_t old = *p;
    *p = old + val;
    _aster_exit_critical(s);
    return old;
}

int64_t __atomic_fetch_sub_8(volatile void* ptr, int64_t val, int memorder) {
    return __atomic_fetch_add_8(ptr, -val, memorder);
}

int64_t __atomic_load_8(const volatile void* ptr, int memorder) {
    (void)memorder;
    uint8_t s = _aster_enter_critical();
    int64_t v = *(const volatile int64_t*)ptr;
    _aster_exit_critical(s);
    return v;
}

void __atomic_store_8(volatile void* ptr, int64_t val, int memorder) {
    (void)memorder;
    uint8_t s = _aster_enter_critical();
    *(volatile int64_t*)ptr = val;
    _aster_exit_critical(s);
}