#include <stdint.h>
#include <stdio.h>
#include <time.h>

static uint8_t port_a_state = 0x00;

void aster_pin_mode(uint8_t pin, uint8_t mode) {
    (void)pin; (void)mode;
}

void aster_digital_write(uint8_t pin, uint8_t val) {
    if (val == 2) port_a_state ^= (1u << (pin & 7u));
    else if (val) port_a_state |= (1u << (pin & 7u));
    else          port_a_state &= ~(1u << (pin & 7u));
    printf("[HAL GPIO] Pin %u <= %u (Port A = 0x%02X)\n", pin, (port_a_state >> (pin & 7u)) & 1u, port_a_state);
}

uint8_t aster_analog_read(uint8_t channel) {
    static uint8_t sim_adc = 0x80;
    (void)channel;
    sim_adc += 0x10;
    return sim_adc;
}

uint8_t aster_millis(void) {
    return (uint8_t)((clock() * 1000) / CLOCKS_PER_SEC);
}
