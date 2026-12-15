; ModuleID = 'aster'
source_filename = "aster"

declare void @aster_gpio_mode(i64, i64)
declare void @aster_gpio_write(i64, i64)
declare i64 @aster_gpio_read(i64)
declare void @aster_uart_init(i64)
declare void @aster_uart_write_byte(i64)
declare i64 @aster_adc_read(i64)
declare void @aster_rtos_init()
declare i64 @aster_millis()
declare i64 @print_int(i64)
declare i64 @print_str(i64)
declare i64 @print(i64)
declare i64 @print_float(double)
declare i64 @print_bool(i64)
declare i64 @strlen(i64)
declare i64 @aster_str_trim(i64)
declare i64 @aster_str_trim_start(i64)
declare i64 @aster_str_trim_end(i64)
declare i64 @aster_str_split(i64, i64)
declare i64 @aster_str_to_uppercase(i64)
declare i64 @aster_str_to_lowercase(i64)
declare i64 @aster_str_replace(i64, i64, i64)
declare i64 @aster_str_substring(i64, i64, i64)
declare i64 @aster_str_char_at(i64, i64)
declare i64 @aster_str_repeat(i64, i64)
declare i64 @aster_str_pad_left(i64, i64, i64)
declare i64 @aster_str_pad_right(i64, i64, i64)
declare i64 @aster_str_index_of(i64, i64)
declare i64 @aster_str_is_empty(i64)
declare i64 @aster_str_contains(i64, i64)
declare i64 @aster_str_starts_with(i64, i64)
declare i64 @aster_str_ends_with(i64, i64)
declare double @llvm.sqrt.f64(double)
declare double @llvm.pow.f64(double, double)
declare double @llvm.sin.f64(double)
declare double @llvm.cos.f64(double)
declare double @tan(double)
declare double @llvm.floor.f64(double)
declare double @llvm.ceil.f64(double)
declare double @llvm.round.f64(double)
declare double @llvm.fabs.f64(double)
declare double @llvm.minnum.f64(double, double)
declare double @llvm.maxnum.f64(double, double)
define i32 @main() {
entry:
  %t0 = call i64 @aster_gpio_mode(i64 5, i64 1)
  %t1 = call i64 @aster_uart_init(i64 9600)
  %t2 = call i64 @aster_rtos_init()
  %t_led_ptr = alloca i64
  store i64 0, i64* %t_led_ptr
  %t_uart_ptr = alloca i64
  store i64 0, i64* %t_uart_ptr
  br label %L0
L0:
  br i1 1, label %L1, label %L2
L1:
  %t3 = call i64 @aster_millis()
  %now = add i64 0, %t3
  %t4 = load i64, i64* %t_led_ptr
  %t5 = sub i64 %now, %t4
  %t6 = icmp sge i64 %t5, 500
  br i1 %t6, label %L3, label %L5
L3:
  store i64 %now, i64* %t_led_ptr
  %t7 = call i64 @aster_gpio_read(i64 5)
  %t8 = xor i64 %t7, -1
  %t9 = call i64 @aster_gpio_write(i64 5, i64 %t8)
  br label %L5
L5:
  br label %L0
L2:
  ret i32 0
}

