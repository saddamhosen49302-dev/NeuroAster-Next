/* Auto-generated JNI wrapper for Aster source: C:\Users\hp\NeuroAster-Next\blink.ast */
#include <jni.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <math.h>

// Forward declare Aster functions
void aster_gpio_mode(int64_t, int64_t);
void aster_gpio_write(int64_t, bool);
bool aster_gpio_read(int64_t);
void aster_uart_init(int64_t);
void aster_uart_write_byte(int64_t);
int64_t aster_adc_read(int64_t);
void aster_rtos_init();
int64_t aster_millis();


JNIEXPORT void JNICALL Java_com_example_asterdemo_NativeBridge_aster_gpio_mode
    (JNIEnv* env, jclass clazz, jlong arg0, jlong arg1)
{
    (void)env; (void)clazz;
    aster_gpio_mode((i)arg0, (i)arg1);
}

JNIEXPORT void JNICALL Java_com_example_asterdemo_NativeBridge_aster_gpio_write
    (JNIEnv* env, jclass clazz, jlong arg0, jlong arg1)
{
    (void)env; (void)clazz;
    aster_gpio_write((i)arg0, (b)arg1);
}

JNIEXPORT jboolean JNICALL Java_com_example_asterdemo_NativeBridge_aster_gpio_read
    (JNIEnv* env, jclass clazz, jlong arg0)
{
    (void)env; (void)clazz;
    return (jboolean)aster_gpio_read((i)arg0);
}

JNIEXPORT void JNICALL Java_com_example_asterdemo_NativeBridge_aster_uart_init
    (JNIEnv* env, jclass clazz, jlong arg0)
{
    (void)env; (void)clazz;
    aster_uart_init((i)arg0);
}

JNIEXPORT void JNICALL Java_com_example_asterdemo_NativeBridge_aster_uart_write_byte
    (JNIEnv* env, jclass clazz, jlong arg0)
{
    (void)env; (void)clazz;
    aster_uart_write_byte((i)arg0);
}

JNIEXPORT jlong JNICALL Java_com_example_asterdemo_NativeBridge_aster_adc_read
    (JNIEnv* env, jclass clazz, jlong arg0)
{
    (void)env; (void)clazz;
    return (jlong)aster_adc_read((i)arg0);
}

JNIEXPORT void JNICALL Java_com_example_asterdemo_NativeBridge_aster_rtos_init
    (JNIEnv* env, jclass clazz)
{
    (void)env; (void)clazz;
    aster_rtos_init();
}

JNIEXPORT jlong JNICALL Java_com_example_asterdemo_NativeBridge_aster_millis
    (JNIEnv* env, jclass clazz)
{
    (void)env; (void)clazz;
    return (jlong)aster_millis();
}

