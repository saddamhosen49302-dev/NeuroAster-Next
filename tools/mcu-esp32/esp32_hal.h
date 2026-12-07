#ifndef ASTER_ESP32_HAL_H
#define ASTER_ESP32_HAL_H

#include <stdint.h>

/* ESP32 / ESP32-C3 / ESP32-S3 Direct GPIO Register Base */
#if defined(__riscv)
  #define ESP_GPIO_OUT_W1TS (*(volatile uint32_t *)0x60004008u)
  #define ESP_GPIO_OUT_W1TC (*(volatile uint32_t *)0x6000400Cu)
  #define ESP_GPIO_ENABLE_W1TS (*(volatile uint32_t *)0x60004024u)
#else
  #define ESP_GPIO_OUT_W1TS (*(volatile uint32_t *)0x3FF44008u)
  #define ESP_GPIO_OUT_W1TC (*(volatile uint32_t *)0x3FF4400Cu)
  #define ESP_GPIO_ENABLE_W1TS (*(volatile uint32_t *)0x3FF44024u)
#endif

void esp32_gpio_init_out(uint32_t pin);
void esp32_gpio_write(uint32_t pin, uint32_t val);

#endif /* ASTER_ESP32_HAL_H */