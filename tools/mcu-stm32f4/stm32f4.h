#ifndef STM32F4_H
#define STM32F4_H
#include <stdint.h>

typedef struct {
    volatile uint32_t MODER, OTYPER, OSPEEDR, PUPDR, IDR, ODR;
} GPIO_TypeDef;

typedef struct {
    volatile uint32_t CR, PLLCFGR, CFGR, CIR, AHB1RSTR, AHB2RSTR, AHB3RSTR;
    uint32_t _r0;
    volatile uint32_t APB1RSTR, APB2RSTR;
    uint32_t _r1[2];
    volatile uint32_t AHB1ENR;
    volatile uint32_t AHB2ENR, AHB3ENR;
    uint32_t _r2;
    volatile uint32_t APB1ENR, APB2ENR;
} RCC_TypeDef;

typedef struct {
    volatile uint32_t SR, DR, BRR, CR1, CR2, CR3, GTPR;
} USART_TypeDef;

#define GPIOA ((GPIO_TypeDef*)0x40020000UL)
#define RCC   ((RCC_TypeDef*)0x40023800UL)
#endif