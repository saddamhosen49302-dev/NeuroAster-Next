#ifndef ASTER_FFI_SMOKE_H
#define ASTER_FFI_SMOKE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct AsterHandle AsterHandle;

typedef enum AsterStatus {
    ASTER_OK = 0,
    ASTER_ERR_NULL = 1,
    ASTER_ERR_PANIC = 2
} AsterStatus;

AsterStatus aster_handle_new(uint32_t seed, AsterHandle** out_handle);
AsterStatus aster_handle_add(AsterHandle* handle, uint32_t delta, uint32_t* out_value);
AsterStatus aster_handle_panic_guard(AsterHandle* handle);
void aster_handle_free(AsterHandle* handle);

#ifdef __cplusplus
}
#endif

#endif