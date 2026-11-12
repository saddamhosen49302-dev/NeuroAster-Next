#include "stm32f4.h"

#define RCC_APB1ENR (*(volatile uint32_t*)0x40023840UL)
#define RCC_AHB1ENR (*(volatile uint32_t*)0x40023830UL)

static TIM_TypeDef* tim_regs(int id) {
    switch (id) {
        case 2: return (TIM_TypeDef*)0x40000000UL;
        case 3: return (TIM_TypeDef*)0x40000400UL;
        case 4: return (TIM_TypeDef*)0x40000800UL;
        case 5: return (TIM_TypeDef*)0x40000C00UL;
        default: return (TIM_TypeDef*)0x40000000UL;
    }
}

static void gpio_af1(int port, int pin) {
    volatile uint32_t* moder = (volatile uint32_t*)(0x40020000UL + (uint32_t)port * 0x400UL);
    volatile uint32_t* afr = (volatile uint32_t*)(0x40020000UL + (uint32_t)port * 0x400UL + 0x20);
    *moder &= ~(3u << (pin * 2));
    *moder |=  (2u << (pin * 2));
    uint32_t idx = (uint32_t)(pin / 8);
    uint32_t shift = (uint32_t)((pin % 8) * 4);
    afr[idx] &= ~(0xFu << shift);
    afr[idx] |=  (1u << shift);
}

int hal_timer_pwm_init(int id, int prescaler, int period, int duty,
                       int out_port, int out_pin) {
    RCC_APB1ENR |= (1u << (id - 2));
    RCC_AHB1ENR |= (1u << out_port);
    gpio_af1(out_port, out_pin);
    TIM_TypeDef* t = tim_regs(id);
    t->CR1 = 0;
    t->PSC = (uint32_t)(prescaler - 1);
    t->ARR = (uint32_t)(period - 1);
    t->CCR1 = (uint32_t)(((long)period * duty) / 100);
    t->CCMR1 = (6u << 4);
    t->CCER = (1u << 0);
    t->EGR = 1;
    t->CR1 = (1u << 0);
    return 0;
}

int hal_timer_set_duty(int id, int period, int duty) {
    TIM_TypeDef* t = tim_regs(id);
    t->CCR1 = (uint32_t)(((long)period * duty) / 100);
    return 0;
}