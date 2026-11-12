#include "stm32f4.h"

#define RCC_APB1ENR (*(volatile uint32_t*)0x40023840UL)
#define RCC_APB2ENR (*(volatile uint32_t*)0x40023844UL)
#define RCC_AHB1ENR (*(volatile uint32_t*)0x40023830UL)

static SPI_TypeDef* spi_regs(int id) {
    switch (id) {
        case 1: return (SPI_TypeDef*)0x40013000UL;
        case 2: return (SPI_TypeDef*)0x40003800UL;
        case 3: return (SPI_TypeDef*)0x40003C00UL;
        default: return (SPI_TypeDef*)0x40013000UL;
    }
}

static void gpio_af5(int port, int pin) {
    volatile uint32_t* moder = (volatile uint32_t*)(0x40020000UL + (uint32_t)port * 0x400UL);
    volatile uint32_t* afr = (volatile uint32_t*)(0x40020000UL + (uint32_t)port * 0x400UL + 0x20);
    *moder &= ~(3u << (pin * 2));
    *moder |=  (2u << (pin * 2));
    uint32_t idx = (uint32_t)(pin / 8);
    uint32_t shift = (uint32_t)((pin % 8) * 4);
    afr[idx] &= ~(0xFu << shift);
    afr[idx] |=  (5u << shift);
}

int hal_spi_init(int id, int prescaler, int sck_port, int sck_pin,
                 int mosi_port, int mosi_pin, int miso_port, int miso_pin) {
    if (id == 1) RCC_APB2ENR |= (1u << 12);
    else if (id == 2) RCC_APB1ENR |= (1u << 14);
    else if (id == 3) RCC_APB1ENR |= (1u << 15);
    RCC_AHB1ENR |= (1u << sck_port) | (1u << mosi_port) | (1u << miso_port);
    gpio_af5(sck_port, sck_pin);
    gpio_af5(mosi_port, mosi_pin);
    gpio_af5(miso_port, miso_pin);
    SPI_TypeDef* s = spi_regs(id);
    s->CR1 = 0;
    s->CR1 = (1u << 2) | (1u << 9) | ((uint32_t)(prescaler & 0x7) << 3);
    s->CR1 |= (1u << 6);
    return 0;
}

int hal_spi_transfer(int id, int byte) {
    SPI_TypeDef* s = spi_regs(id);
    while (!(s->SR & (1u << 1))) { }
    s->DR = (uint32_t)(uint8_t)byte;
    while (!(s->SR & (1u << 0))) { }
    return (int)(s->DR & 0xFFu);
}