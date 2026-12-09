#ifndef ASTER_HAL_H
#define ASTER_HAL_H
#include <stdint.h>
#include <stdbool.h>
void aster_gpio_mode(int64_t pin, int64_t mode);
void aster_gpio_write(int64_t pin, bool high);
bool aster_gpio_read(int64_t pin);
void aster_uart_init(int64_t baud);
void aster_uart_write_byte(int64_t data);
void aster_pwm_init(int64_t channel);
void aster_pwm_set_duty(int64_t channel, int64_t duty);
int64_t aster_adc_read(int64_t channel);
void aster_delay_ms(int64_t ms);
#endif
