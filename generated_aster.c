#include "aster_hal.h"
#include <util/delay.h>
int main(void) { aster_gpio_mode(5, ASTER_PIN_OUTPUT); aster_uart_init(9600); while (1) { aster_gpio_write(5, true); aster_uart_write_byte(65); _delay_ms(500); aster_gpio_write(5, false); _delay_ms(500); } return 0; }
