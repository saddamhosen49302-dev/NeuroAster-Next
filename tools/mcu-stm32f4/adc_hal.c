#include "stm32f4.h"

#define RCC_APB2ENR (*(volatile uint32_t*)0x40023844UL)

int hal_adc_init(int channel) {
    RCC_APB2ENR |= (1u << 8);
    ADC1->CR1 = 0;
    ADC1->CR2 = 0;
    ADC1->SMPR2 = (7u << (channel * 3));
    ADC1->SQR1 = 0;
    ADC1->SQR3 = (uint32_t)channel;
    ADC1->CR2 |= (1u << 0);
    return 0;
}

int hal_adc_read(void) {
    ADC1->CR2 |= (1u << 30);
    while (!(ADC1->SR & (1u << 1))) { }
    return (int)(ADC1->DR & 0xFFFu);
}