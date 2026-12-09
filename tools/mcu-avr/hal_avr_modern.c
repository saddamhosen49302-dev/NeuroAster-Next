#include "aster_hal.h"
#include <avr/io.h>
#include <avr/interrupt.h>
#include <util/delay.h>
#define ASTER_MAX_TASKS 8
typedef struct { void (*fn)(void); uint32_t period; uint32_t last_run; bool active; } aster_task_t;
static aster_task_t g_tasks[ASTER_MAX_TASKS];
static volatile uint32_t g_ticks = 0;
ISR(TCB0_INT_vect) { TCB0.INTFLAGS = TCB_CAPT_bm; g_ticks++; }
void aster_rtos_init(void) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) g_tasks[i].active = false; TCB0.CCMP = (uint16_t)((F_CPU / 1000UL) - 1UL); TCB0.INTCTRL = TCB_CAPT_bm; TCB0.CTRLA = TCB_CLKSEL_DIV1_gc | TCB_ENABLE_bm; sei(); }
int64_t aster_millis(void) { uint32_t t; uint8_t s = SREG; cli(); t = g_ticks; SREG = s; return (int64_t)t; }
int64_t aster_task_add(void (*fn)(void), int64_t period_ms) { for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (!g_tasks[i].active) { g_tasks[i].fn = fn; g_tasks[i].period = (uint32_t)period_ms; g_tasks[i].last_run = (uint32_t)aster_millis(); g_tasks[i].active = true; return (int64_t)i; } } return -1; }
void aster_rtos_run(void) { while (1) { uint32_t now = (uint32_t)aster_millis(); for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) { if (g_tasks[i].active && (uint32_t)(now - g_tasks[i].last_run) >= g_tasks[i].period) { g_tasks[i].last_run = now; g_tasks[i].fn(); } } } }
void aster_gpio_mode(int64_t pin, int64_t mode) { uint8_t p = (uint8_t)pin; if (p < 8) { if (mode == 1) PORTA.DIRSET = (uint8_t)(1U << p); else PORTA.DIRCLR = (uint8_t)(1U << p); } }
void aster_gpio_write(int64_t pin, bool high) { uint8_t p = (uint8_t)pin; if (p < 8) { if (high) PORTA.OUTSET = (uint8_t)(1U << p); else PORTA.OUTCLR = (uint8_t)(1U << p); } }
bool aster_gpio_read(int64_t pin) { uint8_t p = (uint8_t)pin; if (p < 8) return (PORTA.IN & (uint8_t)(1U << p)) != 0; return false; }
void aster_uart_init(int64_t baud) { uint64_t b_in = (uint64_t)baud; uint32_t b = (uint32_t)(((uint64_t)F_CPU * 64ULL) / (16ULL * b_in)); USART0.BAUD = (uint16_t)b; USART0.CTRLB = USART_TXEN_bm | USART_RXEN_bm; USART0.CTRLC = USART_CHSIZE_8BIT_gc; }
void aster_uart_write_byte(int64_t data) { while (!(USART0.STATUS & USART_DREIF_bm)) {} USART0.TXDATAL = (uint8_t)data; }
int64_t aster_uart_read_byte(void) { while (!(USART0.STATUS & USART_RXCIF_bm)) {} return (int64_t)USART0.RXDATAL; }
void aster_pwm_init(int64_t channel) { (void)channel; PORTA.DIRSET = PIN0_bm; TCA0.SINGLE.CTRLB = TCA_SINGLE_CMP0EN_bm | TCA_SINGLE_WGMODE_SINGLESLOPE_gc; TCA0.SINGLE.PER = 255U; TCA0.SINGLE.CMP0BUF = 0U; TCA0.SINGLE.CTRLA = TCA_SINGLE_CLKSEL_DIV8_gc | TCA_SINGLE_ENABLE_bm; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; TCA0.SINGLE.CMP0BUF = (uint8_t)duty; }
int64_t aster_adc_read(int64_t channel) { VREF.ADC0REF = VREF_REFSEL_VDD_gc; ADC0.CTRLC = ADC_PRESC_DIV16_gc; ADC0.MUXPOS = (ADC_MUXPOS_t)((uint8_t)channel & 0x1FU); ADC0.CTRLA = ADC_ENABLE_bm | ADC_RESSEL_10BIT_gc; ADC0.COMMAND = ADC_STCONV_bm; while (!(ADC0.INTFLAGS & ADC_RESRDY_bm)) {} ADC0.INTFLAGS = ADC_RESRDY_bm; return (int64_t)ADC0.RES; }
void aster_delay_ms(int64_t ms) { while (ms-- > 0) { _delay_ms(1); } }
void aster_spi_init(void) { PORTA.DIRSET = PIN4_bm | PIN6_bm | PIN7_bm; SPI0.CTRLA = SPI_MASTER_bm | SPI_PRESC_DIV16_gc | SPI_ENABLE_bm; }
int64_t aster_spi_transfer(int64_t data) { SPI0.DATA = (uint8_t)data; while (!(SPI0.INTFLAGS & SPI_IF_bm)) {} return (int64_t)SPI0.DATA; }
void aster_i2c_init(int64_t freq_hz) { uint32_t f = (uint32_t)freq_hz; TWI0.MBAUD = (uint8_t)((F_CPU / (2UL * f)) - 5UL); TWI0.MCTRLA = TWI_ENABLE_bm; TWI0.MSTATUS = TWI_BUSSTATE_IDLE_gc; }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) { TWI0.MADDR = (uint8_t)(((uint8_t)addr << 1) & 0xFEU); while (!(TWI0.MSTATUS & TWI_WIF_bm)) {} if (TWI0.MSTATUS & TWI_RXACK_bm) { TWI0.MCTRLB = TWI_MCMD_STOP_gc; return false; } TWI0.MDATA = (uint8_t)reg_addr; while (!(TWI0.MSTATUS & TWI_WIF_bm)) {} TWI0.MDATA = (uint8_t)data; while (!(TWI0.MSTATUS & TWI_WIF_bm)) {} TWI0.MCTRLB = TWI_MCMD_STOP_gc; return true; }
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) { TWI0.MADDR = (uint8_t)(((uint8_t)addr << 1) & 0xFEU); while (!(TWI0.MSTATUS & TWI_WIF_bm)) {} if (TWI0.MSTATUS & TWI_RXACK_bm) { TWI0.MCTRLB = TWI_MCMD_STOP_gc; return -1; } TWI0.MDATA = (uint8_t)reg_addr; while (!(TWI0.MSTATUS & TWI_WIF_bm)) {} TWI0.MADDR = (uint8_t)(((uint8_t)addr << 1) | 0x01U); while (!(TWI0.MSTATUS & TWI_RIF_bm)) { if (TWI0.MSTATUS & TWI_WIF_bm) { TWI0.MCTRLB = TWI_MCMD_STOP_gc; return -1; } } uint8_t val = TWI0.MDATA; TWI0.MCTRLB = TWI_ACKACT_NACK_gc | TWI_MCMD_STOP_gc; return (int64_t)val; }
