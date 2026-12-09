#include "aster_hal.h"
#include <stdint.h>
#include <stdbool.h>
#ifndef F_CPU
#define F_CPU 50000000UL
#endif
#define REG32(addr) (*(volatile uint32_t *)(addr))
#define CLINT_MTIME_LO    REG32(0x0200BFF8UL)
#define CLINT_MTIME_HI    REG32(0x0200BFFCUL)
#define CLINT_MTIMECMP_LO REG32(0x02004000UL)
#define CLINT_MTIMECMP_HI REG32(0x02004004UL)
#define GPIO_DIR          REG32(0x10012008UL)
#define GPIO_OUT          REG32(0x1001200CUL)
#define GPIO_IN           REG32(0x10012000UL)
#define UART0_TXDATA      REG32(0x10013000UL)
#define UART0_RXDATA      REG32(0x10013004UL)
#define UART0_TXCTRL      REG32(0x10013008UL)
#define UART0_RXCTRL      REG32(0x1001300CUL)
#define UART0_DIV         REG32(0x10013018UL)
#define PWM0_CFG          REG32(0x10015000UL)
#define PWM0_CMP0         REG32(0x10015020UL)
#define ADC0_CTRL         REG32(0x10016000UL)
#define ADC0_DATA         REG32(0x10016004UL)
#define SPI0_SCKDIV       REG32(0x10014000UL)
#define SPI0_TXDATA       REG32(0x10014048UL)
#define SPI0_RXDATA       REG32(0x1001404CUL)
#define I2C0_PRER_LO      REG32(0x10017000UL)
#define I2C0_CTR          REG32(0x10017008UL)
#define I2C0_TXR          REG32(0x1001700CUL)
#define I2C0_RXR          REG32(0x1001700CUL)
#define I2C0_CR           REG32(0x10017010UL)
#define I2C0_SR           REG32(0x10017010UL)
#define ASTER_MAX_TASKS 8
typedef struct { void (*fn)(void); uint32_t period; uint32_t last_run; bool active; } aster_task_t;
static aster_task_t g_tasks[ASTER_MAX_TASKS];
static volatile uint32_t g_ticks = 0;
static uint32_t rv_udiv(uint32_t n, uint32_t d) { if (d == 0U) return 0U; uint32_t q = 0U, r = 0U; for (int i = 31; i >= 0; i--) { r = (r << 1) | ((n >> i) & 1U); if (r >= d) { r -= d; q |= (1U << i); } } return q; }
static uint32_t rv_hw_millis(void) { uint32_t lo = CLINT_MTIME_LO; if (lo != 0U) return rv_udiv(lo, (F_CPU / 1000UL)); return g_ticks; }
void aster_mtimer_isr(void) { g_ticks++; uint64_t next = (((uint64_t)CLINT_MTIME_HI << 32) | CLINT_MTIME_LO) + (F_CPU / 1000UL); CLINT_MTIMECMP_LO = (uint32_t)next; CLINT_MTIMECMP_HI = (uint32_t)(next >> 32); }
void aster_rtos_init(void) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) g_tasks[i].active = false; g_ticks = 0U; uint64_t next = (((uint64_t)CLINT_MTIME_HI << 32) | CLINT_MTIME_LO) + (F_CPU / 1000UL); CLINT_MTIMECMP_LO = (uint32_t)next; CLINT_MTIMECMP_HI = (uint32_t)(next >> 32); }
int64_t aster_millis(void) { return (int64_t)rv_hw_millis(); }
int64_t aster_task_add(void (*fn)(void), int64_t period_ms) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (!g_tasks[i].active) { g_tasks[i].fn = fn; g_tasks[i].period = (uint32_t)period_ms; g_tasks[i].last_run = rv_hw_millis(); g_tasks[i].active = true; return (int64_t)i; } } return -1; }
void aster_rtos_run(void) { while (1) { uint32_t now = rv_hw_millis(); for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (g_tasks[i].active && (uint32_t)(now - g_tasks[i].last_run) >= g_tasks[i].period) { g_tasks[i].last_run = now; g_tasks[i].fn(); } } } }
void aster_gpio_mode(int64_t pin, int64_t mode) { uint32_t p = (uint32_t)pin; if (p < 32U) { if (mode == 1) GPIO_DIR |= (1U << p); else GPIO_DIR &= ~(1U << p); } }
void aster_gpio_write(int64_t pin, bool high) { uint32_t p = (uint32_t)pin; if (p < 32U) { if (high) GPIO_OUT |= (1U << p); else GPIO_OUT &= ~(1U << p); } }
bool aster_gpio_read(int64_t pin) { uint32_t p = (uint32_t)pin; if (p < 32U) return (GPIO_IN & (1U << p)) != 0U; return false; }
void aster_uart_init(int64_t baud) { UART0_DIV = rv_udiv(F_CPU, (uint32_t)baud) - 1U; UART0_TXCTRL = 1U; UART0_RXCTRL = 1U; }
void aster_uart_write_byte(int64_t data) { while (UART0_TXDATA & 0x80000000UL) {} UART0_TXDATA = (uint8_t)data; }
int64_t aster_uart_read_byte(void) { uint32_t r; do { r = UART0_RXDATA; } while (r & 0x80000000UL); return (int64_t)(r & 0xFFU); }
void aster_pwm_init(int64_t channel) { (void)channel; PWM0_CFG = (1U << 12) | (1U << 9); PWM0_CMP0 = 0U; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; PWM0_CMP0 = (uint32_t)duty & 0xFFU; }
int64_t aster_adc_read(int64_t channel) { ADC0_CTRL = ((uint32_t)channel & 0x07U) | 0x10U; while (ADC0_CTRL & 0x10U) {} return (int64_t)(ADC0_DATA & 0x03FFU); }
void aster_delay_ms(int64_t ms) { uint32_t t0 = CLINT_MTIME_LO; if (t0 != 0U) { uint32_t target = (uint32_t)ms * (F_CPU / 1000UL); while ((uint32_t)(CLINT_MTIME_LO - t0) < target) {} } else { for (int64_t i = 0; i < ms; i++) { for (volatile uint32_t d = 0; d < (F_CPU / 4000UL); d++) {} } } }
void aster_spi_init(void) { SPI0_SCKDIV = 24U; }
int64_t aster_spi_transfer(int64_t data) { while (SPI0_TXDATA & 0x80000000UL) {} SPI0_TXDATA = (uint8_t)data; uint32_t r; do { r = SPI0_RXDATA; } while (r & 0x80000000UL); return (int64_t)(r & 0xFFU); }
void aster_i2c_init(int64_t freq_hz) { I2C0_CTR = 0x00U; I2C0_PRER_LO = rv_udiv(F_CPU, 5UL * (uint32_t)freq_hz) - 1U; I2C0_CTR = 0x80U; }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) { I2C0_TXR = (uint8_t)(((uint8_t)addr << 1) & 0xFEU); I2C0_CR = 0x90U; while (I2C0_SR & 0x02U) {} if (I2C0_SR & 0x80U) { I2C0_CR = 0x40U; return false; } I2C0_TXR = (uint8_t)reg_addr; I2C0_CR = 0x10U; while (I2C0_SR & 0x02U) {} I2C0_TXR = (uint8_t)data; I2C0_CR = 0x50U; while (I2C0_SR & 0x02U) {} return true; }
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) { I2C0_TXR = (uint8_t)(((uint8_t)addr << 1) & 0xFEU); I2C0_CR = 0x90U; while (I2C0_SR & 0x02U) {} if (I2C0_SR & 0x80U) { I2C0_CR = 0x40U; return -1; } I2C0_TXR = (uint8_t)reg_addr; I2C0_CR = 0x10U; while (I2C0_SR & 0x02U) {} I2C0_TXR = (uint8_t)(((uint8_t)addr << 1) | 0x01U); I2C0_CR = 0x90U; while (I2C0_SR & 0x02U) {} I2C0_CR = 0x68U; while (I2C0_SR & 0x02U) {} return (int64_t)(I2C0_RXR & 0xFFU); }
