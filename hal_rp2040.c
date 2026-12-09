#include "aster_hal.h"
#include <stdint.h>
#include <stdbool.h>
#ifndef F_CPU
#define F_CPU 12000000UL
#endif
#define REG32(addr) (*(volatile uint32_t *)(addr))
#define RESETS_RESET        REG32(0x4000C000UL)
#define RESETS_RESET_DONE   REG32(0x4000C008UL)
#define SIO_GPIO_IN         REG32(0xD0000004UL)
#define SIO_GPIO_OUT_SET    REG32(0xD0000014UL)
#define SIO_GPIO_OUT_CLR    REG32(0xD0000018UL)
#define SIO_GPIO_OE_SET     REG32(0xD0000024UL)
#define SIO_GPIO_OE_CLR     REG32(0xD0000028UL)
#define IO_BANK0_CTRL(p)    REG32(0x40014004UL + ((p) * 8UL))
#define PADS_BANK0_GPIO(p)  REG32(0x4001C004UL + ((p) * 4UL))
#define UART0_DR            REG32(0x40034000UL)
#define UART0_FR            REG32(0x40034018UL)
#define UART0_IBRD          REG32(0x40034024UL)
#define UART0_FBRD          REG32(0x40034028UL)
#define UART0_LCR_H         REG32(0x4003402CUL)
#define UART0_CR            REG32(0x40034030UL)
#define PWM_CH0_CSR         REG32(0x40050000UL)
#define PWM_CH0_DIV         REG32(0x40050004UL)
#define PWM_CH0_CC          REG32(0x4005000CUL)
#define PWM_CH0_TOP         REG32(0x40050010UL)
#define ADC_CS              REG32(0x4004C000UL)
#define ADC_RESULT          REG32(0x4004C004UL)
#define SPI0_CR0            REG32(0x4003C000UL)
#define SPI0_CR1            REG32(0x4003C004UL)
#define SPI0_DR             REG32(0x4003C008UL)
#define SPI0_SR             REG32(0x4003C00CUL)
#define SPI0_CPSR           REG32(0x4003C010UL)
#define I2C0_CON            REG32(0x40044000UL)
#define I2C0_TAR            REG32(0x40044004UL)
#define I2C0_DATA_CMD       REG32(0x40044010UL)
#define I2C0_SS_SCL_HCNT    REG32(0x40044014UL)
#define I2C0_SS_SCL_LCNT    REG32(0x40044018UL)
#define I2C0_ENABLE         REG32(0x4004406CUL)
#define I2C0_STATUS         REG32(0x40044070UL)
#define SYST_CSR            REG32(0xE000E010UL)
#define SYST_RVR            REG32(0xE000E014UL)
#define SYST_CVR            REG32(0xE000E018UL)
#define ASTER_MAX_TASKS 8
typedef struct { void (*fn)(void); uint32_t period; uint32_t last_run; bool active; } aster_task_t;
static aster_task_t g_tasks[ASTER_MAX_TASKS];
static volatile uint32_t g_ticks = 0;
void SysTick_Handler(void) { g_ticks++; }
static uint32_t rp_udiv(uint32_t n, uint32_t d) { if (d == 0U) return 0U; uint32_t q = 0U, r = 0U; for (int i = 31; i >= 0; i--) { r = (r << 1) | ((n >> i) & 1U); if (r >= d) { r -= d; q |= (1U << i); } } return q; }
static void rp_unreset(uint32_t mask) { RESETS_RESET &= ~mask; while ((RESETS_RESET_DONE & mask) != mask) {} }
void aster_rtos_init(void) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) g_tasks[i].active = false; SYST_RVR = (F_CPU / 1000UL) - 1UL; SYST_CVR = 0UL; SYST_CSR = 0x07UL; }
int64_t aster_millis(void) { return (int64_t)g_ticks; }
int64_t aster_task_add(void (*fn)(void), int64_t period_ms) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (!g_tasks[i].active) { g_tasks[i].fn = fn; g_tasks[i].period = (uint32_t)period_ms; g_tasks[i].last_run = g_ticks; g_tasks[i].active = true; return (int64_t)i; } } return -1; }
void aster_rtos_run(void) { while (1) { uint32_t now = g_ticks; for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (g_tasks[i].active && (uint32_t)(now - g_tasks[i].last_run) >= g_tasks[i].period) { g_tasks[i].last_run = now; g_tasks[i].fn(); } } } }
void aster_gpio_mode(int64_t pin, int64_t mode) { uint32_t p = (uint32_t)pin; if (p < 29U) { rp_unreset((1U << 5) | (1U << 8)); PADS_BANK0_GPIO(p) = 0x56U; IO_BANK0_CTRL(p) = 5U; if (mode == 1) SIO_GPIO_OE_SET = (1U << p); else SIO_GPIO_OE_CLR = (1U << p); } }
void aster_gpio_write(int64_t pin, bool high) { uint32_t p = (uint32_t)pin; if (p < 29U) { if (high) SIO_GPIO_OUT_SET = (1U << p); else SIO_GPIO_OUT_CLR = (1U << p); } }
bool aster_gpio_read(int64_t pin) { uint32_t p = (uint32_t)pin; if (p < 29U) return (SIO_GPIO_IN & (1U << p)) != 0U; return false; }
void aster_uart_init(int64_t baud) { rp_unreset((1U << 5) | (1U << 8) | (1U << 22)); IO_BANK0_CTRL(0) = 2U; IO_BANK0_CTRL(1) = 2U; uint32_t div = rp_udiv(8UL * F_CPU, (uint32_t)baud); UART0_IBRD = div >> 7; UART0_FBRD = ((div & 0x7FU) + 1U) >> 1; UART0_LCR_H = (3U << 5) | (1U << 4); UART0_CR = (1U << 9) | (1U << 8) | 1U; }
void aster_uart_write_byte(int64_t data) { while (UART0_FR & (1U << 5)) {} UART0_DR = (uint8_t)data; }
int64_t aster_uart_read_byte(void) { while (UART0_FR & (1U << 4)) {} return (int64_t)(UART0_DR & 0xFFU); }
void aster_pwm_init(int64_t channel) { (void)channel; rp_unreset((1U << 5) | (1U << 8) | (1U << 14)); IO_BANK0_CTRL(0) = 4U; PWM_CH0_DIV = (1U << 4); PWM_CH0_TOP = 255U; PWM_CH0_CC = 0U; PWM_CH0_CSR = 1U; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; PWM_CH0_CC = (uint32_t)duty & 0xFFU; }
int64_t aster_adc_read(int64_t channel) { uint32_t ch = (uint32_t)channel & 0x03U; rp_unreset((1U << 5) | (1U << 8) | 1U); PADS_BANK0_GPIO(26U + ch) = 0x80U; ADC_CS = 1U; ADC_CS = 1U | (ch << 12) | (1U << 2); while (!(ADC_CS & (1U << 8))) {} return (int64_t)(ADC_RESULT & 0x0FFFU) >> 2; }
void aster_delay_ms(int64_t ms) { uint32_t start = g_ticks; if (SYST_CSR & 0x01U) { while ((uint32_t)(g_ticks - start) < (uint32_t)ms) {} } else { for (int64_t i = 0; i < ms; i++) { for (volatile uint32_t d = 0; d < (F_CPU / 4000UL); d++) {} } } }
void aster_spi_init(void) { rp_unreset((1U << 5) | (1U << 8) | (1U << 16)); IO_BANK0_CTRL(16) = 1U; IO_BANK0_CTRL(18) = 1U; IO_BANK0_CTRL(19) = 1U; SPI0_CPSR = 12U; SPI0_CR0 = 0x07U; SPI0_CR1 = 0x02U; }
int64_t aster_spi_transfer(int64_t data) { while (!(SPI0_SR & 0x02U)) {} SPI0_DR = (uint8_t)data; while (!(SPI0_SR & 0x04U)) {} return (int64_t)(SPI0_DR & 0xFFU); }
void aster_i2c_init(int64_t freq_hz) { rp_unreset((1U << 5) | (1U << 8) | (1U << 3)); PADS_BANK0_GPIO(4) = 0x5EU; PADS_BANK0_GPIO(5) = 0x5EU; IO_BANK0_CTRL(4) = 3U; IO_BANK0_CTRL(5) = 3U; I2C0_ENABLE = 0U; I2C0_CON = 0x65U; uint32_t half = rp_udiv(F_CPU, 2UL * (uint32_t)freq_hz); I2C0_SS_SCL_HCNT = half; I2C0_SS_SCL_LCNT = half; I2C0_ENABLE = 1U; }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) { I2C0_ENABLE = 0U; I2C0_TAR = (uint32_t)addr & 0x7FU; I2C0_ENABLE = 1U; I2C0_DATA_CMD = (uint32_t)reg_addr & 0xFFU; while (!(I2C0_STATUS & 0x02U)) {} I2C0_DATA_CMD = ((uint32_t)data & 0xFFU) | (1U << 9); while (!(I2C0_STATUS & 0x04U)) {} return true; }
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) { I2C0_ENABLE = 0U; I2C0_TAR = (uint32_t)addr & 0x7FU; I2C0_ENABLE = 1U; I2C0_DATA_CMD = (uint32_t)reg_addr & 0xFFU; while (!(I2C0_STATUS & 0x02U)) {} I2C0_DATA_CMD = (1U << 8) | (1U << 9); while (!(I2C0_STATUS & 0x08U)) {} return (int64_t)(I2C0_DATA_CMD & 0xFFU); }
