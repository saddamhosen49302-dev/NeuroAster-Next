#ifndef ASTER_ESP32P4_ESP_DSP_FFT_H
#define ASTER_ESP32P4_ESP_DSP_FFT_H

#include <stdint.h>

#define ESP_esp32p4_esp_dsp_fft_BASE_ADDR   (0x50000000UL + 0x3200)
#define ESP_esp32p4_esp_dsp_fft_CPU_MHZ     400

typedef struct {
    volatile uint32_t ctrl_reg;
    volatile uint32_t status_reg;
    volatile uint32_t clk_conf;
    volatile uint32_t int_ena;
} esp_esp32p4_esp_dsp_fft_regs_t;

static inline uint32_t esp_esp32p4_esp_dsp_fft_status(const esp_esp32p4_esp_dsp_fft_regs_t *r) {
    return r ? r->status_reg : 0u;
}

#endif /* ASTER_ESP32P4_ESP_DSP_FFT_H */