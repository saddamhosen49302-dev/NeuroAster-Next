#include "esp32_hal.h"

void esp32_gpio_init_out(uint32_t pin) {
    if (pin < 32u) {
        ESP_GPIO_ENABLE_W1TS = (1u << pin);
    }
}

void esp32_gpio_write(uint32_t pin, uint32_t val) {
    if (pin < 32u) {
        if (val) ESP_GPIO_OUT_W1TS = (1u << pin);
        else     ESP_GPIO_OUT_W1TC = (1u << pin);
    }
}