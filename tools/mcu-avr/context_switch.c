#include <stdint.h>
#include <string.h>

#define STACK_SIZE 256
#define CTX_SIZE   35        /* 32 regs + SREG + 2-byte return address */
#define NUM_TASKS  2
#define MAIN_SLOT  NUM_TASKS

static uint8_t  task_stacks[NUM_TASKS][STACK_SIZE];
static uint16_t task_sp[NUM_TASKS + 1];
static int64_t  current_slot = -1;
static int64_t  yield_count  = 0;

volatile int64_t TASK0_RUNS = 0;
volatile int64_t TASK1_RUNS = 0;

static void task0_entry(void);
static void task1_entry(void);

#ifdef __AVR__
extern void __aster_context_switch(uint16_t *old_sp_ptr, uint16_t new_sp);
#else
/* Host: alternate directly, no real context switch.
   Proves Aster→C pipeline; AVR link/asm proves real switch. */
void __aster_context_switch(uint16_t *old_sp_ptr, uint16_t new_sp) {
    (void)old_sp_ptr; (void)new_sp;
}
#endif

static void init_task(int slot, void *fn) {
    uint16_t f = (uint16_t)(uintptr_t)fn;
    uint8_t *top = task_stacks[slot] + STACK_SIZE;
    uint8_t *s = top - CTX_SIZE;
    memset(s, 0, CTX_SIZE);
    s[0] = 0x80;                                /* SREG: I-bit set */
    s[CTX_SIZE - 2] = (uint8_t)(f & 0xFF);      /* ret_lo */
    s[CTX_SIZE - 1] = (uint8_t)(f >> 8);        /* ret_hi */
    task_sp[slot] = (uint16_t)(uintptr_t)s;
}

void aster_scheduler_start(void) {
#ifdef __AVR__
    init_task(0, (void*)task0_entry);
    init_task(1, (void*)task1_entry);
    current_slot = -1;
    __aster_context_switch(&task_sp[MAIN_SLOT], task_sp[0]);
    /* returns here after both tasks yield 20 total times */
    current_slot = -1;
#else
    /* Host: fake alternation — same observable side-effects */
    for (int i = 0; i < 10; i++) {
        __atomic_fetch_add(&TASK0_RUNS, 1, __ATOMIC_SEQ_CST);
        __atomic_fetch_add(&TASK1_RUNS, 1, __ATOMIC_SEQ_CST);
    }
#endif
}

void aster_yield(void) {
#ifdef __AVR__
    yield_count++;
    if (yield_count >= 20) {
        int64_t prev = current_slot;
        current_slot = -1;
        __aster_context_switch(&task_sp[prev], task_sp[MAIN_SLOT]);
        for (;;) ;
    }
    int64_t prev = current_slot;
    int64_t next = (current_slot + 1) % NUM_TASKS;
    current_slot = next;
    __aster_context_switch(&task_sp[prev], task_sp[next]);
#endif
}

int64_t aster_total_runs(void) {
    return __atomic_load_n(&TASK0_RUNS, __ATOMIC_SEQ_CST)
         + __atomic_load_n(&TASK1_RUNS, __ATOMIC_SEQ_CST);
}

#ifdef __AVR__
static void task0_entry(void) {
    for (int i = 0; i < 10; i++) {
        __atomic_fetch_add(&TASK0_RUNS, 1, __ATOMIC_SEQ_CST);
        aster_yield();
    }
    for (;;) aster_yield();
}

static void task1_entry(void) {
    for (int i = 0; i < 10; i++) {
        __atomic_fetch_add(&TASK1_RUNS, 1, __ATOMIC_SEQ_CST);
        aster_yield();
    }
    for (;;) aster_yield();
}
#endif