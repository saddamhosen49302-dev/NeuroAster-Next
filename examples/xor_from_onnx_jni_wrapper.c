/* Auto-generated JNI wrapper for Aster source: C:\Users\hp\NeuroAster-Next\examples\xor_from_onnx.ast */
#include <jni.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <math.h>

// Forward declare Aster functions
double sigmoid(double x);
double forward(double x0, double x1);


JNIEXPORT jdouble JNICALL Java_com_example_asterdemo_NativeBridge_sigmoid
    (JNIEnv* env, jclass clazz, jdouble x)
{
    (void)env; (void)clazz;
    return (jdouble)sigmoid((double)x);
}

JNIEXPORT jdouble JNICALL Java_com_example_asterdemo_NativeBridge_forward
    (JNIEnv* env, jclass clazz, jdouble x0, jdouble x1)
{
    (void)env; (void)clazz;
    return (jdouble)forward((double)x0, (double)x1);
}

