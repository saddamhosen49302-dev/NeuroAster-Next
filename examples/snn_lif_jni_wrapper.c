/* Auto-generated JNI wrapper for Aster source: C:\Users\hp\NeuroAster-Next\examples\snn_lif.ast */
#include <jni.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <math.h>

// Forward declare Aster functions
double input_0(int64_t t);
double input_1(int64_t t);
double input_2(int64_t t);


JNIEXPORT jdouble JNICALL Java_com_example_asterdemo_NativeBridge_input_0
    (JNIEnv* env, jclass clazz, jlong t)
{
    (void)env; (void)clazz;
    return (jdouble)input_0((int64_t)t);
}

JNIEXPORT jdouble JNICALL Java_com_example_asterdemo_NativeBridge_input_1
    (JNIEnv* env, jclass clazz, jlong t)
{
    (void)env; (void)clazz;
    return (jdouble)input_1((int64_t)t);
}

JNIEXPORT jdouble JNICALL Java_com_example_asterdemo_NativeBridge_input_2
    (JNIEnv* env, jclass clazz, jlong t)
{
    (void)env; (void)clazz;
    return (jdouble)input_2((int64_t)t);
}

