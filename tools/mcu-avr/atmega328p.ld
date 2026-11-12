ENTRY(__start)

MEMORY
{
    FLASH (rx)  : ORIGIN = 0x0000, LENGTH = 32K
    RAM   (rwx) : ORIGIN = 0x800100, LENGTH = 2K
}

SECTIONS
{
    .text : {
        KEEP(*(.vectors))
        *(.text*)
        *(.rodata*)
        . = ALIGN(2);
        _etext = .;
    } > FLASH

    .data : {
        _sdata = .;
        *(.data*)
        . = ALIGN(2);
        _edata = .;
    } > RAM AT > FLASH

    .bss : {
        _sbss = .;
        *(.bss*)
        *(COMMON)
        . = ALIGN(2);
        _ebss = .;
    } > RAM
}