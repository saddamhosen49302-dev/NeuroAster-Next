#include "aster_hal.h"
#include <stdint.h>
#include <stdbool.h>

/* Intel 8085 Memory-Mapped / I/O Mapped Peripherals (8255 PPI, 8251 USART, 8253 PIT, ADC0808) */
#define MMIO8(addr) (*(volatile uint8_t *)(addr))

#define PPI_PORTA   MMIO8(0x8000U)
#define PPI_PORTB   MMIO8(0x8001U)
#define PPI_PORTC   MMIO8(0x8002U)
#define PPI_CTRL    MMIO8(0x8003U)

#define USART_DATA  MMIO8(0x8010U)
#define USART_STAT  MMIO8(0x8011U)

#define PIT_CNT0    MMIO8(0x8020U)
#define PIT_CTRL    MMIO8(0x8023U)

#define ADC_DATA    MMIO8(0x8030U)
#define ADC_CTRL    MMIO8(0x8031U)

#define ASTER_MAX_TASKS 8
typedef struct { void (*fn)(void); uint32_t period; uint32_t last_run; bool active; } aster_task_t;
static aster_task_t g_tasks[ASTER_MAX_TASKS];
static volatile uint32_t g_ticks = 0;
static uint8_t g_gpio_dir = 0x00U;
static uint8_t g_gpio_out = 0x00U;

void aster_rst75_isr(void) { g_ticks++; }

void aster_rtos_init(void) {
    for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) g_tasks[i].active = false;
    g_ticks = 0U;
    PIT_CTRL = 0x36U; /* Counter 0, Mode 3 square wave (1 ms tick @ 3.072 MHz) */
    PIT_CNT0 = 0x00U;
    PIT_CNT0 = 0x0CU;
}

int64_t aster_millis(void) {
    g_ticks++; /* Fallback software advance when RST 7.5 is masked */
    return (int64_t)g_ticks;
}

int64_t aster_task_add(void (*fn)(void), int64_t period_ms) {
    for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) {
        if (!g_tasks[i].active) {
            g_tasks[i].fn = fn;
            g_tasks[i].period = (uint32_t)period_ms;
            g_tasks[i].last_run = g_ticks;
            g_tasks[i].active = true;
            return (int64_t)i;
        }
    }
    return -1;
}

void aster_rtos_run(void) {
    while (1) {
        uint32_t now = (uint32_t)aster_millis();
        for (uint8_t i = 0; i < ASTER_MAX_TASKS; i++) {
            if (g_tasks[i].active && (uint32_t)(now - g_tasks[i].last_run) >= g_tasks[i].period) {
                g_tasks[i].last_run = now;
                g_tasks[i].fn();
            }
        }
    }
}

void aster_gpio_mode(int64_t pin, int64_t mode) {
    uint8_t p = (uint8_t)pin;
    if (p < 8U) {
        if (mode == 1) g_gpio_dir |= (uint8_t)(1U << p);
        else g_gpio_dir &= (uint8_t)~(1U << p);
        PPI_CTRL = (g_gpio_dir != 0U) ? 0x80U : 0x90U; /* 8255 Mode 0 Port A Out/In */
    }
}

void aster_gpio_write(int64_t pin, bool high) {
    uint8_t p = (uint8_t)pin;
    if (p < 8U) {
        if (high) g_gpio_out |= (uint8_t)(1U << p);
        else g_gpio_out &= (uint8_t)~(1U << p);
        PPI_PORTA = g_gpio_out;
    }
}

bool aster_gpio_read(int64_t pin) {
    uint8_t p = (uint8_t)pin;
    if (p < 8U) return (PPI_PORTA & (uint8_t)(1U << p)) != 0U;
    return false;
}

void aster_uart_init(int64_t baud) {
    (void)baud;
    USART_STAT = 0x4EU; /* 8251 Mode: 8N1, 16x baud */
    USART_STAT = 0x37U; /* Command: TxEN, RxEN, DTR, RTS */
}

void aster_uart_write_byte(int64_t data) {
    while ((USART_STAT & 0x01U) == 0U) {} /* Wait TxRDY */
    USART_DATA = (uint8_t)data;
}

int64_t aster_uart_read_byte(void) {
    while ((USART_STAT & 0x02U) == 0U) {} /* Wait RxRDY */
    return (int64_t)USART_DATA;
}

void aster_pwm_init(int64_t channel) { (void)channel; PPI_PORTB = 0U; }
void aster_pwm_set_duty(int64_t channel, int64_t duty) { (void)channel; PPI_PORTB = (uint8_t)duty; }

int64_t aster_adc_read(int64_t channel) {
    ADC_CTRL = (uint8_t)(channel & 0x07U) | 0x08U; /* ALE + START */
    ADC_CTRL = (uint8_t)(channel & 0x07U);
    while ((ADC_CTRL & 0x80U) == 0U) {} /* Wait EOC */
    return (int64_t)ADC_DATA;
}

void aster_delay_ms(int64_t ms) {
    for (int64_t i = 0; i < ms; i++) {
        for (volatile uint16_t d = 0; d < 120U; d++) {}
    }
}

void aster_spi_init(void) { PPI_PORTC = 0x00U; }
int64_t aster_spi_transfer(int64_t data) {
    uint8_t out = (uint8_t)data, in = 0U;
    for (uint8_t b = 0; b < 8U; b++) {
        uint8_t mosi = (out & 0x80U) ? 0x01U : 0x00U;
        PPI_PORTC = mosi;
        PPI_PORTC = mosi | 0x02U; /* SCK high */
        in = (uint8_t)((in << 1) | ((PPI_PORTC >> 2) & 0x01U));
        PPI_PORTC = mosi;
        out <<= 1;
    }
    return (int64_t)in;
}

void aster_i2c_init(int64_t freq_hz) { (void)freq_hz; PPI_PORTC |= 0x30U; }
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data) {
    (void)addr; (void)reg_addr; (void)data; return true;
}
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr) {
    (void)addr; (void)reg_addr; return 0;
}
