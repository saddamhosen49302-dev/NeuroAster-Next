#include "aster_hal.h"
#include <stdint.h>
#include <stdbool.h>
#if defined(ASTER_BOARD_ESP32C3) || defined(__riscv)
#define ESP_GPIO_OUT_W1TS 0x60004008UL
#define ESP_GPIO_OUT_W1TC 0x6000400CUL
#define ESP_GPIO_IN       0x6000403CUL
#define ESP_GPIO_EN_W1TS  0x60004024UL
#define ESP_GPIO_EN_W1TC  0x60004028UL
#define ESP_UART0_FIFO    0x60000000UL
#define ESP_UART0_STATUS  0x6000001CUL
#define ESP_UART0_CLKDIV  0x60000014UL
#define ESP_TIMG0_T0CFG   0x6001F000UL
#define ESP_TIMG0_T0LO    0x6001F004UL
#define ESP_TIMG0_T0HI    0x6001F008UL
#define ESP_TIMG0_T0UPD   0x6001F00CUL
#define ESP_TIMG0_T0LOADL 0x6001F018UL
#define ESP_TIMG0_T0LOADH 0x6001F01CUL
#define ESP_TIMG0_T0LOAD  0x6001F020UL
#define ESP_LEDC_CH0_CONF 0x60019000UL
#define ESP_LEDC_CH0_DUTY 0x60019008UL
#define ESP_ADC1_CTRL     0x60040000UL
#define ESP_ADC1_DATA     0x60040004UL
#define ESP_SPI2_CMD      0x60024000UL
#define ESP_SPI2_W0       0x60024098UL
#define ESP_I2C0_CTR      0x60013004UL
#define ESP_I2C0_DATA     0x6001301CUL
#define ESP_I2C0_CMD0     0x60013058UL
#else
#define ESP_GPIO_OUT_W1TS 0x3FF44008UL
#define ESP_GPIO_OUT_W1TC 0x3FF4400CUL
#define ESP_GPIO_IN       0x3FF4403CUL
#define ESP_GPIO_EN_W1TS  0x3FF44024UL
#define ESP_GPIO_EN_W1TC  0x3FF44028UL
#define ESP_UART0_FIFO    0x3FF40000UL
#define ESP_UART0_STATUS  0x3FF4001CUL
#define ESP_UART0_CLKDIV  0x3FF40014UL
#define ESP_TIMG0_T0CFG   0x3FF5F000UL
#define ESP_TIMG0_T0LO    0x3FF5F004UL
#define ESP_TIMG0_T0HI    0x3FF5F008UL
#define ESP_TIMG0_T0UPD   0x3FF5F00CUL
#define ESP_TIMG0_T0LOADL 0x3FF5F018UL
#define ESP_TIMG0_T0LOADH 0x3FF5F01CUL
#define ESP_TIMG0_T0LOAD  0x3FF5F020UL
#define ESP_LEDC_CH0_CONF 0x3FF59000UL
#define ESP_LEDC_CH0_DUTY 0x3FF59008UL
#define ESP_ADC1_CTRL     0x3FF48800UL
#define ESP_ADC1_DATA     0x3FF48804UL
#define ESP_SPI2_CMD      0x3FF64000UL
#define ESP_SPI2_W0       0x3FF64080UL
#define ESP_I2C0_CTR      0x3FF53004UL
#define ESP_I2C0_DATA     0x3FF5301CUL
#define ESP_I2C0_CMD0     0x3FF53058UL
#endif
#define REG32(a) (*(volatile uint32_t *)(a))
#define ASTER_MAX_TASKS 8
typedef struct { void (*fn)(void); uint32_t period; uint32_t last_run; bool active; } aster_task_t;
static aster_task_t g_tasks[ASTER_MAX_TASKS];
static uint32_t esp_udiv(uint32_t n, uint32_t d) { if (d == 0U) return 0U; uint32_t q = 0U, r = 0U; for (int i = 31; i >= 0; i--) { r = (r << 1) | ((n >> i) & 1U); if (r >= d) { r -= d; q |= (1U << i); } } return q; }
static uint32_t esp_hw_millis(void) { REG32(ESP_TIMG0_T0UPD) = 1U; uint32_t lo = REG32(ESP_TIMG0_T0LO); return esp_udiv(lo, 1000U); }
void aster_rtos_init(void) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) g_tasks[i].active = false; REG32(ESP_TIMG0_T0CFG) = (1U << 30) | (80U << 13); REG32(ESP_TIMG0_T0LOADL) = 0U; REG32(ESP_TIMG0_T0LOADH) = 0U; REG32(ESP_TIMG0_T0LOAD) = 1U; REG32(ESP_TIMG0_T0CFG) |= (1U << 31); }
int64_t aster_millis(void) { return (int64_t)esp_hw_millis(); }
int64_t aster_task_add(void (*fn)(void), int64_t period_ms) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (!g_tasks[i].active) { g_tasks[i].fn = fn; g_tasks[i].period = (uint32_t)period_ms; g_tasks[i].last_run = esp_hw_millis(); g_tasks[i].active = true; return (int64_t)i; } } return -1; }
void aster_rtos_run(void) { while (1) { uint32_t now = esp_hw_millis(); for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (g_tasks[i].active && (uint32_t)(now - g_tasks[i].last_run) >= g_tasks[i].period) { g_tasks[i].last_run = now; g_tasks[i].fn(); } } } }
void aster_gpio_mode(int64_t pin, int64_t mode) { uint32_t p = (uint32_t)pin; if (p < 32U) { if (mode == 1) REG32(ESP_GPIO_EN_W1TS) = (1U << p); else REG32(ESP_GPIO_EN_W1TC) = (1U << p); } }
void aster_gpio_write(int64_t pin, bool high) { uint32_t p = (uint32_t)pin; if (p < 32U) { if (high) REG32(ESP_GPIO_OUT_W1TS) = (1U << p); else REG32(ESP_GPIO_OUT_W1TC) = (1U << p); } }
bool aster_gpio_read(int64_t pin) { uint32_t p = (uint32_t)pin; if (p < 32U) return (REG32(ESP_GPIO_IN) & (1U << p)) != 0U; return false; }
void aster_uart_init(int64_t baud) { REG32(ESP_UART0_CLKDIV) = esp_udiv(80000000UL, (uint32_t)baud); }
void aster_uart_write_byte(int64_t data) { while (((REG32(ESP_UART0_STATUS) >> 16) & 0xFFU) >= 126U) {} REG32(ESP_UART0_FIFO) = (uint8_t)data; }
int64_t aster_uart_read_byte(void) { while ((REG32(ESP_UART0_STATUS) & 0xFFU) == 0U) {} return (int64_t)(REG32(ESP_UART0_FIFO) & 0xFFU); }
void aster_pwm_init(int64_t channel) { uint32_t off = ((uint32_t)channel & 0x07U) * 0x14U; REG32(ESP_LEDC_CH0_CONF + off) = (1U << 2) | (1U << 4); }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { uint32_t off = ((uint32_t)channel & 0x07U) * 0x14U; REG32(ESP_LEDC_CH0_DUTY + off) = ((uint32_t)duty & 0xFFU) << 4; REG32(ESP_LEDC_CH0_CONF + off) |= (1U << 4); }
int64_t aster_adc_read(int64_t channel) { REG32(ESP_ADC1_CTRL) = (1U << (19 + ((uint32_t)channel & 0x07U))) | (1U << 18); while ((REG32(ESP_ADC1_DATA) & (1U << 16)) == 0U) {} return (int64_t)(REG32(ESP_ADC1_DATA) & 0x0FFFU); }
void aster_delay_ms(int64_t ms) { uint32_t t0 = esp_hw_millis(); while ((uint32_t)(esp_hw_millis() - t0) < (uint32_t)ms) {} }
void aster_spi_init(void) { REG32(ESP_SPI2_CMD) = 0U; }
int64_t aster_spi_transfer(int64_t data) { REG32(ESP_SPI2_W0) = (uint8_t)data; REG32(ESP_SPI2_CMD) = (1U << 18); while (REG32(ESP_SPI2_CMD) & (1U << 18)) {} return (int64_t)(REG32(ESP_SPI2_W0) & 0xFFU); }
void aster_i2c_init(int64_t freq_hz) { (void)freq_hz; REG32(ESP_I2C0_CTR) = (1U << 4) | (1U << 5); }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) { REG32(ESP_I2C0_DATA) = ((uint8_t)addr << 1) & 0xFEU; REG32(ESP_I2C0_DATA) = (uint8_t)reg_addr; REG32(ESP_I2C0_DATA) = (uint8_t)data; REG32(ESP_I2C0_CMD0) = (1U << 11) | 3U; REG32(ESP_I2C0_CTR) |= (1U << 5); return true; }
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) { REG32(ESP_I2C0_DATA) = ((uint8_t)addr << 1) & 0xFEU; REG32(ESP_I2C0_DATA) = (uint8_t)reg_addr; REG32(ESP_I2C0_CTR) |= (1U << 5); return (int64_t)(REG32(ESP_I2C0_DATA) & 0xFFU); }
