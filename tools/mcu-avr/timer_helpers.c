#include <stdint.h>
#include <avr/io.h>

/* Timer1 overflow mode (WGM=0, normal counting).
   Overflow intervals at 16 MHz (16-bit counter, wraps at 65536):
     1    -> 4.096 ms
     8    -> 32.768 ms
     64   -> 262.144 ms
     256  -> 1.048576 s    <- 1 Hz tick (RTOS default)
     1024 -> 4.194304 s

   ISR on ATmega328P: TIMER1_OVF = __vector_13.

   Usage:
     hal_timer1_init_ovf(256);   // ~1 Hz
     hal_sei();                  // enable global interrupts
     // __vector_13() runs ~1/sec, atomically increments tick counter
*/
void hal_timer1_init_ovf(int64_t prescaler) {
    TCCR1A = 0;
    uint8_t cs;
    switch (prescaler) {
        case 1:    cs = 1; break;
        case 8:    cs = 2; break;
        case 64:   cs = 3; break;
        case 256:  cs = 4; break;
        case 1024: cs = 5; break;
        default:   return;
    }
    TCCR1B = cs;
    TIMSK1 = (1 << TOIE1);
}

void hal_timer1_stop(void) {
    TCCR1B = 0;
    TIMSK1 = 0;
}

/* Global interrupt enable (counterpart: aster_cli in isr_helpers.c). */
void hal_sei(void) {
    __asm__ __volatile__ ("sei" ::: "memory");
}

int64_t hal_timer1_count(void) {
    return (int64_t)TCNT1;
}