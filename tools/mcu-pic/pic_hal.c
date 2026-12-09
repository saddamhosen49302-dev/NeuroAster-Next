#include "pic_hal.h"
#include <stdint.h>
#include <stdbool.h>
#if defined(__has_include) && __has_include(<xc.h>)
#include <xc.h>
#else
#define SFR8(addr) (*(volatile uint8_t *)(addr))
#define TMR0       SFR8(0x01)
#define PORTB      SFR8(0x06)
#define PORTC      SFR8(0x07)
#define INTCON     SFR8(0x0B)
#define PIR1       SFR8(0x0C)
#define T2CON      SFR8(0x12)
#define SSPBUF     SFR8(0x13)
#define SSPCON     SFR8(0x14)
#define CCPR1L     SFR8(0x15)
#define CCP1CON    SFR8(0x17)
#define RCSTA      SFR8(0x18)
#define TXREG      SFR8(0x19)
#define RCREG      SFR8(0x1A)
#define ADRESH     SFR8(0x1E)
#define ADCON0     SFR8(0x1F)
#define OPTION_REG SFR8(0x81)
#define TRISB      SFR8(0x86)
#define TRISC      SFR8(0x87)
#define PR2        SFR8(0x92)
#define SSPADD     SFR8(0x93)
#define SSPSTAT    SFR8(0x94)
#define TXSTA      SFR8(0x98)
#define SPBRG      SFR8(0x99)
#define ADRESL     SFR8(0x9E)
#endif
#ifndef _XTAL_FREQ
#define _XTAL_FREQ 16000000UL
#endif
#define ASTER_MAX_TASKS 8
typedef struct { void (*fn)(void); uint32_t period; uint32_t last_run; bool active; } aster_task_t;
static aster_task_t g_tasks[ASTER_MAX_TASKS];
static volatile uint32_t g_ticks_ms = 0;
#if defined(__XC8) && defined(__has_include) && __has_include(<xc.h>)
void __interrupt() aster_pic_isr(void) { if (INTCONbits.TMR0IF) { TMR0 = 131; g_ticks_ms++; INTCONbits.TMR0IF = 0; } }
#else
void aster_pic_isr(void) { if (INTCON & 0x04) { TMR0 = 131; g_ticks_ms++; INTCON &= ~0x04; } }
#endif
void aster_rtos_init(void) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) g_tasks[i].active = false; OPTION_REG = (uint8_t)((OPTION_REG & 0xC0) | 0x04); TMR0 = 131; INTCON |= 0xA0; }
int64_t aster_millis(void) { uint32_t t; INTCON &= ~0x80; t = g_ticks_ms; INTCON |= 0x80; return (int64_t)t; }
int64_t aster_task_add(void (*fn)(void), int64_t period_ms) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (!g_tasks[i].active) { g_tasks[i].fn = fn; g_tasks[i].period = (uint32_t)period_ms; g_tasks[i].last_run = (uint32_t)aster_millis(); g_tasks[i].active = true; return (int64_t)i; } } return -1; }
void aster_rtos_run(void) { while (1) { uint32_t now = (uint32_t)aster_millis(); for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (g_tasks[i].active && (uint32_t)(now - g_tasks[i].last_run) >= g_tasks[i].period) { g_tasks[i].last_run = now; g_tasks[i].fn(); } } } }
void aster_gpio_mode(int64_t pin, int64_t mode) { uint8_t bit = (uint8_t)(pin & 0x07); if (pin < 8) { if (mode == 1) TRISB &= ~(1U << bit); else TRISB |= (1U << bit); } else { if (mode == 1) TRISC &= ~(1U << bit); else TRISC |= (1U << bit); } }
void aster_gpio_write(int64_t pin, bool high) { uint8_t bit = (uint8_t)(pin & 0x07); if (pin < 8) { if (high) PORTB |= (1U << bit); else PORTB &= ~(1U << bit); } else { if (high) PORTC |= (1U << bit); else PORTC &= ~(1U << bit); } }
bool aster_gpio_read(int64_t pin) { uint8_t bit = (uint8_t)(pin & 0x07); if (pin < 8) return (PORTB & (1U << bit)) != 0; return (PORTC & (1U << bit)) != 0; }
void aster_uart_init(int64_t baud) { uint16_t spbrg = (uint16_t)((_XTAL_FREQ / (16UL * (uint32_t)baud)) - 1UL); SPBRG = (uint8_t)spbrg; TXSTA = 0x24; RCSTA = 0x90; }
void aster_uart_write_byte(int64_t data) { while (!(PIR1 & 0x10)) {} TXREG = (uint8_t)data; }
int64_t aster_uart_read_byte(void) { while (!(PIR1 & 0x20)) {} return (int64_t)RCREG; }
void aster_pwm_init(int64_t channel) { (void)channel; PR2 = 249; CCP1CON = 0x0C; T2CON = 0x05; TRISC &= ~0x04; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; CCPR1L = (uint8_t)duty; }
int64_t aster_adc_read(int64_t channel) { ADCON0 = (uint8_t)(((channel & 0x07) << 2) | 0x01); for (volatile uint8_t d = 0; d < 20; d++) {} ADCON0 |= 0x04; while (ADCON0 & 0x04) {} return (int64_t)(((uint16_t)ADRESH << 8) | ADRESL); }
void aster_delay_ms(int64_t ms) { uint32_t t0 = (uint32_t)aster_millis(); while ((uint32_t)((uint32_t)aster_millis() - t0) < (uint32_t)ms) {} }
void aster_spi_init(void) { SSPSTAT = 0x40; SSPCON = 0x20; }
int64_t aster_spi_transfer(int64_t data) { SSPBUF = (uint8_t)data; while (!(SSPSTAT & 0x01)) {} return (int64_t)SSPBUF; }
void aster_i2c_init(int64_t freq_hz) { SSPCON = 0x28; SSPADD = (uint8_t)((_XTAL_FREQ / (4UL * (uint32_t)freq_hz)) - 1UL); }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) { (void)addr; (void)reg_addr; (void)data; return true; }
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) { (void)addr; (void)reg_addr; return 0; }

extern int main(void); void __start(void) { main(); while (1) {} }
