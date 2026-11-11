#include "stm32f4.h"

int mcu_gpio_init(void) {
    RCC->AHB1ENR |= (1u << 0);
    GPIOA->MODER &= ~(3u << 10);
    GPIOA->MODER |=  (1u << 10);
    return 0;
}

int mcu_gpio_toggle(void) {
    GPIOA->ODR ^= (1u << 5);
    return 0;
}

int mcu_delay_ms(int ms) {
    while (ms-- > 0) {
        volatile uint32_t i = 2000;
        while (i--) { }
    }
    return 0;
}
