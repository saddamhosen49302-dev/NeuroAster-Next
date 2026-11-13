#include <stdint.h>
#include <string.h>

#define STACK_SIZE 256
#define NUM_TASKS  2
#define MAIN_SLOT  NUM_TASKS
#define EXIT_TICKS 20

static uint8_t  task_stacks[NUM_TASKS][STACK_SIZE];
static uint16_t task_sp[NUM_TASKS + 1];
static int64_t  current_slot = -1;
static int64_t  tick_count   = 0;
static volatile int64_t task_runs[NUM_TASKS];

void aster_preempt(void);
static void task0_entry(void);
static void task1_entry(void);

#ifdef __AVR__
extern void __aster_ctx_swap_isr(uint16_t *old_sp_ptr, uint16_t new_sp);
#else
static void __aster_ctx_swap_isr(uint16_t *a, uint16_t b) { (void)a; (void)b; }
#endif

/* Seed task stack: top 2 bytes = entry address.
   First `ret` from ctx_swap_isr pops this → jumps to entry.
   After task is preempted once, task_sp[] points into its ISR frame
   (aster_preempt return addr); subsequent resumes unwind normally. */
static void init_task(int slot, void *fn) {
    uint16_t f = (uint16_t)(uintptr_t)fn;
    uint8_t *top = task_stacks[slot] + STACK_SIZE;
    uint8_t *sp = top - 2;
    sp[0] = (uint8_t)(f & 0xFF);
    sp[1] = (uint8_t)(f >> 8);
    task_sp[slot] = (uint16_t)(uintptr_t)sp;
}

#ifdef __AVR__
static void timer1_start(void) {
    /* Timer1 normal mode, prescaler 1 (~4.096 ms overflow @ 16 MHz). */
    *(volatile uint8_t *)0x80 = 0;   /* TCCR1A */
    *(volatile uint8_t *)0x81 = 1;   /* TCCR1B: CS10 */
    *(volatile uint8_t *)0x6E = 1;   /* TIMSK1: TOIE1 */
}
#endif

void aster_scheduler_start(void) {
    task_runs[0] = 0;
    task_runs[1] = 0;
    tick_count = 0;
    current_slot = 0;

#ifdef __AVR__
    init_task(0, (void *)task0_entry);
    init_task(1, (void *)task1_entry);
    __asm__ __volatile__("cli" ::: "memory");
    timer1_start();
    __aster_ctx_swap_isr((uint16_t *)&task_sp[MAIN_SLOT], task_sp[0]);
    /* Reached when tick_count >= EXIT_TICKS — tasks already switched
       back via aster_preempt's return-to-main path. */
    current_slot = -1;
    __asm__ __volatile__("sei" ::: "memory");
#else
    /* Host: exercise aster_preempt's logic (ctx_swap is a no-op). */
    for (int i = 0; i < EXIT_TICKS; i++) aster_preempt();
    current_slot = -1;
#endif
}

void aster_preempt(void) {
#ifdef __AVR__
    int64_t prev = current_slot;
    if (prev < 0) return;
    __atomic_fetch_add(&task_runs[prev], 1, __ATOMIC_SEQ_CST);
    tick_count++;
    if (tick_count >= EXIT_TICKS) {
        current_slot = -1;
        __aster_ctx_swap_isr((uint16_t *)&task_sp[prev], task_sp[MAIN_SLOT]);
        return;
    }
    int64_t next = (prev + 1) % NUM_TASKS;
    current_slot = next;
    __aster_ctx_swap_isr((uint16_t *)&task_sp[prev], task_sp[next]);
#else
    /* Host simulation of aster_preempt */
    int64_t prev = current_slot;
    if (prev < 0) return;
    task_runs[prev] += 1;
    tick_count++;
    if (tick_count >= EXIT_TICKS) {
        current_slot = -1;
        return;
    }
    current_slot = (prev + 1) % NUM_TASKS;
#endif
}

int64_t aster_total_runs(void) {
    return __atomic_load_n(&task_runs[0], __ATOMIC_SEQ_CST)
         + __atomic_load_n(&task_runs[1], __ATOMIC_SEQ_CST);
}

#ifdef __AVR__
static void task0_entry(void) {
    __asm__ __volatile__("sei" ::: "memory");
    for (;;) { __asm__ __volatile__("nop"); }
}
static void task1_entry(void) {
    __asm__ __volatile__("sei" ::: "memory");
    for (;;) { __asm__ __volatile__("nop"); }
}
#endif
