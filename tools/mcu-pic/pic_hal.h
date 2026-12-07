#ifndef ASTER_PIC_HAL_H
#define ASTER_PIC_HAL_H

#include <stdint.h>

/* Portable Register & GPIO Macros for PIC16 / PIC18 / PIC32 */
#if defined(__XC8) || defined(__SDCC_pic14) || defined(__SDCC_pic16)
  #include <xc.h>
  #define PIC_DELAY_MS(ms) __delay_ms(ms)
#elif defined(__XC32) || defined(__mips__)
  /* PIC32MX250F128B Peripheral Base Addresses */
  #define PIC32_TRISB (*(volatile uint32_t *)0xBF886110u)
  #define PIC32_LATB  (*(volatile uint32_t *)0xBF886130u)
  #define PIC32_PORTB (*(volatile uint32_t *)0xBF886120u)
#else
  /* Generic Standalone PIC16F877A / PIC18F4550 SFR Mapping */
  #define PIC_TRISB (*(volatile uint8_t *)0x86u)
  #define PIC_PORTB (*(volatile uint8_t *)0x06u)
  #define PIC_TRISD (*(volatile uint8_t *)0x88u)
  #define PIC_PORTD (*(volatile uint8_t *)0x08u)
#endif

void pic_gpio_init_out(uint8_t port, uint8_t pin);
void pic_gpio_write(uint8_t port, uint8_t pin, uint8_t val);

#endif /* ASTER_PIC_HAL_H */