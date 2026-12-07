MEMORY
{
    FLASH (rx) : ORIGIN = 0x9D000000, LENGTH = 128K
    SRAM  (rwx): ORIGIN = 0xA0000000, LENGTH = 32K
}
ENTRY(main)
SECTIONS
{
    .text : { *(.text*) *(.rodata*) } > FLASH
    .data : { *(.data*) } > SRAM AT > FLASH
    .bss  : { *(.bss*) *(COMMON) } > SRAM
}