#include <stdint.h>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

int64_t aster_time_now_ms(void) {
    return (int64_t)GetTickCount64();
}

void aster_time_sleep_ms(int64_t ms) {
    if (ms > 0) {
        Sleep((DWORD)ms);
    }
}
#else
#include <time.h>
#include <unistd.h>

int64_t aster_time_now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000 + (int64_t)(ts.tv_nsec / 1000000);
}

void aster_time_sleep_ms(int64_t ms) {
    if (ms > 0) {
        usleep((useconds_t)(ms * 1000));
    }
}
#endif