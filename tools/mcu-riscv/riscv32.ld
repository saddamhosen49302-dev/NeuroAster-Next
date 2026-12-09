ENTRY(_start)
MEMORY { ROM (rx) : ORIGIN = 0x00000000, LENGTH = 64K  RAM (rwx) : ORIGIN = 0x80000000, LENGTH = 32K }
SECTIONS {
  .text : { *(.text.init) *(.text*) *(.rodata*) } > ROM
  .data : { *(.data*) } > RAM AT > ROM
  .bss (NOLOAD) : { _bss_start = .; *(.bss*) *(COMMON) _bss_end = .; } > RAM
  _stack_top = ORIGIN(RAM) + LENGTH(RAM);
}
