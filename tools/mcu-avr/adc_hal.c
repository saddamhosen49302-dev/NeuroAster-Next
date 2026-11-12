#include "avr.h"

int64_t hal_adc_init(int64_t channel) {
    ADMUX = (uint8_t)((1u << REFS0) | (channel & 0x0F));
    ADCSRA = (uint8_t)((1u << ADEN) | (1u << ADPS2) | (1u << ADPS1) | (1u << ADPS0));
    return 0;
}

int64_t hal_adc_read(void) {
    ADCSRA |= (1u << ADSC);
    while (ADCSRA & (1u << ADSC)) { }
    uint8_t lo = ADCL;
    uint8_t hi = ADCH;
    return (int64_t)(((uint16_t)hi << 8) | (uint16_t)lo);
}