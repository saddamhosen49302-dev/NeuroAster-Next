#include "stm32f4.h"

#define RCC_AHB1ENR (*(volatile uint32_t*)0x40023830UL)
#define RCC_APB1ENR (*(volatile uint32_t*)0x40023840UL)
#define RCC_APB2ENR (*(volatile uint32_t*)0x40023844UL)

static USART_TypeDef* usart_regs(int id) {
    switch (id) {
        case 1: return (USART_TypeDef*)0x40011000UL;
        case 2: return (USART_TypeDef*)0x40004400UL;
        case 3: return (USART_TypeDef*)0x40004800UL;
        case 6: return (USART_TypeDef*)0x40011400UL;
        default: return (USART_TypeDef*)0x40004400UL;
    }
}

/* GPIO alt-function AF7 (USART1/2/3/6) */
static void gpio_af7(int port, int pin) {
    volatile uint32_t* moder = (volatile uint32_t*)(0x40020000UL + (uint32_t)port * 0x400UL);
    volatile uint32_t* afr = (volatile uint32_t*)(0x40020000UL + (uint32_t)port * 0x400UL + 0x20);
    *moder &= ~(3u << (pin * 2));
    *moder |=  (2u << (pin * 2));
    uint32_t idx = (uint32_t)(pin / 8);
    uint32_t shift = (uint32_t)((pin % 8) * 4);
    afr[idx] &= ~(0xFu << shift);
    afr[idx] |=  (7u << shift);
}

int hal_usart_init(int id, int baud, int tx_port, int tx_pin, int rx_port, int rx_pin) {
    /* Clock enable */
    if (id == 1) RCC_APB2ENR |= (1u << 4);
    else if (id == 6) RCC_APB2ENR |= (1u << 5);
    else if (id == 2) RCC_APB1ENR |= (1u << 17);
    else if (id == 3) RCC_APB1ENR |= (1u << 18);
    RCC_AHB1ENR |= (1u << tx_port) | (1u << rx_port);
    gpio_af7(tx_port, tx_pin);
    gpio_af7(rx_port, rx_pin);
    USART_TypeDef* u = usart_regs(id);
    u->CR1 = 0;
    u->BRR = 16000000UL / (uint32_t)baud;
    u->CR1 = (1u << 13) | (1u << 3) | (1u << 2);
    return 0;
}

int hal_usart_putc(int id, int c) {
    USART_TypeDef* u = usart_regs(id);
    while (!(u->SR & (1u << 7))) { }
    u->DR = (uint32_t)(uint8_t)c;
    return 0;
}

int hal_usart_getc(int id) {
    USART_TypeDef* u = usart_regs(id);
    while (!(u->SR & (1u << 5))) { }
    return (int)(u->DR & 0xFFu);
}

int hal_usart_puts(int id, const char* s) {
    while (*s) { hal_usart_putc(id, *s); s++; }
    return 0;
}