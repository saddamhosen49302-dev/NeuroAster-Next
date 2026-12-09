#ifndef ASTER_HAL_H
#define ASTER_HAL_H
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
typedef struct { int _unused; } FILE;
#define SEEK_END 2
#define EOF (-1)
static inline FILE* fopen(const char* p, const char* m) { (void)p; (void)m; return (FILE*)0; }
static inline int fclose(FILE* f) { (void)f; return 0; }
static inline int fseek(FILE* f, long o, int w) { (void)f; (void)o; (void)w; return 0; }
static inline long ftell(FILE* f) { (void)f; return 0; }
static inline void rewind(FILE* f) { (void)f; }
static inline size_t fread(void* p, size_t s, size_t n, FILE* f) { (void)p; (void)s; (void)n; (void)f; return 0; }
static inline void* malloc(size_t s) { (void)s; return (void*)0; }
static inline void* calloc(size_t n, size_t s) { (void)n; (void)s; return (void*)0; }
static inline void free(void* p) { (void)p; }
static inline void* memcpy(void* d, const void* s, size_t n) { uint8_t* dp = (uint8_t*)d; const uint8_t* sp = (const uint8_t*)s; while (n--) *dp++ = *sp++; return d; }
static inline void* memset(void* d, int c, size_t n) { uint8_t* dp = (uint8_t*)d; while (n--) *dp++ = (uint8_t)c; return d; }
static inline int strcmp(const char* a, const char* b) { while (*a && (*a == *b)) { a++; b++; } return *(const unsigned char*)a - *(const unsigned char*)b; }
static inline float expf(float x) { return 1.0f + x; }
static inline float tanhf(float x) { return x; }
static inline float sqrtf(float x) { return x; }
void aster_gpio_mode(int64_t pin, int64_t mode);
void aster_gpio_write(int64_t pin, bool high);
bool aster_gpio_read(int64_t pin);
void aster_uart_init(int64_t baud);
void aster_uart_write_byte(int64_t data);
int64_t aster_uart_read_byte(void);
void aster_pwm_init(int64_t channel);
void aster_pwm_set_duty(int64_t channel, int64_t duty);
int64_t aster_adc_read(int64_t channel);
void aster_delay_ms(int64_t ms);
void aster_spi_init(void);
int64_t aster_spi_transfer(int64_t data);
void aster_i2c_init(int64_t freq_hz);
bool aster_i2c_write_reg(int64_t addr, int64_t reg_addr, int64_t data);
int64_t aster_i2c_read_reg(int64_t addr, int64_t reg_addr);
void aster_rtos_init(void);
int64_t aster_millis(void);
int64_t aster_task_add(void (*fn)(void), int64_t period_ms);
void aster_rtos_run(void);
#endif
