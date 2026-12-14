#ifndef ASTER_STB_SPRINTF_H
#define ASTER_STB_SPRINTF_H
#include <stdio.h>
static inline int ast_snprintf_int(char *buf, size_t n, int val) {
    return snprintf(buf, n, "%d", val);
}
#endif