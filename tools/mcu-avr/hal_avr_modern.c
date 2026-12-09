#include "aster_hal.h"
#include <avr/io.h>
#include <util/delay.h>
void aster_gpio_mode(int64_t pin, int64_t mode) { uint8_t p = (uint8_t)pin; if (p < 8) { if (mode == 1) PORTA.DIRSET = (uint8_t)(1U << p); else PORTA.DIRCLR = (uint8_t)(1U << p); } }
void aster_gpio_write(int64_t pin, bool high) { uint8_t p = (uint8_t)pin; if (p < 8) { if (high) PORTA.OUTSET = (uint8_t)(1U << p); else PORTA.OUTCLR = (uint8_t)(1U << p); } }
bool aster_gpio_read(int64_t pin) { uint8_t p = (uint8_t)pin; if (p < 8) return (PORTA.IN & (uint8_t)(1U << p)) != 0; return false; }
void aster_uart_init(int64_t baud) { uint64_t b_in = (uint64_t)baud; uint32_t b = (uint32_t)(((uint64_t)F_CPU * 64ULL) / (16ULL * b_in)); USART0.BAUD = (uint16_t)b; USART0.CTRLB = USART_TXEN_bm; USART0.CTRLC = USART_CHSIZE_8BIT_gc; }
void aster_uart_write_byte(int64_t data) { while (!(USART0.STATUS & USART_DREIF_bm)) {} USART0.TXDATAL = (uint8_t)data; }
void aster_pwm_init(int64_t channel) { (void)channel; PORTA.DIRSET = PIN0_bm; TCA0.SINGLE.CTRLB = TCA_SINGLE_CMP0EN_bm | TCA_SINGLE_WGMODE_SINGLESLOPE_gc; TCA0.SINGLE.PER = 255U; TCA0.SINGLE.CMP0BUF = 0U; TCA0.SINGLE.CTRLA = TCA_SINGLE_CLKSEL_DIV8_gc | TCA_SINGLE_ENABLE_bm; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; TCA0.SINGLE.CMP0BUF = (uint8_t)duty; }
int64_t aster_adc_read(int64_t channel) { VREF.ADC0REF = VREF_REFSEL_VDD_gc; ADC0.CTRLC = ADC_PRESC_DIV16_gc; ADC0.MUXPOS = (ADC_MUXPOS_t)((uint8_t)channel & 0x1FU); ADC0.CTRLA = ADC_ENABLE_bm | ADC_RESSEL_10BIT_gc; ADC0.COMMAND = ADC_STCONV_bm; while (!(ADC0.INTFLAGS & ADC_RESRDY_bm)) {} ADC0.INTFLAGS = ADC_RESRDY_bm; return (int64_t)ADC0.RES; }
void aster_delay_ms(int64_t ms) { while (ms-- > 0) { _delay_ms(1); } }
