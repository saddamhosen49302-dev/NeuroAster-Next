#include <stdint.h>
#include <stdio.h>

void aster_uart_write_byte(uint8_t byte) {
    printf("[UART TX] 0x%02X (%u)\n", byte, byte);
    fflush(stdout);
}
