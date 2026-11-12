#include <stdint.h>

/* AVR interrupt control via inline assembly (no avr-libc dependency) */
void aster_cli(void) {
    __asm__ __volatile__ ("cli" ::: "memory");
}
void aster_sei(void) {
    __asm__ __volatile__ ("sei" ::: "memory");
}