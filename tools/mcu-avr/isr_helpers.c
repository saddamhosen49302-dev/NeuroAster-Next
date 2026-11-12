#include <stdint.h>

/* AVR interrupt control via inline assembly (no avr-libc dependency) */
void aster_cli(void) {
    __asm__ __volatile__ ("cli" ::: "memory");
}
void aster_sei(void) {
    __asm__ __volatile__ ("sei" ::: "memory");
}
/* Critical section — save SREG (I-bit + flags) then cli, restore later. */
int aster_save_irq(void) {
    uint8_t sreg;
    __asm__ __volatile__ ("in %0, __SREG__\n\tcli" : "=r" (sreg) ::: "memory");
    return (int)sreg;
}
int aster_restore_irq(int sreg) {
    __asm__ __volatile__ ("out __SREG__, %0" :: "r" ((uint8_t)sreg) : "memory");
    return 0;
}