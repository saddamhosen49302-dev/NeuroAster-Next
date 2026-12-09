#ifndef ASTER_HAL_H
#define ASTER_HAL_H
#include <stdint.h>
#include <stdbool.h>
void aster_gpio_mode(int64_t pin, int64_t mode);
void aster_gpio_write(int64_t pin, bool high);
bool aster_gpio_read(int64_t pin);
void aster_uart_init(int64_t baud);
void aster_uart_write_byte(int64_t data);
int64_t aster_uart_read_byte(void);
void aster_pwm_init(int64_t channel);
void aster_pwm_set_duty(int64_t channel, int64_t duty);
int64_t aster_adc_read(int64_t channel);
void aster_delay_ms(int64_t ms);
void aster_spi_init(void);
int64_t aster_spi_transfer(int64_t data);
void aster_i2c_init(int64_t freq_hz);
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data);
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr);
void aster_rtos_init(void);
int64_t aster_millis(void);
int64_t aster_task_add(void (*fn)(void), int64_t period_ms);
void aster_rtos_run(void);
#endif
