#include <stdint.h>
#include <stdlib.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

typedef struct {
    CRITICAL_SECTION cs;
} AsterMutexObj;

typedef struct {
    volatile LONG64 val;
} AsterAtomicObj;

int64_t aster_mutex_new(void) {
    AsterMutexObj* m = (AsterMutexObj*)malloc(sizeof(AsterMutexObj));
    if (!m) return 0;
    InitializeCriticalSection(&m->cs);
    return (int64_t)(intptr_t)m;
}

int64_t aster_mutex_lock(int64_t handle) {
    if (handle == 0) return -1;
    AsterMutexObj* m = (AsterMutexObj*)(intptr_t)handle;
    EnterCriticalSection(&m->cs);
    return 0;
}

int64_t aster_mutex_unlock(int64_t handle) {
    if (handle == 0) return -1;
    AsterMutexObj* m = (AsterMutexObj*)(intptr_t)handle;
    LeaveCriticalSection(&m->cs);
    return 0;
}

void aster_mutex_destroy(int64_t handle) {
    if (handle == 0) return;
    AsterMutexObj* m = (AsterMutexObj*)(intptr_t)handle;
    DeleteCriticalSection(&m->cs);
    free(m);
}

int64_t aster_atomic_new(int64_t initial) {
    AsterAtomicObj* a = (AsterAtomicObj*)malloc(sizeof(AsterAtomicObj));
    if (!a) return 0;
    a->val = (LONG64)initial;
    return (int64_t)(intptr_t)a;
}

int64_t aster_atomic_load(int64_t handle) {
    if (handle == 0) return 0;
    AsterAtomicObj* a = (AsterAtomicObj*)(intptr_t)handle;
    return (int64_t)InterlockedCompareExchange64(&a->val, 0, 0);
}

void aster_atomic_store(int64_t handle, int64_t val) {
    if (handle == 0) return;
    AsterAtomicObj* a = (AsterAtomicObj*)(intptr_t)handle;
    InterlockedExchange64(&a->val, (LONG64)val);
}

int64_t aster_atomic_add(int64_t handle, int64_t delta) {
    if (handle == 0) return 0;
    AsterAtomicObj* a = (AsterAtomicObj*)(intptr_t)handle;
    return (int64_t)InterlockedExchangeAdd64(&a->val, (LONG64)delta);
}

void aster_atomic_destroy(int64_t handle) {
    if (handle == 0) return;
    free((void*)(intptr_t)handle);
}

void aster_thread_yield(void) {
    SwitchToThread();
}

int64_t aster_thread_hardware_concurrency(void) {
    SYSTEM_INFO sysinfo;
    GetSystemInfo(&sysinfo);
    return (sysinfo.dwNumberOfProcessors > 0) ? (int64_t)sysinfo.dwNumberOfProcessors : 1;
}

#else
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <unistd.h>

typedef struct {
    pthread_mutex_t mtx;
} AsterMutexObj;

typedef struct {
    _Atomic int64_t val;
} AsterAtomicObj;

int64_t aster_mutex_new(void) {
    AsterMutexObj* m = (AsterMutexObj*)malloc(sizeof(AsterMutexObj));
    if (!m) return 0;
    if (pthread_mutex_init(&m->mtx, NULL) != 0) {
        free(m);
        return 0;
    }
    return (int64_t)(intptr_t)m;
}

int64_t aster_mutex_lock(int64_t handle) {
    if (handle == 0) return -1;
    AsterMutexObj* m = (AsterMutexObj*)(intptr_t)handle;
    return (pthread_mutex_lock(&m->mtx) == 0) ? 0 : -1;
}

int64_t aster_mutex_unlock(int64_t handle) {
    if (handle == 0) return -1;
    AsterMutexObj* m = (AsterMutexObj*)(intptr_t)handle;
    return (pthread_mutex_unlock(&m->mtx) == 0) ? 0 : -1;
}

void aster_mutex_destroy(int64_t handle) {
    if (handle == 0) return;
    AsterMutexObj* m = (AsterMutexObj*)(intptr_t)handle;
    pthread_mutex_destroy(&m->mtx);
    free(m);
}

int64_t aster_atomic_new(int64_t initial) {
    AsterAtomicObj* a = (AsterAtomicObj*)malloc(sizeof(AsterAtomicObj));
    if (!a) return 0;
    atomic_init(&a->val, initial);
    return (int64_t)(intptr_t)a;
}

int64_t aster_atomic_load(int64_t handle) {
    if (handle == 0) return 0;
    AsterAtomicObj* a = (AsterAtomicObj*)(intptr_t)handle;
    return atomic_load(&a->val);
}

void aster_atomic_store(int64_t handle, int64_t val) {
    if (handle == 0) return;
    AsterAtomicObj* a = (AsterAtomicObj*)(intptr_t)handle;
    atomic_store(&a->val, val);
}

int64_t aster_atomic_add(int64_t handle, int64_t delta) {
    if (handle == 0) return 0;
    AsterAtomicObj* a = (AsterAtomicObj*)(intptr_t)handle;
    return atomic_fetch_add(&a->val, delta);
}

void aster_atomic_destroy(int64_t handle) {
    if (handle == 0) return;
    free((void*)(intptr_t)handle);
}

void aster_thread_yield(void) {
    sched_yield();
}

int64_t aster_thread_hardware_concurrency(void) {
    long n = sysconf(_SC_NPROCESSORS_ONLN);
    return (n > 0) ? (int64_t)n : 1;
}
#endif