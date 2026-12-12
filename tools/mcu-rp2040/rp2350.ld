MEMORY
{
    BOOT2 (rx) : ORIGIN = 0x10000000, LENGTH = 0x100
    FLASH (rx) : ORIGIN = 0x10000100, LENGTH = 2048K - 0x100
    RAM   (rwx): ORIGIN = 0x20000000, LENGTH = 264K
}

__StackTop = ORIGIN(RAM) + LENGTH(RAM);

SECTIONS
{
    .boot2 :
    {
        KEEP(*(.boot2))
    } > BOOT2

    .text :
    {
        KEEP(*(.vectors))
        *(.text*)
        *(.rodata*)
        KEEP(*(.init))
        KEEP(*(.fini))
    } > FLASH

    .data :
    {
        __data_start__ = .;
        *(.data*)
        __data_end__ = .;
    } > RAM AT > FLASH

    __data_load__ = LOADADDR(.data);

    .bss :
    {
        __bss_start__ = .;
        *(.bss*)
        *(COMMON)
        __bss_end__ = .;
    } > RAM

    /DISCARD/ :
    {
        *(.ARM.exidx*)
        *(.ARM.extab*)
    }
}