#include "aster_hal.h"
#include <avr/io.h>
void aster_gpio_mode(aster_pin_t pin, aster_pin_mode_t mode) { if (pin < 8) { if (mode == ASTER_PIN_OUTPUT) PORTA.DIRSET = (uint8_t)(1U << pin); else PORTA.DIRCLR = (uint8_t)(1U << pin); } }
void aster_gpio_write(aster_pin_t pin, bool high) { if (pin < 8) { if (high) PORTA.OUTSET = (uint8_t)(1U << pin); else PORTA.OUTCLR = (uint8_t)(1U << pin); } }
bool aster_gpio_read(aster_pin_t pin) { if (pin < 8) return (PORTA.IN & (uint8_t)(1U << pin)) != 0; return false; }
void aster_uart_init(uint32_t baud) { uint32_t b = (uint32_t)(((uint64_t)F_CPU * 64ULL) / (16ULL * baud)); USART0.BAUD = (uint16_t)b; USART0.CTRLB = USART_TXEN_bm; USART0.CTRLC = USART_CHSIZE_8BIT_gc; }
void aster_uart_write_byte(uint8_t data) { while (!(USART0.STATUS & USART_DREIF_bm)) {} USART0.TXDATAL = data; }
void aster_pwm_init(uint8_t channel) { (void)channel; PORTA.DIRSET = PIN0_bm; TCA0.SINGLE.CTRLB = TCA_SINGLE_CMP0EN_bm | TCA_SINGLE_WGMODE_SINGLESLOPE_gc; TCA0.SINGLE.PER = 255U; TCA0.SINGLE.CMP0BUF = 0U; TCA0.SINGLE.CTRLA = TCA_SINGLE_CLKSEL_DIV8_gc | TCA_SINGLE_ENABLE_bm; }
void aster_pwm_set_duty(uint8_t channel, uint8_t duty) { (void)channel; TCA0.SINGLE.CMP0BUF = duty; }
