#include "avr.h"

int64_t hal_timer_pwm_init(int64_t id, int64_t prescaler, int64_t period, int64_t duty,
                           int64_t outp, int64_t outpin) {
    (void)id; (void)outp; (void)outpin;
    DDRB |= (1u << 1);   /* OC1A = PB1 */
    TCCR1A = (uint8_t)((1u << COM1A1) | (1u << WGM11));
    TCCR1B = (uint8_t)((1u << WGM13) | (1u << WGM12) | ((uint8_t)prescaler & 0x7));
    uint16_t p = (uint16_t)period;
    ICR1H = (uint8_t)(p >> 8);
    ICR1L = (uint8_t)(p & 0xFF);
    uint16_t d = (uint16_t)(((long)period * duty) / 100);
    OCR1AH = (uint8_t)(d >> 8);
    OCR1AL = (uint8_t)(d & 0xFF);
    return 0;
}

int64_t hal_timer_set_duty(int64_t id, int64_t period, int64_t duty) {
    (void)id;
    uint16_t d = (uint16_t)(((long)period * duty) / 100);
    OCR1AH = (uint8_t)(d >> 8);
    OCR1AL = (uint8_t)(d & 0xFF);
    return 0;
}