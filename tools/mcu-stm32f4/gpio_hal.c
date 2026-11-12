#include "stm32f4.h"

#define GPIO_BASE 0x40020000UL
#define GPIO_STRIDE 0x400UL
#define RCC_AHB1ENR (*(volatile uint32_t*)0x40023830UL)

static GPIO_TypeDef* port_regs(int port) {
    return (GPIO_TypeDef*)(GPIO_BASE + (uint32_t)port * GPIO_STRIDE);
}

int hal_gpio_init(int port, int pin) {
    RCC_AHB1ENR |= (1u << port);
    GPIO_TypeDef* g = port_regs(port);
    g->MODER &= ~(3u << (pin * 2));
    g->MODER |=  (1u << (pin * 2));
    return 0;
}
int hal_gpio_set(int port, int pin) { port_regs(port)->ODR |= (1u << pin); return 0; }
int hal_gpio_clear(int port, int pin) { port_regs(port)->ODR &= ~(1u << pin); return 0; }
int hal_gpio_toggle(int port, int pin) { port_regs(port)->ODR ^= (1u << pin); return 0; }
int hal_delay_ms(int ms) {
    while (ms-- > 0) { volatile uint32_t i = 2000; while (i--) {} }
    return 0;
}