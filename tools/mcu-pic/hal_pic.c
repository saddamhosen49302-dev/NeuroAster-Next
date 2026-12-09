#include "aster_hal.h"
#include <xc.h>
#include <stdint.h>
#include <stdbool.h>
#ifndef _XTAL_FREQ
#define _XTAL_FREQ 16000000UL
#endif
#define ASTER_MAX_TASKS 8
typedef struct { void (*fn)(void); uint32_t period; uint32_t last_run; bool active; } aster_task_t;
static aster_task_t g_tasks[ASTER_MAX_TASKS];
static volatile uint32_t g_ticks_ms = 0;
void __interrupt() aster_pic_isr(void) { if (INTCONbits.TMR0IF) { TMR0 = 131; g_ticks_ms++; INTCONbits.TMR0IF = 0; } }
void aster_rtos_init(void) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) g_tasks[i].active = false; OPTION_REGbits.T0CS = 0; OPTION_REGbits.PSA = 0; OPTION_REGbits.PS = 0b100; TMR0 = 131; INTCONbits.TMR0IE = 1; INTCONbits.GIE = 1; }
int64_t aster_millis(void) { uint32_t t; INTCONbits.GIE = 0; t = g_ticks_ms; INTCONbits.GIE = 1; return (int64_t)t; }
int64_t aster_task_add(void (*fn)(void), int64_t period_ms) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (!g_tasks[i].active) { g_tasks[i].fn = fn; g_tasks[i].period = (uint32_t)period_ms; g_tasks[i].last_run = (uint32_t)aster_millis(); g_tasks[i].active = true; return (int64_t)i; } } return -1; }
void aster_rtos_run(void) { while (1) { uint32_t now = (uint32_t)aster_millis(); for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (g_tasks[i].active && (uint32_t)(now - g_tasks[i].last_run) >= g_tasks[i].period) { g_tasks[i].last_run = now; g_tasks[i].fn(); } } } }
void aster_gpio_mode(int64_t pin, int64_t mode) { uint8_t bit = (uint8_t)(pin & 0x07); if (pin < 8) { if (mode == 1) TRISB &= ~(1U << bit); else TRISB |= (1U << bit); } else { if (mode == 1) TRISC &= ~(1U << bit); else TRISC |= (1U << bit); } }
void aster_gpio_write(int64_t pin, bool high) { uint8_t bit = (uint8_t)(pin & 0x07); if (pin < 8) { if (high) LATB |= (1U << bit); else LATB &= ~(1U << bit); } else { if (high) LATC |= (1U << bit); else LATC &= ~(1U << bit); } }
bool aster_gpio_read(int64_t pin) { uint8_t bit = (uint8_t)(pin & 0x07); if (pin < 8) return (PORTB & (1U << bit)) != 0; return (PORTC & (1U << bit)) != 0; }
void aster_uart_init(int64_t baud) { uint16_t spbrg = (uint16_t)((_XTAL_FREQ / (16UL * (uint32_t)baud)) - 1UL); SPBRG = (uint8_t)spbrg; TXSTAbits.BRGH = 1; TXSTAbits.SYNC = 0; RCSTAbits.SPEN = 1; TXSTAbits.TXEN = 1; RCSTAbits.CREN = 1; }
void aster_uart_write_byte(int64_t data) { while (!PIR1bits.TXIF) {} TXREG = (uint8_t)data; }
int64_t aster_uart_read_byte(void) { while (!PIR1bits.RCIF) {} return (int64_t)RCREG; }
void aster_pwm_init(int64_t channel) { (void)channel; PR2 = 249; CCP1CON = 0x0C; T2CON = 0x05; TRISCbits.TRISC2 = 0; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; CCPR1L = (uint8_t)duty; }
int64_t aster_adc_read(int64_t channel) { ADCON0 = (uint8_t)(((channel & 0x07) << 2) | 0x01); __delay_us(10); ADCON0bits.GO = 1; while (ADCON0bits.GO) {} return (int64_t)(((uint16_t)ADRESH << 8) | ADRESL); }
void aster_delay_ms(int64_t ms) { uint32_t t0 = (uint32_t)aster_millis(); while ((uint32_t)((uint32_t)aster_millis() - t0) < (uint32_t)ms) {} }
void aster_spi_init(void) { SSPSTAT = 0x40; SSPCON = 0x20; }
int64_t aster_spi_transfer(int64_t data) { SSPBUF = (uint8_t)data; while (!SSPSTATbits.BF) {} return (int64_t)SSPBUF; }
void aster_i2c_init(int64_t freq_hz) { SSPCON = 0x28; SSPADD = (uint8_t)((_XTAL_FREQ / (4UL * (uint32_t)freq_hz)) - 1UL); }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) { SSPCON2bits.SEN = 1; while (SSPCON2bits.SEN) {} SSPBUF = (uint8_t)((addr << 1) & 0xFE); while (SSPSTATbits.BF) {} SSPBUF = (uint8_t)reg_addr; while (SSPSTATbits.BF) {} SSPBUF = (uint8_t)data; while (SSPSTATbits.BF) {} SSPCON2bits.PEN = 1; while (SSPCON2bits.PEN) {} return true; }
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) { (void)addr; (void)reg_addr; return 0; }
