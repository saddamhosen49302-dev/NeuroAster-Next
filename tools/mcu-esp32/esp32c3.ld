MEMORY
{
    FLASH (rx) : ORIGIN = 0x42000000, LENGTH = 4096K
    SRAM  (rwx): ORIGIN = 0x3FC80000, LENGTH = 384K
}

__StackTop = ORIGIN(SRAM) + LENGTH(SRAM);

SECTIONS
{
    .text :
    {
        KEEP(*(.init))
        *(.text*)
        *(.rodata*)
    } > FLASH

    .data :
    {
        __data_start__ = .;
        *(.data*)
        __data_end__ = .;
    } > SRAM AT > FLASH

    __data_load__ = LOADADDR(.data);

    .bss :
    {
        __bss_start__ = .;
        *(.bss*)
        *(COMMON)
        __bss_end__ = .;
    } > SRAM

    /DISCARD/ :
    {
        *(.eh_frame*)
        *(.comment*)
    }
}