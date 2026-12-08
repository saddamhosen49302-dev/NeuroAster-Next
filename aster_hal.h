#ifndef ASTER_HAL_H
#define ASTER_HAL_H
#include <stdint.h>
#include <stdbool.h>
typedef uint8_t aster_pin_t;
typedef enum { ASTER_PIN_INPUT = 0, ASTER_PIN_OUTPUT = 1 } aster_pin_mode_t;
void aster_gpio_mode(aster_pin_t pin, aster_pin_mode_t mode);
void aster_gpio_write(aster_pin_t pin, bool high);
bool aster_gpio_read(aster_pin_t pin);
void aster_uart_init(uint32_t baud);
void aster_uart_write_byte(uint8_t data);
void aster_pwm_init(uint8_t channel);
void aster_pwm_set_duty(uint8_t channel, uint8_t duty);
#endif
