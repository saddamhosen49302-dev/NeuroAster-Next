#include <stdint.h>

/* ARM CMSIS-style interrupt control via inline asm.
   Plain functions (not static inline) so other .c files can link them. */
void aster_cli(void) {
    __asm__ __volatile__ ("cpsid i" ::: "memory");
}
void aster_sei(void) {
    __asm__ __volatile__ ("cpsie i" ::: "memory");
}