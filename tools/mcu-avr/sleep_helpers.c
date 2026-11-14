#include <stdint.h>
#include <avr/io.h>
#include <avr/sleep.h>

/* AVR power management. Aster code calls these to sleep between events.
   ATmega328P sleep modes:
     IDLE      : 1 mA  (CPU off, peripherals on, wake on any interrupt)
     POWER_DOWN: 0.1 uA (all off, wake on external/timer only)

   For SNN workloads: sleep PWR_DOWN between timer events.
   Active: 5 mA, asleep: 0.1 uA -> 1000x+ power savings at idle. */

void hal_sleep_init(void) {
    /* Disable ADC, timer1, USART to minimize sleep current */
    PRR = (1 << PRADC) | (1 << PRTIM1) | (1 << PRUSART0);
    set_sleep_mode(SLEEP_MODE_PWR_DOWN);
}

void hal_sleep_pwr_down(void) {
    sleep_enable();
    sleep_cpu();       /* wakes on next interrupt */
    sleep_disable();
}

void hal_sleep_idle(void) {
    set_sleep_mode(SLEEP_MODE_IDLE);
    sleep_enable();
    sleep_cpu();
    sleep_disable();
}

void hal_disable_adc(void) {
    PRR |= (1 << PRADC);
    ADCSRA &= ~(1 << ADEN);
}

void hal_disable_timer1(void) {
    PRR |= (1 << PRTIM1);
}

void hal_disable_usart(void) {
    PRR |= (1 << PRUSART0);
}

/* ATmega328P power reduce register bits */
#define PRADC     0
#define PRUSART0  1
#define PRSPI     2
#define PRTIM1    3
#define PRTIM0    5
#define PRTIM2    6
#define PRTWI     7