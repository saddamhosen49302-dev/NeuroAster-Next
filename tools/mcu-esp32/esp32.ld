/* NeuroAster ESP32 / ESP32-S3 Xtensa Bare-Metal Linker Script */
ENTRY(app_main)

MEMORY
{
  iram0_0_seg (RX) : org = 0x40080000, len = 0x40000
  dram0_0_seg (RW) : org = 0x3FFB0000, len = 0x50000
}

SECTIONS
{
  .text : ALIGN(4)
  {
    _text_start = ABSOLUTE(.);
    *(.literal .text .literal.* .text.*)
    _text_end = ABSOLUTE(.);
  } > iram0_0_seg

  .rodata : ALIGN(4)
  {
    _rodata_start = ABSOLUTE(.);
    *(.rodata .rodata.*)
    _rodata_end = ABSOLUTE(.);
  } > dram0_0_seg

  .data : ALIGN(4)
  {
    _data_start = ABSOLUTE(.);
    *(.data .data.*)
    _data_end = ABSOLUTE(.);
  } > dram0_0_seg

  .bss (NOLOAD) : ALIGN(4)
  {
    _bss_start = ABSOLUTE(.);
    *(.bss .bss.* COMMON)
    _bss_end = ABSOLUTE(.);
  } > dram0_0_seg
}
