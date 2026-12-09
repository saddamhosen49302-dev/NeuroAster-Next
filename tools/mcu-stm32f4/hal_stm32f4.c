#include "aster_hal.h"
#include <stdint.h>
#include <stdbool.h>
#ifndef F_CPU
#define F_CPU 16000000UL
#endif
#define REG32(addr) (*(volatile uint32_t *)(addr))
#define RCC_AHB1ENR   REG32(0x40023830UL)
#define RCC_APB1ENR   REG32(0x40023840UL)
#define RCC_APB2ENR   REG32(0x40023844UL)
#define GPIOA_MODER   REG32(0x40020000UL)
#define GPIOA_AFRL    REG32(0x40020020UL)
#define GPIOA_IDR     REG32(0x40020010UL)
#define GPIOA_BSRR    REG32(0x40020018UL)
#define GPIOB_MODER   REG32(0x40020400UL)
#define GPIOB_OTYPER  REG32(0x40020404UL)
#define GPIOB_AFRL    REG32(0x40020420UL)
#define USART2_SR     REG32(0x40004400UL)
#define USART2_DR     REG32(0x40004404UL)
#define USART2_BRR    REG32(0x40004408UL)
#define USART2_CR1    REG32(0x4000440CUL)
#define TIM2_CR1      REG32(0x40000000UL)
#define TIM2_CCMR1    REG32(0x40000018UL)
#define TIM2_CCER     REG32(0x40000020UL)
#define TIM2_PSC      REG32(0x40000028UL)
#define TIM2_ARR      REG32(0x4000002CUL)
#define TIM2_CCR1     REG32(0x40000034UL)
#define ADC1_SR       REG32(0x40012000UL)
#define ADC1_CR2      REG32(0x40012008UL)
#define ADC1_SQR3     REG32(0x40012034UL)
#define ADC1_DR       REG32(0x4001204CUL)
#define SPI1_CR1      REG32(0x40013000UL)
#define SPI1_SR       REG32(0x40013008UL)
#define SPI1_DR       REG32(0x4001300CUL)
#define I2C1_CR1      REG32(0x40005400UL)
#define I2C1_CR2      REG32(0x40005404UL)
#define I2C1_DR       REG32(0x40005410UL)
#define I2C1_SR1      REG32(0x40005414UL)
#define I2C1_SR2      REG32(0x40005418UL)
#define I2C1_CCR      REG32(0x4000541CUL)
#define I2C1_TRISE    REG32(0x40005420UL)
#define SYST_CSR      REG32(0xE000E010UL)
#define SYST_RVR      REG32(0xE000E014UL)
#define SYST_CVR      REG32(0xE000E018UL)
#define ASTER_MAX_TASKS 8
typedef struct { void (*fn)(void); uint32_t period; uint32_t last_run; bool active; } aster_task_t;
static aster_task_t g_tasks[ASTER_MAX_TASKS];
static volatile uint32_t g_ticks = 0;
void SysTick_Handler(void) { g_ticks++; }
void aster_rtos_init(void) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) g_tasks[i].active = false; SYST_RVR = (F_CPU / 1000UL) - 1UL; SYST_CVR = 0UL; SYST_CSR = 0x07UL; }
int64_t aster_millis(void) { return (int64_t)g_ticks; }
int64_t aster_task_add(void (*fn)(void), int64_t period_ms) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (!g_tasks[i].active) { g_tasks[i].fn = fn; g_tasks[i].period = (uint32_t)period_ms; g_tasks[i].last_run = g_ticks; g_tasks[i].active = true; return (int64_t)i; } } return -1; }
void aster_rtos_run(void) { while (1) { uint32_t now = g_ticks; for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (g_tasks[i].active && (uint32_t)(now - g_tasks[i].last_run) >= g_tasks[i].period) { g_tasks[i].last_run = now; g_tasks[i].fn(); } } } }
void aster_gpio_mode(int64_t pin, int64_t mode) { uint32_t p = (uint32_t)pin; if (p < 8U) { RCC_AHB1ENR |= 0x01U; GPIOA_MODER &= ~(3U << (p * 2U)); if (mode == 1) GPIOA_MODER |= (1U << (p * 2U)); } }
void aster_gpio_write(int64_t pin, bool high) { uint32_t p = (uint32_t)pin; if (p < 8U) GPIOA_BSRR = high ? (1U << p) : (1U << (p + 16U)); }
bool aster_gpio_read(int64_t pin) { uint32_t p = (uint32_t)pin; if (p < 8U) return (GPIOA_IDR & (1U << p)) != 0U; return false; }
void aster_uart_init(int64_t baud) { RCC_AHB1ENR |= 0x01U; RCC_APB1ENR |= (1U << 17); GPIOA_MODER = (GPIOA_MODER & ~(0xFU << 4)) | (0xAU << 4); GPIOA_AFRL = (GPIOA_AFRL & ~(0xFFU << 8)) | (0x77U << 8); USART2_BRR = (uint32_t)(F_CPU / (uint32_t)baud); USART2_CR1 = (1U << 13) | (1U << 3) | (1U << 2); }
void aster_uart_write_byte(int64_t data) { while (!(USART2_SR & (1U << 7))) {} USART2_DR = (uint8_t)data; }
int64_t aster_uart_read_byte(void) { while (!(USART2_SR & (1U << 5))) {} return (int64_t)(USART2_DR & 0xFFU); }
void aster_pwm_init(int64_t channel) { (void)channel; RCC_AHB1ENR |= 0x01U; RCC_APB1ENR |= 0x01U; GPIOA_MODER = (GPIOA_MODER & ~0x3U) | 0x2U; GPIOA_AFRL = (GPIOA_AFRL & ~0xFU) | 0x1U; TIM2_PSC = (F_CPU / 1000000UL) - 1UL; TIM2_ARR = 255U; TIM2_CCR1 = 0U; TIM2_CCMR1 = (6U << 4) | (1U << 3); TIM2_CCER = 0x01U; TIM2_CR1 = 0x01U; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; TIM2_CCR1 = (uint32_t)duty & 0xFFU; }
int64_t aster_adc_read(int64_t channel) { uint32_t ch = (uint32_t)channel & 0x0FU; RCC_AHB1ENR |= 0x01U; RCC_APB2ENR |= (1U << 8); GPIOA_MODER |= (3U << (ch * 2U)); ADC1_CR2 = 0x01U; ADC1_SQR3 = ch; ADC1_CR2 |= (1U << 30); while (!(ADC1_SR & 0x02U)) {} return (int64_t)(ADC1_DR & 0x0FFFU) >> 2; }
void aster_delay_ms(int64_t ms) { uint32_t start = g_ticks; if (SYST_CSR & 0x01U) { while ((uint32_t)(g_ticks - start) < (uint32_t)ms) {} } else { for (int64_t i = 0; i < ms; i++) { for (volatile uint32_t d = 0; d < (F_CPU / 4000UL); d++) {} } } }
void aster_spi_init(void) { RCC_AHB1ENR |= 0x01U; RCC_APB2ENR |= (1U << 12); GPIOA_MODER = (GPIOA_MODER & ~(0x3FU << 10)) | (0x2AU << 10); GPIOA_AFRL = (GPIOA_AFRL & ~(0xFFFU << 20)) | (0x555U << 20); SPI1_CR1 = (1U << 9) | (1U << 8) | (3U << 3) | (1U << 2) | (1U << 6); }
int64_t aster_spi_transfer(int64_t data) { while (!(SPI1_SR & (1U << 1))) {} SPI1_DR = (uint8_t)data; while (!(SPI1_SR & 0x01U)) {} return (int64_t)(SPI1_DR & 0xFFU); }
void aster_i2c_init(int64_t freq_hz) { RCC_AHB1ENR |= 0x02U; RCC_APB1ENR |= (1U << 21); GPIOB_MODER = (GPIOB_MODER & ~(0xFU << 12)) | (0xAU << 12); GPIOB_OTYPER |= (3U << 6); GPIOB_AFRL = (GPIOB_AFRL & ~(0xFFU << 24)) | (0x44U << 24); uint32_t mhz = F_CPU / 1000000UL; I2C1_CR2 = mhz; I2C1_CCR = (uint32_t)(F_CPU / (2UL * (uint32_t)freq_hz)); I2C1_TRISE = mhz + 1U; I2C1_CR1 = 0x01U; }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) { I2C1_CR1 |= (1U << 8); while (!(I2C1_SR1 & 0x01U)) {} I2C1_DR = (uint8_t)(((uint8_t)addr << 1) & 0xFEU); while (!(I2C1_SR1 & 0x02U)) { if (I2C1_SR1 & (1U << 10)) { I2C1_SR1 &= ~(1U << 10); I2C1_CR1 |= (1U << 9); return false; } } (void)I2C1_SR2; I2C1_DR = (uint8_t)reg_addr; while (!(I2C1_SR1 & (1U << 7))) {} I2C1_DR = (uint8_t)data; while (!(I2C1_SR1 & (1U << 2))) {} I2C1_CR1 |= (1U << 9); return true; }
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) { I2C1_CR1 |= (1U << 8); while (!(I2C1_SR1 & 0x01U)) {} I2C1_DR = (uint8_t)(((uint8_t)addr << 1) & 0xFEU); while (!(I2C1_SR1 & 0x02U)) { if (I2C1_SR1 & (1U << 10)) { I2C1_SR1 &= ~(1U << 10); I2C1_CR1 |= (1U << 9); return -1; } } (void)I2C1_SR2; I2C1_DR = (uint8_t)reg_addr; while (!(I2C1_SR1 & (1U << 7))) {} I2C1_CR1 |= (1U << 8); while (!(I2C1_SR1 & 0x01U)) {} I2C1_DR = (uint8_t)(((uint8_t)addr << 1) | 0x01U); while (!(I2C1_SR1 & 0x02U)) { if (I2C1_SR1 & (1U << 10)) { I2C1_SR1 &= ~(1U << 10); I2C1_CR1 |= (1U << 9); return -1; } } I2C1_CR1 &= ~(1U << 10); (void)I2C1_SR2; I2C1_CR1 |= (1U << 9); while (!(I2C1_SR1 & (1U << 6))) {} return (int64_t)(I2C1_DR & 0xFFU); }
