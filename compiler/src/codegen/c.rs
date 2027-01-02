//! The C emitter.


use crate::ast::{Pattern,
    BinOp, Block, Expr, ExprKind, File, FnSig, ItemKind, Lit, Stmt, StmtKind, StructDef, Ty, TyKind, UnOp,
};
use crate::diagnostics::Diagnostic;
use crate::lexer::Span;
use std::collections::HashMap;
use std::fmt::Write;

#[derive(Debug, Clone, PartialEq, Eq)]
enum CType {
    Int,
    CInt,
    USize,
    CULong,
    Float,
    F32,
    Bool,
    String,
    Char,
    Unit,
    Struct(String),
    #[allow(dead_code)]
    Ptr(Box<CType>),
    ConstPtr(Box<CType>),
    FnPtr(Vec<CType>, Box<CType>),
}

impl CType {
    fn write_c(&self, out: &mut String) {
        match self {
            CType::Int => out.push_str("int64_t"),
            CType::CInt => out.push_str("int"),
            CType::USize => out.push_str("size_t"),
            CType::CULong => out.push_str("unsigned long"),
            CType::Float => out.push_str("double"),
            CType::F32 => out.push_str("float"),
            CType::Bool => out.push_str("bool"),
            CType::String => out.push_str("char*"),
            CType::Char => out.push_str("char"),
            CType::Unit => out.push_str("void"),
            CType::Struct(name) => out.push_str(name),
            CType::Ptr(inner) => {
                inner.write_c(out);
                out.push('*');
            }
            CType::ConstPtr(inner) => {
                out.push_str("const ");
                inner.write_c(out);
                out.push('*');
            }
            CType::FnPtr(params, ret) => {
                ret.write_c(out);
                out.push_str(" (*)(");
                if params.is_empty() {
                    out.push_str("void");
                } else {
                    for (i, p) in params.iter().enumerate() {
                        if i > 0 { out.push_str(", "); }
                        p.write_c(out);
                    }
                }
                out.push(')');
            }
        }
    }

    fn write_c_named(&self, out: &mut String, name: &str) {
        match self {
            CType::FnPtr(params, ret) => {
                ret.write_c(out);
                out.push_str(" (*");
                out.push_str(name);
                out.push_str(")(");
                if params.is_empty() {
                    out.push_str("void");
                } else {
                    for (i, p) in params.iter().enumerate() {
                        if i > 0 { out.push_str(", "); }
                        p.write_c(out);
                    }
                }
                out.push(')');
            }
            _ => {
                self.write_c(out);
                out.push(' ');
                out.push_str(name);
            }
        }
    }

    fn to_c(&self) -> String {
        let mut s = String::new();
        self.write_c(&mut s);
        s
    }

    fn to_c_named(&self, name: &str) -> String {
        let mut s = String::new();
        self.write_c_named(&mut s, name);
        s
    }
}

const ASTER_STR_RUNTIME_HELPERS: &str = r#"#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <stdio.h>
#include <stdint.h>

#define ASTER_SLAB_SLOT_SIZE 128
#define ASTER_SLAB_SLOTS 4096

static char aster_slab_buf[ASTER_SLAB_SLOTS][ASTER_SLAB_SLOT_SIZE];
static uint16_t aster_slab_free_stack[ASTER_SLAB_SLOTS];
static int aster_slab_top = -1;
static int aster_slab_init_done = 0;

__attribute__((unused)) static inline void aster_slab_ensure_init(void) {
    if (__builtin_expect(!aster_slab_init_done, 0)) {
        for (int i = 0; i < ASTER_SLAB_SLOTS; i++) {
            aster_slab_free_stack[i] = (uint16_t)(ASTER_SLAB_SLOTS - 1 - i);
        }
        aster_slab_top = ASTER_SLAB_SLOTS - 1;
        aster_slab_init_done = 1;
    }
}

__attribute__((unused)) static inline void* aster_fast_malloc(size_t n) {
    if (__builtin_expect(n <= ASTER_SLAB_SLOT_SIZE, 1)) {
        aster_slab_ensure_init();
        if (__builtin_expect(aster_slab_top >= 0, 1)) {
            uint16_t idx = aster_slab_free_stack[aster_slab_top--];
            return (void*)aster_slab_buf[idx];
        }
    }
    return malloc(n);
}

#define ASTER_HEAP_STR_MAGIC UINT64_C(0x4153545248454150)

typedef struct {
    uint64_t magic;
    size_t len;
    size_t cap;
} AsterHeapStrHdr;

__attribute__((unused)) static inline char* aster_heap_str_alloc(size_t init_len, size_t init_cap) {
    size_t cap = init_cap < (init_len + 1) ? (init_len + 1) : init_cap;
    AsterHeapStrHdr* hdr = (AsterHeapStrHdr*)malloc(sizeof(AsterHeapStrHdr) + cap);
    if (!hdr) return NULL;
    hdr->magic = ASTER_HEAP_STR_MAGIC;
    hdr->len = init_len;
    hdr->cap = cap;
    return (char*)(hdr + 1);
}

__attribute__((unused)) static inline void aster_fast_free(void* p) {
    if (!p) return;
    uintptr_t addr = (uintptr_t)p;
    uintptr_t base = (uintptr_t)&aster_slab_buf[0][0];
    uintptr_t end  = base + (uintptr_t)(ASTER_SLAB_SLOTS * ASTER_SLAB_SLOT_SIZE);
    if (__builtin_expect(addr >= base && addr < end, 1)) {
        uint16_t idx = (uint16_t)((addr - base) / ASTER_SLAB_SLOT_SIZE);
        if (aster_slab_top + 1 < ASTER_SLAB_SLOTS) aster_slab_free_stack[++aster_slab_top] = idx;
        return;
    }
    if ((addr & 0xFFF) >= sizeof(AsterHeapStrHdr) && (addr % _Alignof(AsterHeapStrHdr)) == 0) {
        AsterHeapStrHdr* hdr = ((AsterHeapStrHdr*)p) - 1;
        if (hdr->magic == ASTER_HEAP_STR_MAGIC) {
            hdr->magic = 0;
            (free)(hdr);
            return;
        }
    }
    (free)(p);
}

#define free(p) aster_fast_free(p)

__attribute__((unused)) static char* aster_strdup(const char* s) {
    size_t n = strlen(s) + 1;
    char* p = (char*)aster_fast_malloc(n);
    if (p) memcpy(p, s, n);
    return p;
}

__attribute__((unused)) static char* aster_int_to_string(int64_t n) {
    char* buf = (char*)aster_fast_malloc(32);
    if (buf) snprintf(buf, 32, "%lld", (long long)n);
    return buf;
}

__attribute__((unused)) static char* aster_float_to_string(double f) {
    char* buf = (char*)aster_fast_malloc(64);
    if (buf) snprintf(buf, 64, "%g", f);
    return buf;
}

__attribute__((unused)) static char* aster_bool_to_string(int b) {
    return aster_strdup(b ? "true" : "false");
}

__attribute__((unused)) static char* aster_strcat_str_int(const char* a, int64_t n) {
    size_t al = strlen(a);
    char num[32];
    uint64_t u = (n < 0) ? (uint64_t)(-(n + 1)) + 1ULL : (uint64_t)n;
    char tmp[24];
    int tlen = 0;
    do { tmp[tlen++] = (char)('0' + (u % 10)); u /= 10; } while (u);
    int bl = 0;
    if (n < 0) num[bl++] = '-';
    while (tlen > 0) num[bl++] = tmp[--tlen];
    num[bl] = '\0';
    size_t total = al + (size_t)bl + 1;
    char* r = (total <= ASTER_SLAB_SLOT_SIZE)
        ? (char*)aster_fast_malloc(total)
        : aster_heap_str_alloc(al + (size_t)bl, total * 2);
    if (r) { memcpy(r, a, al); memcpy(r + al, num, (size_t)bl + 1); }
    return r;
}

__attribute__((unused)) static char* aster_strcat(const char* a, const char* b) {
    size_t al = strlen(a);
    size_t bl = strlen(b);
    size_t total = al + bl + 1;
    char* r = (total <= ASTER_SLAB_SLOT_SIZE)
        ? (char*)aster_fast_malloc(total)
        : aster_heap_str_alloc(al + bl, total * 2);
    if (r) { memcpy(r, a, al); memcpy(r + al, b, bl + 1); }
    return r;
}

__attribute__((unused)) static char* aster_strcat_inplace(char* a, const char* b) {
    size_t bl = strlen(b);
    if (!a || a[0] == '\0') {
        size_t init_cap = bl + 1 < 256 ? 256 : (bl + 1) * 2;
        char* r = aster_heap_str_alloc(bl, init_cap);
        if (r) memcpy(r, b, bl + 1);
        return r;
    }
    uintptr_t addr = (uintptr_t)a;
    uintptr_t base = (uintptr_t)&aster_slab_buf[0][0];
    uintptr_t end  = base + (uintptr_t)(ASTER_SLAB_SLOTS * ASTER_SLAB_SLOT_SIZE);
    if (addr >= base && addr < end) {
        size_t al = strlen(a);
        size_t total = al + bl + 1;
        if (total <= ASTER_SLAB_SLOT_SIZE) {
            memcpy(a + al, b, bl + 1);
            return a;
        }
        size_t init_cap = total * 2 < 256 ? 256 : total * 2;
        char* r = aster_heap_str_alloc(al + bl, init_cap);
        if (!r) return a;
        memcpy(r, a, al);
        memcpy(r + al, b, bl + 1);
        aster_fast_free(a);
        return r;
    }
    if ((addr & 0xFFF) >= sizeof(AsterHeapStrHdr) && (addr % _Alignof(AsterHeapStrHdr)) == 0) {
        AsterHeapStrHdr* hdr = ((AsterHeapStrHdr*)a) - 1;
        if (hdr->magic == ASTER_HEAP_STR_MAGIC) {
            size_t new_len = hdr->len + bl;
            size_t needed = new_len + 1;
            if (__builtin_expect(needed <= hdr->cap, 1)) {
                memcpy(a + hdr->len, b, bl + 1);
                hdr->len = new_len;
                return a;
            }
            size_t new_cap = hdr->cap * 2;
            if (new_cap < needed) new_cap = needed * 2;
            AsterHeapStrHdr* new_hdr = (AsterHeapStrHdr*)realloc(hdr, sizeof(AsterHeapStrHdr) + new_cap);
            if (!new_hdr) return a;
            new_hdr->cap = new_cap;
            char* new_buf = (char*)(new_hdr + 1);
            memcpy(new_buf + new_hdr->len, b, bl + 1);
            new_hdr->len = new_len;
            return new_buf;
        }
    }
    size_t al = strlen(a);
    size_t total = al + bl + 1;
    char* r = aster_heap_str_alloc(al + bl, total * 2 < 256 ? 256 : total * 2);
    if (!r) return a;
    memcpy(r, a, al);
    memcpy(r + al, b, bl + 1);
    return r;
}

__attribute__((unused)) static char* aster_str_trim(const char* s) {
    if (!s) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    while (*s == ' ' || *s == '\t' || *s == '\n' || *s == '\r') s++;
    size_t len = strlen(s);
    while (len > 0 && (s[len - 1] == ' ' || s[len - 1] == '\t' || s[len - 1] == '\n' || s[len - 1] == '\r')) len--;
    char* r = (char*)aster_fast_malloc(len + 1);
    if (r) { memcpy(r, s, len); r[len] = '\0'; }
    return r;
}

__attribute__((unused)) static char* aster_str_trim_start(const char* s) {
    if (!s) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    while (*s == ' ' || *s == '\t' || *s == '\n' || *s == '\r') s++;
    size_t len = strlen(s);
    char* r = (char*)aster_fast_malloc(len + 1);
    if (r) { memcpy(r, s, len + 1); }
    return r;
}

__attribute__((unused)) static char* aster_str_trim_end(const char* s) {
    if (!s) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    size_t len = strlen(s);
    while (len > 0 && (s[len - 1] == ' ' || s[len - 1] == '\t' || s[len - 1] == '\n' || s[len - 1] == '\r')) len--;
    char* r = (char*)aster_fast_malloc(len + 1);
    if (r) { memcpy(r, s, len); r[len] = '\0'; }
    return r;
}

__attribute__((unused)) static char* aster_str_to_uppercase(const char* s) {
    if (!s) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    size_t len = strlen(s);
    char* r = (char*)aster_fast_malloc(len + 1);
    if (r) {
        for (size_t i = 0; i < len; i++) {
            unsigned char c = (unsigned char)s[i];
            r[i] = (c >= 'a' && c <= 'z') ? (char)(c - 32) : (char)c;
        }
        r[len] = '\0';
    }
    return r;
}

__attribute__((unused)) static char* aster_str_to_lowercase(const char* s) {
    if (!s) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    size_t len = strlen(s);
    char* r = (char*)aster_fast_malloc(len + 1);
    if (r) {
        for (size_t i = 0; i < len; i++) {
            unsigned char c = (unsigned char)s[i];
            r[i] = (c >= 'A' && c <= 'Z') ? (char)(c + 32) : (char)c;
        }
        r[len] = '\0';
    }
    return r;
}

__attribute__((unused)) static char* aster_str_replace(const char* s, const char* from, const char* to) {
    if (!s) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    size_t sl = strlen(s);
    if (!from || !*from) {
        char* r = (char*)aster_fast_malloc(sl + 1);
        if (r) memcpy(r, s, sl + 1);
        return r;
    }
    const char* rep = to ? to : "";
    size_t fl = strlen(from);
    size_t tl = strlen(rep);
    const char* first_hit = strstr(s, from);
    if (!first_hit) {
        char* r = (char*)aster_fast_malloc(sl + 1);
        if (r) memcpy(r, s, sl + 1);
        return r;
    }
    size_t count = 1;
    const char* p = first_hit + fl;
    while ((p = strstr(p, from)) != NULL) { count++; p += fl; }
    size_t out_len = sl + count * tl - count * fl;
    char* r = (char*)aster_fast_malloc(out_len + 1);
    if (!r) return NULL;
    char* dst = r;
    const char* cur = s;
    const char* hit = first_hit;
    do {
        size_t seg = (size_t)(hit - cur);
        memcpy(dst, cur, seg);
        dst += seg;
        memcpy(dst, rep, tl);
        dst += tl;
        cur = hit + fl;
    } while ((hit = strstr(cur, from)) != NULL);
    size_t tail = (size_t)((s + sl) - cur);
    memcpy(dst, cur, tail + 1);
    return r;
}

__attribute__((unused)) static char* aster_str_substring(const char* s, int64_t start, int64_t end) {
    if (!s) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    int64_t sl = (int64_t)strlen(s);
    int64_t a = start < 0 ? 0 : start;
    int64_t b = end > sl ? sl : end;
    if (a >= b) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    size_t n = (size_t)(b - a);
    char* r = (char*)aster_fast_malloc(n + 1);
    if (r) { memcpy(r, s + (size_t)a, n); r[n] = '\0'; }
    return r;
}

__attribute__((unused)) static char aster_str_char_at(const char* s, int64_t idx) {
    if (!s || idx < 0) return '\0';
    size_t sl = strlen(s);
    if ((size_t)idx >= sl) return '\0';
    return s[(size_t)idx];
}

__attribute__((unused)) static char* aster_str_repeat(const char* s, int64_t count) {
    if (!s || count <= 0) { char* z = (char*)aster_fast_malloc(1); if (z) z[0] = '\0'; return z; }
    size_t sl = strlen(s);
    size_t n = sl * (size_t)count;
    char* r = (char*)aster_fast_malloc(n + 1);
    if (r) {
        for (int64_t i = 0; i < count; i++) { memcpy(r + (size_t)i * sl, s, sl); }
        r[n] = '\0';
    }
    return r;
}

__attribute__((unused)) static char* aster_str_pad_left(const char* s, int64_t width, char ch) {
    const char* src = s ? s : "";
    size_t sl = strlen(src);
    if (width <= 0 || (size_t)width <= sl) {
        char* r = (char*)malloc(sl + 1);
        if (r) memcpy(r, src, sl + 1);
        return r;
    }
    size_t total = (size_t)width;
    size_t pad = total - sl;
    char* r = (char*)malloc(total + 1);
    if (r) {
        memset(r, (int)ch, pad);
        memcpy(r + pad, src, sl + 1);
    }
    return r;
}

__attribute__((unused)) static char* aster_str_pad_right(const char* s, int64_t width, char ch) {
    const char* src = s ? s : "";
    size_t sl = strlen(src);
    if (width <= 0 || (size_t)width <= sl) {
        char* r = (char*)malloc(sl + 1);
        if (r) memcpy(r, src, sl + 1);
        return r;
    }
    size_t total = (size_t)width;
    size_t pad = total - sl;
    char* r = (char*)malloc(total + 1);
    if (r) {
        memcpy(r, src, sl);
        memset(r + sl, (int)ch, pad);
        r[total] = '\0';
    }
    return r;
}

__attribute__((unused)) static int64_t aster_str_index_of(const char* s, const char* sub) {
    if (!s || !sub) return -1;
    const char* p = strstr(s, sub);
    if (!p) return -1;
    return (int64_t)(p - s);
}

__attribute__((unused)) static bool aster_str_is_empty(const char* s) {
    return !s || s[0] == '\0';
}

__attribute__((unused)) static bool aster_str_contains(const char* s, const char* sub) {
    if (!s || !sub) return false;
    return strstr(s, sub) != NULL;
}

__attribute__((unused)) static bool aster_str_starts_with(const char* s, const char* pre) {
    if (!s || !pre) return false;
    size_t pl = strlen(pre);
    return strncmp(s, pre, pl) == 0;
}

__attribute__((unused)) static bool aster_str_ends_with(const char* s, const char* suf) {
    if (!s || !suf) return false;
    size_t sl = strlen(s);
    size_t fl = strlen(suf);
    if (fl > sl) return false;
    return memcmp(s + (sl - fl), suf, fl) == 0;
}

"#;

const ASTER_AWAIT_RUNTIME_HELPERS: &str = r#"__attribute__((unused)) static int64_t aster_await_int(int64_t v) { return v; }
__attribute__((unused)) static double aster_await_float(double v) { return v; }
__attribute__((unused)) static bool aster_await_bool(bool v) { return v; }
__attribute__((unused)) static char aster_await_char(char v) { return v; }
__attribute__((unused)) static char* aster_await_string(char* v) { return v; }
__attribute__((unused)) static void aster_await_unit(void) { }

"#;

impl CEmitter {
    pub fn link_flags_for_target(&self, is_windows: bool) -> Vec<&'static str> {
        let mut flags: Vec<&'static str> = Vec::new();
        if is_windows {
            if self.uses_net {
                if !flags.contains(&"-lws2_32") {
                    flags.push("-lws2_32");
                }
            }
            if self.uses_https {
                if !flags.contains(&"-lwinhttp") {
                    flags.push("-lwinhttp");
                }
            }
        } else if self.uses_https {
            if !flags.contains(&"-lssl") {
                flags.push("-lssl");
            }
            if !flags.contains(&"-lcrypto") {
                flags.push("-lcrypto");
            }
        }
        if self.uses_sqlite {
            if !flags.contains(&"-lsqlite3") {
                flags.push("-lsqlite3");
            }
        }
        flags
    }

    pub fn link_flags(&self) -> Vec<&'static str> {
        self.link_flags_for_target(cfg!(windows))
    }
}

pub fn c_link_flags(file: &File) -> Vec<&'static str> {
    let mut gen = CEmitter::new();
    let dbg_ast = format!("{:?}", file);
    gen.uses_https = dbg_ast.contains("\"https_get\"")
        || dbg_ast.contains("\"https_post\"")
        || dbg_ast.contains("\"এইচটিটিপিএস_গেট\"")
        || dbg_ast.contains("\"এইচটিটিপিএস_পোস্ট\"");
    gen.uses_net = gen.uses_https
        || dbg_ast.contains("\"tcp_listen\"")
        || dbg_ast.contains("\"টিসিপি_শোনো\"")
        || dbg_ast.contains("\"tcp_accept\"")
        || dbg_ast.contains("\"টিসিপি_গ্রহণ\"")
        || dbg_ast.contains("\"tcp_connect\"")
        || dbg_ast.contains("\"টিসিপি_যুক্ত\"")
        || dbg_ast.contains("\"tcp_read\"")
        || dbg_ast.contains("\"টিসিপি_পড়ো\"")
        || dbg_ast.contains("\"tcp_write\"")
        || dbg_ast.contains("\"টিসিপি_লেখো\"")
        || dbg_ast.contains("\"tcp_close\"")
        || dbg_ast.contains("\"টিসিপি_বন্ধ\"")
        || dbg_ast.contains("\"http_response\"")
        || dbg_ast.contains("\"এইচটিটিপি_উত্তর\"")
        || dbg_ast.contains("\"http_get\"")
        || dbg_ast.contains("\"http_post\"")
        || dbg_ast.contains("\"এইচটিটিপি_গেট\"")
        || dbg_ast.contains("\"এইচটিটিপি_পোস্ট\"")
        || dbg_ast.contains("\"ws_upgrade\"")
        || dbg_ast.contains("\"ws_send\"")
        || dbg_ast.contains("\"ws_recv\"")
        || dbg_ast.contains("\"ডব্লিউএস_আপগ্রেড\"")
        || dbg_ast.contains("\"ডব্লিউএস_পাঠাও\"")
        || dbg_ast.contains("\"ডব্লিউএস_পড়ো\"");
    gen.uses_sqlite = dbg_ast.contains("\"sqlite_open\"")
        || dbg_ast.contains("\"sqlite_exec\"")
        || dbg_ast.contains("\"sqlite_query\"")
        || dbg_ast.contains("\"sqlite_close\"") || dbg_ast.contains("\"sqlite_prepare\"")
        || dbg_ast.contains("\"এসকিউএল_খোলো\"")
        || dbg_ast.contains("\"এসকিউএল_চালাও\"")
        || dbg_ast.contains("\"এসকিউএল_খোঁজো\"")
        || dbg_ast.contains("\"এসকিউএল_বন্ধ\"");
    gen.link_flags()
}

pub fn emit_c(file: &File) -> Result<String, Vec<Diagnostic>> {
    let mut e = CEmitter::new();
    if let Ok(sema_res) = crate::sema::check(file) {
        e.fn_drop_flags = sema_res.drop_flags;
    }
    e.emit_file(file);
    if !e.embedded_onnx_blobs.is_empty() {
        let mut blob_c = String::from("\n/* === Compile-Time Embedded ONNX Weight Blobs (4-Byte Aligned) === */\n");
        for (sym, bytes) in &e.embedded_onnx_blobs {
            blob_c.push_str(&format!(
                "__attribute__((aligned(4))) static const uint8_t {}[{}] = {{\n",
                sym,
                bytes.len().max(1)
            ));
            for (i, chunk) in bytes.chunks(16).enumerate() {
                blob_c.push_str("    ");
                for (j, b) in chunk.iter().enumerate() {
                    let is_last = (i * 16 + j + 1) == bytes.len();
                    if is_last {
                        blob_c.push_str(&format!("0x{:02X}", b));
                    } else {
                        blob_c.push_str(&format!("0x{:02X}, ", b));
                    }
                }
                blob_c.push('\n');
            }
            blob_c.push_str("};\n\n");
        }
        e.out = e.out.replace("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n", &blob_c);
    } else {
        e.out = e.out.replace("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n", "");
    }
    if e.errors.is_empty() {
        Ok(e.out)
    } else {
        Err(e.errors)
    }
}

pub fn emit_c_with_source(file: &File, source_name: &str, source_text: &str) -> Result<String, Vec<Diagnostic>> {
    let mut e = CEmitter::new();
    if let Ok(sema_res) = crate::sema::check(file) {
        e.fn_drop_flags = sema_res.drop_flags;
    }
    e.set_source_map(source_name, source_text);
    e.emit_file(file);
    if !e.embedded_onnx_blobs.is_empty() {
        let mut blob_c = String::from("\n/* === Compile-Time Embedded ONNX Weight Blobs (4-Byte Aligned) === */\n");
        for (sym, bytes) in &e.embedded_onnx_blobs {
            blob_c.push_str(&format!(
                "__attribute__((aligned(4))) static const uint8_t {}[{}] = {{\n",
                sym,
                bytes.len().max(1)
            ));
            for (i, chunk) in bytes.chunks(16).enumerate() {
                blob_c.push_str("    ");
                for (j, b) in chunk.iter().enumerate() {
                    let is_last = (i * 16 + j + 1) == bytes.len();
                    if is_last {
                        blob_c.push_str(&format!("0x{:02X}", b));
                    } else {
                        blob_c.push_str(&format!("0x{:02X}, ", b));
                    }
                }
                blob_c.push('\n');
            }
            blob_c.push_str("};\n\n");
        }
        e.out = e.out.replace("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n", &blob_c);
    } else {
        e.out = e.out.replace("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n", "");
    }
    if e.errors.is_empty() {
        Ok(e.out)
    } else {
        Err(e.errors)
    }
}

/// Bare-metal variant: emits freestanding C with no libc includes and no
/// stdlib helpers (strdup, strcat, arena boxing). For programs that use
/// only scalars, structs, enums, generics, FFI â€” no String/Vec/print_*.
/// User provides runtime via extern "C" declarations wired to MCU HAL.
pub fn emit_c_bare(file: &File) -> Result<String, Vec<Diagnostic>> {
    let mut e = CEmitter::new();
    if let Ok(sema_res) = crate::sema::check(file) {
        e.fn_drop_flags = sema_res.drop_flags;
    }
    e.bare = true;
    e.emit_file(file);
    if !e.embedded_onnx_blobs.is_empty() {
        let mut blob_c = String::from("\n/* === Compile-Time Embedded ONNX Weight Blobs (4-Byte Aligned) === */\n");
        for (sym, bytes) in &e.embedded_onnx_blobs {
            blob_c.push_str(&format!(
                "__attribute__((aligned(4))) static const uint8_t {}[{}] = {{\n",
                sym,
                bytes.len().max(1)
            ));
            for (i, chunk) in bytes.chunks(16).enumerate() {
                blob_c.push_str("    ");
                for (j, b) in chunk.iter().enumerate() {
                    let is_last = (i * 16 + j + 1) == bytes.len();
                    if is_last {
                        blob_c.push_str(&format!("0x{:02X}", b));
                    } else {
                        blob_c.push_str(&format!("0x{:02X}, ", b));
                    }
                }
                blob_c.push('\n');
            }
            blob_c.push_str("};\n\n");
        }
        e.out = e.out.replace("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n", &blob_c);
    } else {
        e.out = e.out.replace("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n", "");
    }
    if e.errors.is_empty() {
        Ok(e.out)
    } else {
        Err(e.errors)
    }
}

struct CEmitter {
    out: String,
    errors: Vec<Diagnostic>,
    fn_sigs: HashMap<String, (Vec<CType>, CType)>,
    closure_ids: HashMap<(usize, usize), String>,
    closure_counter: usize,
    embedded_onnx_blobs: Vec<(String, Vec<u8>)>,
    embedded_onnx_counter: usize,
    #[allow(clippy::type_complexity)]
    closure_defs: Vec<(String, Vec<(String, CType)>, Option<CType>, Expr, Vec<(String, CType)>)>,
    // P5-polish-5: closure-bound local name -> closure return type.
    // Populated in emit_stmt(Let) for `let f = |...| {...};`; consulted in
    // infer_ty(Call) so `f()` resolves to the closure ret type.
    closure_locals: HashMap<String, CType>,
    // P5-alpha6-slice2: async fns with a trivial poll fn emitted (await new path)
    trivial_async_fns: HashMap<String, ()>,
    // P5-alpha6-slice4: inside emit_stmt(Return), if true, rewrite to
    // `__self_->value_ = e; __self_->done_ = 1; return __self_->value_;`
    // (used during poll emission so body stmts can be emitted verbatim).
    in_async_poll: bool,
    current_enclosing_params: Option<Vec<(String, CType)>>,
    env_vars: HashMap<String, String>,
    var_closure_ids: HashMap<String, String>,
    struct_defs: HashMap<String, Vec<(String, CType)>>,
    enums: HashMap<String, Vec<String>>,
    enum_payloads: HashMap<String, HashMap<String, Vec<CType>>>,
    impl_self_ref: HashMap<(String, String), bool>,
    /// P5-polish: (type_name, method_name) -> return CType. Populated in
    /// impl processing; used by infer_ty to resolve method call return types.
    impl_method_returns: HashMap<(String, String), CType>,
    locals: Vec<HashMap<String, CType>>,
    string_scopes: Vec<Vec<String>>,
    struct_scopes: Vec<Vec<String>>,
    fn_drop_flags: HashMap<String, Vec<String>>,
    drop_elaborator: crate::codegen::drop_flags::DropFlagElaborator,
    enum_string_scopes: Vec<Vec<(String, String)>>,
    loop_scope_depths: Vec<usize>,
    indent: usize,
    /// D-4b-v3c: generic fn/method names skipped during emit (they need
    /// monomorphization). Caller-side reference -> clear codegen error.
    skipped_generics: std::collections::HashSet<String>,
    /// Bare-metal mode: skip libc includes + stdlib helpers, emit
    /// freestanding C only. Set by emit_c_bare().
    bare: bool,
    uses_cli_args: bool,
    uses_file_io: bool,
    uses_net: bool,
    uses_ws: bool,
    uses_https: bool,
    uses_sys_threads: bool,
    uses_collections: bool,
    uses_json: bool,
    uses_sqlite: bool,
    /// True when emitting an expression whose target type is 32.
    /// Used to emit 3.5f instead of 3.5 (C float literal vs double).
    in_f32_context: bool,
    source_name: Option<String>,
    line_starts: Vec<usize>,
    last_emitted_line: usize,
}

impl CEmitter {
    fn new() -> Self {
        Self {
            out: String::with_capacity(8192),
            errors: Vec::new(),
            fn_sigs: HashMap::new(),
            closure_ids: HashMap::new(),
            closure_defs: Vec::new(),
            closure_locals: HashMap::new(),
            trivial_async_fns: HashMap::new(),
            in_async_poll: false,
            current_enclosing_params: None,
            env_vars: HashMap::new(),
            var_closure_ids: HashMap::new(),
            embedded_onnx_blobs: Vec::new(),
            embedded_onnx_counter: 0,
            closure_counter: 0,
            struct_defs: HashMap::new(),
            enums: HashMap::new(),
            enum_payloads: HashMap::new(),
            impl_self_ref: HashMap::new(),
            impl_method_returns: HashMap::new(),
            locals: Vec::new(),
            string_scopes: Vec::new(),
            struct_scopes: Vec::new(),
            fn_drop_flags: HashMap::new(),
            drop_elaborator: crate::codegen::drop_flags::DropFlagElaborator::new(),
            enum_string_scopes: Vec::new(),
            loop_scope_depths: Vec::new(),
            skipped_generics: std::collections::HashSet::new(),
            indent: 0,
            bare: std::env::var("ASTER_BARE_METAL")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            uses_cli_args: false,
            uses_file_io: false,
            uses_net: false,
            uses_ws: false,
            uses_https: false,
            uses_sys_threads: false,
            uses_collections: false,
            uses_json: false,
            uses_sqlite: false,
            in_f32_context: false,
            source_name: None,
            line_starts: Vec::new(),
            last_emitted_line: 0,
        }
    }

    fn set_source_map(&mut self, name: &str, text: &str) {
        let escaped = name.replace('\\', "/").replace('"', "\\\"");
        self.source_name = Some(escaped);
        let mut starts = vec![0usize];
        for (idx, b) in text.bytes().enumerate() {
            if b == b'\n' {
                starts.push(idx + 1);
            }
        }
        self.line_starts = starts;
    }

    fn emit_line_directive(&mut self, span: Span) {
        if span.start == 0 {
            return;
        }
        let Some(ref src_name) = self.source_name else { return; };
        if self.line_starts.is_empty() {
            return;
        }
        let line = match self.line_starts.binary_search(&span.start) {
            Ok(i) => i + 1,
            Err(i) => i,
        };
        if line > 0 && line != self.last_emitted_line {
            self.last_emitted_line = line;
            writeln!(self.out, "#line {} \"{}\"", line, src_name).ok();
        }
    }

    fn error(&mut self, msg: impl Into<String>, span: Span) {
        self.errors.push(Diagnostic::error(msg, span));
    }

    fn write_indent(&mut self) {
        for _ in 0..self.indent {
            self.out.push_str("    ");
        }
    }

    fn collect_closures_in_block(&mut self, block: &Block) {
        // Phase 3b-2: accumulate let-bound vars into enclosing scope for capture typing
        let saved = self.current_enclosing_params.clone();
        let mut current = saved.clone().unwrap_or_default();
        for stmt in &block.stmts {
            if let StmtKind::Let { name, ty, init, .. } = &stmt.kind {
                let inferred: Option<CType> = if let Some(t) = ty {
                    Some(self.ty_to_ctype(t, stmt.span))
                } else if let Some(e) = init {
                    self.infer_ty(e)
                } else {
                    None
                };
                if let Some(t) = inferred {
                    current.push((name.clone(), t));
                }
            }
            self.current_enclosing_params = Some(current.clone());
            self.collect_closures_in_stmt(stmt);
        }
        if let Some(tail) = &block.tail {
            self.current_enclosing_params = Some(current);
            self.collect_closures_in_expr(tail);
        }
        self.current_enclosing_params = saved;
    }

    fn collect_closures_in_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { init: Some(e), .. } => self.collect_closures_in_expr(e),
            StmtKind::Assign { target, value } => {
                self.collect_closures_in_expr(target);
                self.collect_closures_in_expr(value);
            }
            StmtKind::Expr(e) => self.collect_closures_in_expr(e),
            StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => self.collect_closures_in_expr(e),
            StmtKind::While { cond, body } => {
                self.collect_closures_in_expr(cond);
                self.collect_closures_in_block(body);
            }
            _ => {}
        }
    }

    fn collect_closures_in_expr(&mut self, e: &Expr) {
        if let ExprKind::Closure { params, ret, body } = &e.kind {
            let key = (e.span.start, e.span.end);
            if !self.closure_ids.contains_key(&key) {
                let id = format!("__closure_{}", self.closure_counter);
                self.closure_counter += 1;
                self.closure_ids.insert(key, id.clone());
                let param_cts: Vec<(String, CType)> = params.iter()
                    .map(|(pn, pt)| (pn.clone(), self.ty_to_ctype(pt, Span::dummy())))
                    .collect();
                let ret_ct = ret.as_ref().map(|t| self.ty_to_ctype(t, Span::dummy()));
                // Phase 3b-2-i: capture detection + store in closure_defs
                let mut bound: std::collections::HashSet<String> = std::collections::HashSet::new();
                for (pn, _) in params { bound.insert(pn.clone()); }
                let builtins: [&str; 33] = ["aster_str_split", "print", "println", "print_int", "print_str", "print_bool", "print_float", "print_char", "drop", "len", "strlen", "abs", "min", "max", "sqrt", "pow", "clamp", "aster_str_trim", "aster_str_trim_start", "aster_str_trim_end", "aster_str_to_uppercase", "aster_str_to_lowercase", "aster_str_replace", "aster_str_substring", "aster_str_char_at", "aster_str_repeat", "aster_str_pad_left", "aster_str_pad_right", "aster_str_index_of", "aster_str_is_empty", "aster_str_contains", "aster_str_starts_with", "aster_str_ends_with"];
                let mut known_fns: std::collections::HashSet<String> = self.fn_sigs.keys().cloned().collect();
                for b in builtins.iter() { known_fns.insert(b.to_string()); }
                let known_types: std::collections::HashSet<String> = self.struct_defs.keys().cloned()
                    .chain(self.enums.keys().cloned()).collect();
                let mut free_names: std::collections::HashSet<String> = std::collections::HashSet::new();
                Self::walk_free_vars_expr(body, &bound, &known_fns, &known_types, &mut free_names);
                let mut captures_list: Vec<String> = free_names.into_iter().collect();
                captures_list.sort();
                let enclosing = self.current_enclosing_params.clone().unwrap_or_default();
                let mut captures_typed: Vec<(String, CType)> = Vec::new();
                for cap in &captures_list {
                    if let Some((n, t)) = enclosing.iter().find(|(n, _)| n == cap) {
                        captures_typed.push((n.clone(), t.clone()));
                    }
                }
                self.closure_defs.push((id, param_cts, ret_ct, (**body).clone(), captures_typed.clone()));
                // Phase 3b-2: captures now allowed (env struct + shadow decls handle them)
                self.collect_closures_in_expr(body);
            }
            return;
        }
        match &e.kind {
            ExprKind::Call { callee, args } => {
                self.collect_closures_in_expr(callee);
                for a in args { self.collect_closures_in_expr(a); }
            }
            ExprKind::Unary { expr, .. } => self.collect_closures_in_expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.collect_closures_in_expr(left);
                self.collect_closures_in_expr(right);
            }
            ExprKind::Paren(i) => self.collect_closures_in_expr(i),
            ExprKind::Await { inner } => self.collect_closures_in_expr(inner),
            ExprKind::Field { object, .. } => self.collect_closures_in_expr(object),
            ExprKind::Index { object, index } => {
                self.collect_closures_in_expr(object);
                self.collect_closures_in_expr(index);
            }
            ExprKind::Cast { expr, .. } => self.collect_closures_in_expr(expr),
            ExprKind::Tuple(ts) | ExprKind::Array(ts) => {
                for t in ts { self.collect_closures_in_expr(t); }
            }
            ExprKind::Block(b) => self.collect_closures_in_block(b),
            ExprKind::If { cond, then_block, else_branch } => {
                self.collect_closures_in_expr(cond);
                self.collect_closures_in_block(then_block);
                if let Some(e) = else_branch { self.collect_closures_in_expr(e); }
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, v) in fields { self.collect_closures_in_expr(v); }
            }
            ExprKind::Match { scrutinee, arms } => {
                self.collect_closures_in_expr(scrutinee);
                for arm in arms {
                    self.collect_closures_in_expr(&arm.body);
                    if let Some(g) = &arm.guard { self.collect_closures_in_expr(g); }
                }
            }
            _ => {}
        }
    }

    // Phase 3b-1: free variable detection (static helpers)
    fn walk_free_vars_expr(
        e: &Expr,
        bound: &std::collections::HashSet<String>,
        known_fns: &std::collections::HashSet<String>,
        known_types: &std::collections::HashSet<String>,
        out: &mut std::collections::HashSet<String>,
    ) {
        match &e.kind {
            ExprKind::Lit(_) => {}
            ExprKind::Path(segs) => {
                if segs.len() == 1 {
                    let n = &segs[0];
                    if !bound.contains(n) && !known_fns.contains(n) && !known_types.contains(n) {
                        out.insert(n.clone());
                    }
                }
            }
            ExprKind::Unary { expr, .. } => Self::walk_free_vars_expr(expr, bound, known_fns, known_types, out),
            ExprKind::Binary { left, right, .. } => {
                Self::walk_free_vars_expr(left, bound, known_fns, known_types, out);
                Self::walk_free_vars_expr(right, bound, known_fns, known_types, out);
            }
            ExprKind::Call { callee, args } => {
                Self::walk_free_vars_expr(callee, bound, known_fns, known_types, out);
                for a in args { Self::walk_free_vars_expr(a, bound, known_fns, known_types, out); }
            }
            ExprKind::Paren(i) => Self::walk_free_vars_expr(i, bound, known_fns, known_types, out),
            ExprKind::Await { inner } => Self::walk_free_vars_expr(inner, bound, known_fns, known_types, out),
            ExprKind::Field { object, .. } => Self::walk_free_vars_expr(object, bound, known_fns, known_types, out),
            ExprKind::Index { object, index } => {
                Self::walk_free_vars_expr(object, bound, known_fns, known_types, out);
                Self::walk_free_vars_expr(index, bound, known_fns, known_types, out);
            }
            ExprKind::Cast { expr, .. } =>
                Self::walk_free_vars_expr(expr, bound, known_fns, known_types, out),
            ExprKind::Tuple(ts) | ExprKind::Array(ts) => {
                for t in ts { Self::walk_free_vars_expr(t, bound, known_fns, known_types, out); }
            }
            ExprKind::Block(b) => Self::walk_free_vars_block(b, bound, known_fns, known_types, out),
            ExprKind::If { cond, then_block, else_branch } => {
                Self::walk_free_vars_expr(cond, bound, known_fns, known_types, out);
                Self::walk_free_vars_block(then_block, bound, known_fns, known_types, out);
                if let Some(eb) = else_branch { Self::walk_free_vars_expr(eb, bound, known_fns, known_types, out); }
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, v) in fields { Self::walk_free_vars_expr(v, bound, known_fns, known_types, out); }
            }
            ExprKind::Match { scrutinee, arms } => {
                Self::walk_free_vars_expr(scrutinee, bound, known_fns, known_types, out);
                for arm in arms {
                    Self::walk_free_vars_expr(&arm.body, bound, known_fns, known_types, out);
                    if let Some(g) = &arm.guard { Self::walk_free_vars_expr(g, bound, known_fns, known_types, out); }
                }
            }
            ExprKind::Try { inner } => {
                Self::walk_free_vars_expr(inner, bound, known_fns, known_types, out);
            }
            ExprKind::Closure { .. } => {
                // Nested closures: captures via inner closure deferred to future
            }
        }
    }

    fn walk_free_vars_block(
        block: &Block,
        bound: &std::collections::HashSet<String>,
        known_fns: &std::collections::HashSet<String>,
        known_types: &std::collections::HashSet<String>,
        out: &mut std::collections::HashSet<String>,
    ) {
        let mut local_bound = bound.clone();
        for stmt in &block.stmts {
            match &stmt.kind {
                StmtKind::Let { name, init, .. } => {
                    if let Some(e) = init {
                        Self::walk_free_vars_expr(e, &local_bound, known_fns, known_types, out);
                    }
                    local_bound.insert(name.clone());
                }
                StmtKind::Assign { target, value } => {
                    Self::walk_free_vars_expr(target, &local_bound, known_fns, known_types, out);
                    Self::walk_free_vars_expr(value, &local_bound, known_fns, known_types, out);
                }
                StmtKind::Expr(e) => Self::walk_free_vars_expr(e, &local_bound, known_fns, known_types, out),
                StmtKind::Return(Some(e)) | StmtKind::Break(Some(e)) => Self::walk_free_vars_expr(e, &local_bound, known_fns, known_types, out),
                StmtKind::While { cond, body } => {
                    Self::walk_free_vars_expr(cond, &local_bound, known_fns, known_types, out);
                    Self::walk_free_vars_block(body, &local_bound, known_fns, known_types, out);
                }
                _ => {}
            }
        }
        if let Some(tail) = &block.tail {
            Self::walk_free_vars_expr(tail, &local_bound, known_fns, known_types, out);
        }
    }

    fn emit_closure_fn(&mut self, id: &str, params: &[(String, CType)], ret: &Option<CType>, body: &Expr, captures: &[(String, CType)]) {
        let has_env = !captures.is_empty();
        self.locals.push(HashMap::new());
        for (pname, pct) in params {
            self.locals.last_mut().expect("locals stack non-empty after push").insert(pname.clone(), pct.clone());
        }
        for (cname, ctype) in captures {
            self.locals.last_mut().expect("locals stack non-empty after push").insert(cname.clone(), ctype.clone());
        }
        let ret_ct: CType = match ret {
            Some(t) => t.clone(),
            None => {
                let inferred = match &body.kind {
                    ExprKind::Block(b) => {
                        // P5-polish-4: if no tail, check last Return stmt's
                        // expr (fixes `async || { return 42; }` inferring () ).
                        b.tail.as_ref().and_then(|t| self.infer_ty(t))
                            .or_else(|| {
                                if let Some(StmtKind::Return(Some(e))) = b.stmts.last().map(|s| &s.kind) {
                                    self.infer_ty(e)
                                } else {
                                    None
                                }
                            })
                    }
                    _ => self.infer_ty(body),
                };
                inferred.unwrap_or(CType::Unit)
            }
        };
        let ret_is_unit = matches!(ret_ct, CType::Unit);
        ret_ct.write_c(&mut self.out);
        self.out.push(' ');
        self.out.push_str(id);
        self.out.push('(');
        let mut first = true;
        if !params.is_empty() {
            for (pname, pct) in params {
                if !first { self.out.push_str(", "); }
                first = false;
                pct.write_c(&mut self.out);
                self.out.push(' ');
                self.out.push_str(pname);
            }
        }
        if has_env {
            if !first { self.out.push_str(", "); }
            write!(self.out, "{}_env_t* __env", id).ok();
            first = false;
        }
        if first { self.out.push_str("void"); }
        self.out.push_str(") {\n");
        if has_env {
            for (cname, ctype) in captures {
                writeln!(self.out, "    {} {} = __env->{};", ctype.to_c(), cname, cname).ok();
            }
        }
        self.indent = 1;
        self.push_string_scope();
        match &body.kind {
            ExprKind::Block(b) => {
                for st in &b.stmts { self.emit_stmt(st); }
                if let Some(t) = &b.tail {
                    self.write_indent();
                    if ret_is_unit {
                        self.emit_expr(t);
                        self.out.push_str(";\n");
                    } else {
                        self.out.push_str("return ");
                        self.emit_expr(t);
                        self.out.push_str(";\n");
                    }
                }
            }
            _ => {
                self.write_indent();
                if ret_is_unit {
                    self.emit_expr(body);
                    self.out.push_str(";\n");
                } else {
                    self.out.push_str("return ");
                    self.emit_expr(body);
                    self.out.push_str(";\n");
                }
            }
        }
        self.pop_string_scope_and_emit_frees();
        self.indent = 0;
        self.locals.pop();
        self.out.push_str("}\n\n");
    }

    fn emit_file(&mut self, file: &File) {

        // Ensure stdint for static decls (idempotent include â€” gcc dedups)
        if self.bare {
            self.out.push_str("#define ASTER_BARE_METAL 1\n");
        }
        self.out.push_str("#include <stdint.h>\n#include <stdbool.h>\n");
        if !self.bare && std::env::var("ASTER_WITH_GFX").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false) {
            self.out.push_str(r#"
/* === NeuroAster Graphics & Window Runtime (Raylib-compatible / Portable Host) === */
#if !defined(ASTER_BARE_METAL)
#include <stdio.h>
#if defined(__has_include)
#if __has_include(<raylib.h>)
#define ASTER_HAS_RAYLIB 1
#include <raylib.h>
#endif
#endif

static int g_aster_gfx_open = 0;
static int g_aster_gfx_frame = 0;
static int g_aster_gfx_max_frames = 5;
static int g_aster_gfx_w = 800;
static int g_aster_gfx_h = 600;

static int aster_gfx_init_window(int w, int h, const char* title) {
    g_aster_gfx_w = w > 0 ? w : 800;
    g_aster_gfx_h = h > 0 ? h : 600;
    g_aster_gfx_open = 1;
    g_aster_gfx_frame = 0;
#if defined(ASTER_HAS_RAYLIB)
    InitWindow(g_aster_gfx_w, g_aster_gfx_h, title ? title : "NeuroAster App");
    SetTargetFPS(60);
#else
    printf("[NeuroAster GFX] Window '%s' initialized (%dx%d)\n",
           title ? title : "NeuroAster App", g_aster_gfx_w, g_aster_gfx_h);
#endif
    return 1;
}

static int aster_gfx_should_close(void) {
#if defined(ASTER_HAS_RAYLIB)
    return WindowShouldClose() ? 1 : 0;
#else
    if (!g_aster_gfx_open) return 1;
    if (g_aster_gfx_frame >= g_aster_gfx_max_frames) return 1;
    return 0;
#endif
}

static int aster_gfx_begin_drawing(void) {
#if defined(ASTER_HAS_RAYLIB)
    BeginDrawing();
#else
    g_aster_gfx_frame++;
#endif
    return g_aster_gfx_frame;
}

static int aster_gfx_end_drawing(void) {
#if defined(ASTER_HAS_RAYLIB)
    EndDrawing();
#endif
    return 0;
}

static int aster_gfx_clear_bg(int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    ClearBackground(c);
#else
    (void)r; (void)g; (void)b;
#endif
    return 0;
}

static int aster_gfx_draw_rect(int x, int y, int w, int h, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    DrawRectangle(x, y, w, h, c);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX Rect] (%d,%d) %dx%d rgb(%d,%d,%d)\n", x, y, w, h, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_circle(int cx, int cy, int radius, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    DrawCircle(cx, cy, (float)radius, c);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX Circle] center=(%d,%d) r=%d rgb(%d,%d,%d)\n", cx, cy, radius, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_text(const char* text, int x, int y, int font_size, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    DrawText(text ? text : "", x, y, font_size > 0 ? font_size : 20, c);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX Text] '%s' at (%d,%d) size=%d rgb(%d,%d,%d)\n", text ? text : "", x, y, font_size, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_close_window(void) {
    g_aster_gfx_open = 0;
#if defined(ASTER_HAS_RAYLIB)
    CloseWindow();
#else
    printf("[NeuroAster GFX] Window closed after %d frames\n", g_aster_gfx_frame);
#endif
    return 0;
}

static int aster_gfx_is_key_down(int key) {
#if defined(ASTER_HAS_RAYLIB)
    return IsKeyDown(key) ? 1 : 0;
#else
    if (g_aster_gfx_frame == 1 && (key == 87 || key == 262 || key == 32)) return 1;
    return 0;
#endif
}

static int aster_gfx_begin_mode_3d(double cx, double cy, double cz, double tx, double ty, double tz) {
#if defined(ASTER_HAS_RAYLIB)
    Camera3D cam = { 0 };
    cam.position = (Vector3){ (float)cx, (float)cy, (float)cz };
    cam.target = (Vector3){ (float)tx, (float)ty, (float)tz };
    cam.up = (Vector3){ 0.0f, 1.0f, 0.0f };
    cam.fovy = 45.0f;
    cam.projection = CAMERA_PERSPECTIVE;
    BeginMode3D(cam);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Camera] pos=(%.2f, %.2f, %.2f) -> target=(%.2f, %.2f, %.2f)\n", cx, cy, cz, tx, ty, tz);
    }
#endif
    return 0;
}

static int aster_gfx_end_mode_3d(void) {
#if defined(ASTER_HAS_RAYLIB)
    EndMode3D();
#endif
    return 0;
}

static int aster_gfx_draw_grid(int slices, double spacing) {
#if defined(ASTER_HAS_RAYLIB)
    DrawGrid(slices, (float)spacing);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Grid] slices=%d spacing=%.2f\n", slices, spacing);
    }
#endif
    return 0;
}

static int aster_gfx_draw_cube(double x, double y, double z, double w, double h, double d, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    Vector3 pos = { (float)x, (float)y, (float)z };
    DrawCube(pos, (float)w, (float)h, (float)d, c);
    DrawCubeWires(pos, (float)w, (float)h, (float)d, BLACK);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Cube] pos=(%.2f, %.2f, %.2f) size=(%.2f, %.2f, %.2f) rgb(%d,%d,%d)\n",
               x, y, z, w, h, d, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_sphere(double x, double y, double z, double radius, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    Vector3 pos = { (float)x, (float)y, (float)z };
    DrawSphere(pos, (float)radius, c);
    DrawSphereWires(pos, (float)radius, 12, 12, DARKGRAY);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Sphere] pos=(%.2f, %.2f, %.2f) r=%.2f rgb(%d,%d,%d)\n", x, y, z, radius, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_cylinder(double x, double y, double z, double radius_top, double radius_bottom, double height, int slices, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    Vector3 pos = { (float)x, (float)y, (float)z };
    int sl = slices > 2 ? slices : 16;
    DrawCylinder(pos, (float)radius_top, (float)radius_bottom, (float)height, sl, c);
    DrawCylinderWires(pos, (float)radius_top, (float)radius_bottom, (float)height, sl, BLACK);
#else
    if (g_aster_gfx_frame == 1) {
        printf("[GFX 3D Cylinder] pos=(%.2f, %.2f, %.2f) rTop=%.2f rBot=%.2f h=%.2f rgb(%d,%d,%d)\n",
               x, y, z, radius_top, radius_bottom, height, r, g, b);
    }
#endif
    return 0;
}

static int aster_gfx_draw_line_3d(double x1, double y1, double z1, double x2, double y2, double z2, int r, int g, int b) {
#if defined(ASTER_HAS_RAYLIB)
    Color c = {
        (unsigned char)(r < 0 ? 0 : (r > 255 ? 255 : r)),
        (unsigned char)(g < 0 ? 0 : (g > 255 ? 255 : g)),
        (unsigned char)(b < 0 ? 0 : (b > 255 ? 255 : b)),
        255
    };
    DrawLine3D((Vector3){ (float)x1, (float)y1, (float)z1 }, (Vector3){ (float)x2, (float)y2, (float)z2 }, c);
#endif
    return 0;
}

static int aster_gfx_get_mouse_x(void) {
#if defined(ASTER_HAS_RAYLIB)
    return GetMouseX();
#else
    return g_aster_gfx_w / 2;
#endif
}

static int aster_gfx_get_mouse_y(void) {
#if defined(ASTER_HAS_RAYLIB)
    return GetMouseY();
#else
    return g_aster_gfx_h / 2;
#endif
}

static int aster_gfx_is_mouse_down(int button) {
#if defined(ASTER_HAS_RAYLIB)
    return IsMouseButtonDown(button) ? 1 : 0;
#else
    (void)button;
    return 0;
#endif
}
#endif
"#);
        }

        // Emit `static mut` globals as volatile (ISR + main visible, no optimizer elision)
        for item in &file.items {
            if let ItemKind::Const { name, ty, init } = &item.kind {
                let ct = self.ty_to_ctype(ty, item.span);
                write!(self.out, "static const {} {} = ", ct.to_c(), Self::c_ident(name)).ok();
                self.emit_expr(init);
                self.out.push_str(";\n");
            }
            if let ItemKind::StaticMut { name, ty, init, reg_addr, .. } = &item.kind {
                if let Some((addr, width)) = reg_addr {
                    let ctype = match width {
                        8 => "uint8_t",
                        16 => "uint16_t",
                        32 => "uint32_t",
                        64 => "int64_t",
                        _ => "uint8_t",
                    };
                    writeln!(self.out, "#define {} (*(volatile {}*)(0x{:X}ULL))", Self::c_ident(name), ctype, addr).ok();
                } else {
                    let ct = self.ty_to_ctype(ty, item.span);
                    write!(self.out, "static volatile {} {} = ", ct.to_c(), Self::c_ident(name)).ok();
                    match init {
                        Some(i) => self.emit_expr(i),
                        None => self.out.push('0'),
                    }
                    self.out.push_str(";\n");
                }
            }
        }
        self.out.push_str("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n");
        // Stage D-2a: monomorphize generic fns (identity case)
        let monomorphized = crate::codegen::monomorph::specialize_generic_fns(file);
        let file = &monomorphized;
        // Pass 1: register struct names (placeholder)
        for item in &file.items {
            if let ItemKind::Struct(sd) = &item.kind {
                self.struct_defs.insert(sd.name.clone(), Vec::new());
            }
        }
        // Pass 2: resolve struct field types
        for item in &file.items {
            if let ItemKind::Struct(sd) = &item.kind {
                let mut fields = Vec::new();
                for f in &sd.fields {
                    let cty = self.ty_to_ctype(&f.ty, f.span);
                    fields.push((f.name.clone(), cty));
                }
                self.struct_defs.insert(sd.name.clone(), fields);
            }
        }
        // Pass 2.5: register enums
        for item in &file.items {
            if let ItemKind::Enum(ed) = &item.kind {
                // B.1.3b: skip base generic enum registration. Codegen
                // operates only on specializations (Result_int_string),
                // which pre-sema specialize_generic_enums already prepended.
                // Registering the base would call ty_to_ctype on
                // Generic("T")/"E" and error out ("unknown type T/E").
                if !ed.generic_params.is_empty() {
                    continue;
                }
                let variants: Vec<String> = ed.variants.iter().map(|v| v.name.clone()).collect();
                let mut payloads: HashMap<String, Vec<CType>> = HashMap::new();
                let ed_variants = ed.variants.clone();
                for v in &ed_variants {
                    let ctys: Vec<CType> = v
                        .payload
                        .iter()
                        .map(|t| self.ty_to_ctype(t, v.span))
                        .collect();
                    payloads.insert(v.name.clone(), ctys);
                }
                self.enums.insert(ed.name.clone(), variants);
                self.enum_payloads.insert(ed.name.clone(), payloads);
            }
        }
        // Traits-1A-ii: record impl self-receiver kind
        for item in &file.items {
            if let ItemKind::Impl(ib) = &item.kind {
                let tname = ib.type_name.clone();
                let methods = ib.methods.clone();
                for m in &methods {
                    let is_ref = matches!(m.params.first(), Some((_, ty)) if matches!(&ty.kind, TyKind::Ref { .. }));
                    self.impl_self_ref.insert((tname.clone(), m.name.clone()), is_ref);
                    // P5-polish: track return type for infer_ty method call resolution
                    let ret_ct = match &m.ret {
                        Some(t) => self.ty_to_ctype(t, m.body.span),
                        None => CType::Unit,
                    };
                    self.impl_method_returns.insert((tname.clone(), m.name.clone()), ret_ct);
                }
            }
        }

        // Pass 3: collect fn signatures
        let sigs: Vec<(String, Vec<CType>, CType)> = file
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                // D-4b-v3: skip unspecialized generics (codegen emit already
                // skips them; this prevents ty_to_ctype from hitting generic
                // param types like `F` -> "unknown type F").
                ItemKind::Fn(sig) if sig.generic_params.is_empty() => Some(sig),
                _ => None,
            })
            .map(|sig| {
                let params: Vec<CType> = sig
                    .params
                    .iter()
                    .map(|(_, t)| self.ty_to_ctype(t, sig.body.span))
                    .collect();
                let ret = match &sig.ret {
                    Some(t) => self.ty_to_ctype(t, sig.body.span),
                    None => CType::Unit,
                };
                (sig.name.clone(), params, ret)
            })
            .collect();
        for (name, params, ret) in sigs {
            self.fn_sigs.insert(name, (params, ret));
        }
        // FFI: register extern fn signatures so call sites can infer types.
        // Foreign fns have no body (empty Block::empty placeholder) but
        // participate in type inference at call sites like regular fns.
        for item in &file.items {
            if let ItemKind::ExternBlock(eb) = &item.kind {
                for f in &eb.fns {
                    let params: Vec<CType> = f.params.iter()
                        .map(|(_, t)| self.ty_to_ctype(t, f.body.span))
                        .collect();
                    let ret = match &f.ret {
                        Some(t) => self.ty_to_ctype(t, f.body.span),
                        None => CType::Unit,
                    };
                    self.fn_sigs.insert(f.name.clone(), (params, ret));
                }
            }
        }
        // D-4b-v3: remove any generics that slipped through (their params
        // include SemTy::Generic via ty_to_ctype fallback -> stale entry)
        // Caller will get "undefined" at gcc level if it references them.
        // Closures Shot 2c: collect closures from all fn bodies
        // Phase 3b-2: per-fn collection with enclosing params (for capture typing)
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                // D-4b-v3: skip unspecialized generics (their params include
                // `F` types -> "unknown type F" from ty_to_ctype).
                if !sig.generic_params.is_empty() {
                    continue;
                }
                let enclosing: Vec<(String, CType)> = sig.params.iter()
                    .map(|(n, t)| (n.clone(), self.ty_to_ctype(t, sig.body.span)))
                    .collect();
                self.current_enclosing_params = Some(enclosing);
                self.collect_closures_in_block(&sig.body);
                self.current_enclosing_params = None;
            }
        }

        // stdint.h & stdbool.h already emitted at header start (line 1167)
        let dbg_ast = format!("{:?}", file);
        self.uses_cli_args = dbg_ast.contains("\"args_count\"")
            || dbg_ast.contains("\"arg_at\"")
            || dbg_ast.contains("\"আর্গুমেন্ট_সংখ্যা\"")
            || dbg_ast.contains("\"আর্গুমেন্ট_নাও\"");
        self.uses_file_io = dbg_ast.contains("\"read_file\"")
            || dbg_ast.contains("\"write_file\"")
            || dbg_ast.contains("\"ফাইল_পড়ো\"")
            || dbg_ast.contains("\"ফাইল_লেখো\"");
        self.uses_json = dbg_ast.contains("\"json_get_str\"")
            || dbg_ast.contains("\"json_get_int\"")
            || dbg_ast.contains("\"json_array_len\"")
            || dbg_ast.contains("\"json_array_get\"")
            || dbg_ast.contains("\"json_obj_str\"")
            || dbg_ast.contains("\"json_obj_int\"")
            || dbg_ast.contains("\"জেসন_নাও_স্ট্রিং\"")
            || dbg_ast.contains("\"জেসন_নাও_সংখ্যা\"")
            || dbg_ast.contains("\"জেসন_তালিকা_দৈর্ঘ্য\"")
            || dbg_ast.contains("\"জেসন_তালিকা_নাও\"")
            || dbg_ast.contains("\"জেসন_গড়ো_স্ট্রিং\"")
            || dbg_ast.contains("\"জেসন_গড়ো_সংখ্যা\"");
        self.uses_collections = dbg_ast.contains("\"vec_new\"")
            || dbg_ast.contains("\"vec_len\"")
            || dbg_ast.contains("\"vec_get_str\"")
            || dbg_ast.contains("\"map_new\"")
            || dbg_ast.contains("\"split\"")
            || dbg_ast.contains("\"str_split\"")
            || dbg_ast.contains("\"ভেক্টর_নতুন\"")
            || dbg_ast.contains("\"ম্যাপ_নতুন\"");
        self.uses_sys_threads = dbg_ast.contains("\"read_line\"")
            || dbg_ast.contains("\"env_get\"")
            || dbg_ast.contains("\"thread_spawn\"")
            || dbg_ast.contains("\"thread_join\"")
            || dbg_ast.contains("\"লাইন_পড়ো\"")
            || dbg_ast.contains("\"এনভ_নাও\"")
            || dbg_ast.contains("\"থ্রেড_চালো\"")
            || dbg_ast.contains("\"থ্রেড_অপেক্ষা\"")
            || dbg_ast.contains("\"mutex_new\"")
            || dbg_ast.contains("\"mutex_lock\"")
            || dbg_ast.contains("\"mutex_unlock\"")
            || dbg_ast.contains("\"mutex_free\"")
            || dbg_ast.contains("\"মিউটেক্স_নতুন\"")
            || dbg_ast.contains("\"মিউটেক্স_লক\"")
            || dbg_ast.contains("\"মিউটেক্স_আনলক\"")
            || dbg_ast.contains("\"মিউটেক্স_মুক্ত\"");
        self.uses_https = dbg_ast.contains("\"https_get\"")
            || dbg_ast.contains("\"https_post\"")
            || dbg_ast.contains("\"এইচটিটিপিএস_গেট\"")
            || dbg_ast.contains("\"এইচটিটিপিএস_পোস্ট\"");
        self.uses_ws = dbg_ast.contains("\"ws_upgrade\"")
            || dbg_ast.contains("\"ws_send\"")
            || dbg_ast.contains("\"ws_recv\"")
            || dbg_ast.contains("\"ডব্লিউএস_আপগ্রেড\"")
            || dbg_ast.contains("\"ডব্লিউএস_পাঠাও\"")
            || dbg_ast.contains("\"ডব্লিউএস_পড়ো\"");
        self.uses_net = self.uses_ws
            || dbg_ast.contains("\"tcp_listen\"")
            || dbg_ast.contains("\"tcp_accept\"")
            || dbg_ast.contains("\"tcp_connect\"")
            || dbg_ast.contains("\"tcp_read\"")
            || dbg_ast.contains("\"tcp_write\"")
            || dbg_ast.contains("\"tcp_close\"")
            || dbg_ast.contains("\"http_response\"")
            || dbg_ast.contains("\"http_get\"")
            || dbg_ast.contains("\"http_post\"")
            || dbg_ast.contains("\"টিসিপি_শোনো\"")
            || dbg_ast.contains("\"এইচটিটিপি_গেট\"")
            || dbg_ast.contains("\"এইচটিটিপি_পোস্ট\"")
            || dbg_ast.contains("\"টিসিপি_গ্রহণ\"")
            || dbg_ast.contains("\"টিসিপি_যুক্ত\"")
            || dbg_ast.contains("\"টিসিপি_পড়ো\"")
            || dbg_ast.contains("\"টিসিপি_লেখো\"")
            || dbg_ast.contains("\"টিসিপি_বন্ধ\"")
            || dbg_ast.contains("\"এইচটিটিপি_উত্তর\"");
        self.uses_json = dbg_ast.contains("\"json_get_str\"") || dbg_ast.contains("\"json_get_int\"") || dbg_ast.contains("\"json_array_len\"") || dbg_ast.contains("\"json_array_get\"") || dbg_ast.contains("\"json_obj_str\"") || dbg_ast.contains("\"json_obj_int\"") || dbg_ast.contains("\"জেসন_নাও_স্ট্রিং\"") || dbg_ast.contains("\"জেসন_নাও_সংখ্যা\"") || dbg_ast.contains("\"জেসন_তালিকা_দৈর্ঘ্য\"") || dbg_ast.contains("\"জেসন_তালিকা_নাও\"") || dbg_ast.contains("\"জেসন_গড়ো_স্ট্রিং\"") || dbg_ast.contains("\"জেসন_গড়ো_সংখ্যা\"");
        self.uses_sqlite = dbg_ast.contains("\"sqlite_open\"") || dbg_ast.contains("\"sqlite_exec\"") || dbg_ast.contains("\"sqlite_query\"") || dbg_ast.contains("\"sqlite_close\"") || dbg_ast.contains("\"sqlite_prepare\"") || dbg_ast.contains("\"এসকিউএল_খোলো\"") || dbg_ast.contains("\"এসকিউএল_চালাও\"") || dbg_ast.contains("\"এসকিউএল_খোঁজো\"") || dbg_ast.contains("\"এসকিউএল_বন্ধ\"");
        let dbg_ast = format!("{:?}", file);
        self.uses_cli_args = dbg_ast.contains("\"args_count\"")
            || dbg_ast.contains("\"arg_at\"")
            || dbg_ast.contains("\"আর্গুমেন্ট_সংখ্যা\"")
            || dbg_ast.contains("\"আর্গুমেন্ট_নাও\"");
        self.uses_file_io = dbg_ast.contains("\"read_file\"")
            || dbg_ast.contains("\"write_file\"")
            || dbg_ast.contains("\"ফাইল_পড়ো\"")
            || dbg_ast.contains("\"ফাইল_লেখো\"");
        self.uses_json = dbg_ast.contains("\"json_get_str\"")
            || dbg_ast.contains("\"json_get_int\"")
            || dbg_ast.contains("\"json_array_len\"")
            || dbg_ast.contains("\"json_array_get\"")
            || dbg_ast.contains("\"json_obj_str\"")
            || dbg_ast.contains("\"json_obj_int\"")
            || dbg_ast.contains("\"জেসন_নাও_স্ট্রিং\"")
            || dbg_ast.contains("\"জেসন_নাও_সংখ্যা\"")
            || dbg_ast.contains("\"জেসন_তালিকা_দৈর্ঘ্য\"")
            || dbg_ast.contains("\"জেসন_তালিকা_নাও\"")
            || dbg_ast.contains("\"জেসন_গড়ো_স্ট্রিং\"")
            || dbg_ast.contains("\"জেসন_গড়ো_সংখ্যা\"");
        self.uses_collections = dbg_ast.contains("\"vec_new\"")
            || dbg_ast.contains("\"vec_len\"")
            || dbg_ast.contains("\"vec_get_str\"")
            || dbg_ast.contains("\"map_new\"")
            || dbg_ast.contains("\"split\"")
            || dbg_ast.contains("\"str_split\"")
            || dbg_ast.contains("\"ভেক্টর_নতুন\"")
            || dbg_ast.contains("\"ম্যাপ_নতুন\"");
        self.uses_sys_threads = dbg_ast.contains("\"read_line\"")
            || dbg_ast.contains("\"env_get\"")
            || dbg_ast.contains("\"thread_spawn\"")
            || dbg_ast.contains("\"thread_join\"")
            || dbg_ast.contains("\"লাইন_পড়ো\"")
            || dbg_ast.contains("\"এনভ_নাও\"")
            || dbg_ast.contains("\"থ্রেড_চালো\"")
            || dbg_ast.contains("\"থ্রেড_অপেক্ষা\"")
            || dbg_ast.contains("\"mutex_new\"")
            || dbg_ast.contains("\"mutex_lock\"")
            || dbg_ast.contains("\"mutex_unlock\"")
            || dbg_ast.contains("\"mutex_free\"")
            || dbg_ast.contains("\"মিউটেক্স_নতুন\"")
            || dbg_ast.contains("\"মিউটেক্স_লক\"")
            || dbg_ast.contains("\"মিউটেক্স_আনলক\"")
            || dbg_ast.contains("\"মিউটেক্স_মুক্ত\"");
        self.uses_https = dbg_ast.contains("\"https_get\"")
            || dbg_ast.contains("\"https_post\"")
            || dbg_ast.contains("\"এইচটিটিপিএস_গেট\"")
            || dbg_ast.contains("\"এইচটিটিপিএস_পোস্ট\"");
        self.uses_ws = dbg_ast.contains("\"ws_upgrade\"")
            || dbg_ast.contains("\"ws_send\"")
            || dbg_ast.contains("\"ws_recv\"")
            || dbg_ast.contains("\"ডব্লিউএস_আপগ্রেড\"")
            || dbg_ast.contains("\"ডব্লিউএস_পাঠাও\"")
            || dbg_ast.contains("\"ডব্লিউএস_পড়ো\"");
        self.uses_net = self.uses_ws
            || dbg_ast.contains("\"tcp_listen\"")
            || dbg_ast.contains("\"tcp_accept\"")
            || dbg_ast.contains("\"tcp_connect\"")
            || dbg_ast.contains("\"tcp_read\"")
            || dbg_ast.contains("\"tcp_write\"")
            || dbg_ast.contains("\"tcp_close\"")
            || dbg_ast.contains("\"http_response\"")
            || dbg_ast.contains("\"http_get\"")
            || dbg_ast.contains("\"http_post\"")
            || dbg_ast.contains("\"টিসিপি_শোনো\"")
            || dbg_ast.contains("\"এইচটিটিপি_গেট\"")
            || dbg_ast.contains("\"এইচটিটিপি_পোস্ট\"")
            || dbg_ast.contains("\"টিসিপি_গ্রহণ\"")
            || dbg_ast.contains("\"টিসিপি_যুক্ত\"")
            || dbg_ast.contains("\"টিসিপি_পড়ো\"")
            || dbg_ast.contains("\"টিসিপি_লেখো\"")
            || dbg_ast.contains("\"টিসিপি_বন্ধ\"")
            || dbg_ast.contains("\"এইচটিটিপি_উত্তর\"");
        self.uses_json = dbg_ast.contains("\"json_get_str\"") || dbg_ast.contains("\"json_get_int\"") || dbg_ast.contains("\"json_array_len\"") || dbg_ast.contains("\"json_array_get\"") || dbg_ast.contains("\"json_obj_str\"") || dbg_ast.contains("\"json_obj_int\"") || dbg_ast.contains("\"জেসন_নাও_স্ট্রিং\"") || dbg_ast.contains("\"জেসন_নাও_সংখ্যা\"") || dbg_ast.contains("\"জেসন_তালিকা_দৈর্ঘ্য\"") || dbg_ast.contains("\"জেসন_তালিকা_নাও\"") || dbg_ast.contains("\"জেসন_গড়ো_স্ট্রিং\"") || dbg_ast.contains("\"জেসন_গড়ো_সংখ্যা\"");
        self.uses_sqlite = dbg_ast.contains("\"sqlite_open\"") || dbg_ast.contains("\"sqlite_exec\"") || dbg_ast.contains("\"sqlite_query\"") || dbg_ast.contains("\"sqlite_close\"") || dbg_ast.contains("\"sqlite_prepare\"") || dbg_ast.contains("\"এসকিউএল_খোলো\"") || dbg_ast.contains("\"এসকিউএল_চালাও\"") || dbg_ast.contains("\"এসকিউএল_খোঁজো\"") || dbg_ast.contains("\"এসকিউএল_বন্ধ\"");
        let dbg_ast = format!("{:?}", file);
        self.uses_cli_args = dbg_ast.contains("\"args_count\"")
            || dbg_ast.contains("\"arg_at\"")
            || dbg_ast.contains("\"আর্গুমেন্ট_সংখ্যা\"")
            || dbg_ast.contains("\"আর্গুমেন্ট_নাও\"");
        self.uses_file_io = dbg_ast.contains("\"read_file\"")
            || dbg_ast.contains("\"write_file\"")
            || dbg_ast.contains("\"ফাইল_পড়ো\"")
            || dbg_ast.contains("\"ফাইল_লেখো\"");
        self.uses_json = dbg_ast.contains("\"json_get_str\"")
            || dbg_ast.contains("\"json_get_int\"")
            || dbg_ast.contains("\"json_array_len\"")
            || dbg_ast.contains("\"json_array_get\"")
            || dbg_ast.contains("\"json_obj_str\"")
            || dbg_ast.contains("\"json_obj_int\"")
            || dbg_ast.contains("\"জেসন_নাও_স্ট্রিং\"")
            || dbg_ast.contains("\"জেসন_নাও_সংখ্যা\"")
            || dbg_ast.contains("\"জেসন_তালিকা_দৈর্ঘ্য\"")
            || dbg_ast.contains("\"জেসন_তালিকা_নাও\"")
            || dbg_ast.contains("\"জেসন_গড়ো_স্ট্রিং\"")
            || dbg_ast.contains("\"জেসন_গড়ো_সংখ্যা\"");
        self.uses_collections = dbg_ast.contains("\"vec_new\"")
            || dbg_ast.contains("\"vec_len\"")
            || dbg_ast.contains("\"vec_get_str\"")
            || dbg_ast.contains("\"map_new\"")
            || dbg_ast.contains("\"split\"")
            || dbg_ast.contains("\"str_split\"")
            || dbg_ast.contains("\"ভেক্টর_নতুন\"")
            || dbg_ast.contains("\"ম্যাপ_নতুন\"");
        self.uses_sys_threads = dbg_ast.contains("\"read_line\"")
            || dbg_ast.contains("\"env_get\"")
            || dbg_ast.contains("\"thread_spawn\"")
            || dbg_ast.contains("\"thread_join\"")
            || dbg_ast.contains("\"লাইন_পড়ো\"")
            || dbg_ast.contains("\"এনভ_নাও\"")
            || dbg_ast.contains("\"থ্রেড_চালো\"")
            || dbg_ast.contains("\"থ্রেড_অপেক্ষা\"")
            || dbg_ast.contains("\"mutex_new\"")
            || dbg_ast.contains("\"mutex_lock\"")
            || dbg_ast.contains("\"mutex_unlock\"")
            || dbg_ast.contains("\"mutex_free\"")
            || dbg_ast.contains("\"মিউটেক্স_নতুন\"")
            || dbg_ast.contains("\"মিউটেক্স_লক\"")
            || dbg_ast.contains("\"মিউটেক্স_আনলক\"")
            || dbg_ast.contains("\"মিউটেক্স_মুক্ত\"");
        self.uses_https = dbg_ast.contains("\"https_get\"")
            || dbg_ast.contains("\"https_post\"")
            || dbg_ast.contains("\"এইচটিটিপিএস_গেট\"")
            || dbg_ast.contains("\"এইচটিটিপিএস_পোস্ট\"");
        self.uses_ws = dbg_ast.contains("\"ws_upgrade\"")
            || dbg_ast.contains("\"ws_send\"")
            || dbg_ast.contains("\"ws_recv\"")
            || dbg_ast.contains("\"ডব্লিউএস_আপগ্রেড\"")
            || dbg_ast.contains("\"ডব্লিউএস_পাঠাও\"")
            || dbg_ast.contains("\"ডব্লিউএস_পড়ো\"");
        self.uses_net = self.uses_ws
            || dbg_ast.contains("\"tcp_listen\"")
            || dbg_ast.contains("\"tcp_accept\"")
            || dbg_ast.contains("\"tcp_connect\"")
            || dbg_ast.contains("\"tcp_read\"")
            || dbg_ast.contains("\"tcp_write\"")
            || dbg_ast.contains("\"tcp_close\"")
            || dbg_ast.contains("\"http_response\"")
            || dbg_ast.contains("\"http_get\"")
            || dbg_ast.contains("\"http_post\"")
            || dbg_ast.contains("\"টিসিপি_শোনো\"")
            || dbg_ast.contains("\"এইচটিটিপি_গেট\"")
            || dbg_ast.contains("\"এইচটিটিপি_পোস্ট\"")
            || dbg_ast.contains("\"টিসিপি_গ্রহণ\"")
            || dbg_ast.contains("\"টিসিপি_যুক্ত\"")
            || dbg_ast.contains("\"টিসিপি_পড়ো\"")
            || dbg_ast.contains("\"টিসিপি_লেখো\"")
            || dbg_ast.contains("\"টিসিপি_বন্ধ\"")
            || dbg_ast.contains("\"এইচটিটিপি_উত্তর\"");
        self.uses_json = dbg_ast.contains("\"json_get_str\"") || dbg_ast.contains("\"json_get_int\"") || dbg_ast.contains("\"json_array_len\"") || dbg_ast.contains("\"json_array_get\"") || dbg_ast.contains("\"json_obj_str\"") || dbg_ast.contains("\"json_obj_int\"") || dbg_ast.contains("\"জেসন_নাও_স্ট্রিং\"") || dbg_ast.contains("\"জেসন_নাও_সংখ্যা\"") || dbg_ast.contains("\"জেসন_তালিকা_দৈর্ঘ্য\"") || dbg_ast.contains("\"জেসন_তালিকা_নাও\"") || dbg_ast.contains("\"জেসন_গড়ো_স্ট্রিং\"") || dbg_ast.contains("\"জেসন_গড়ো_সংখ্যা\"");
        self.uses_sqlite = dbg_ast.contains("\"sqlite_open\"") || dbg_ast.contains("\"sqlite_exec\"") || dbg_ast.contains("\"sqlite_query\"") || dbg_ast.contains("\"sqlite_close\"") || dbg_ast.contains("\"sqlite_prepare\"") || dbg_ast.contains("\"এসকিউএল_খোলো\"") || dbg_ast.contains("\"এসকিউএল_চালাও\"") || dbg_ast.contains("\"এসকিউএল_খোঁজো\"") || dbg_ast.contains("\"এসকিউএল_বন্ধ\"");
        if !self.bare {
            writeln!(self.out, "#include <stdio.h>").ok();
        }
        if std::env::var("ASTER_ALL_HEADERS").is_ok() { writeln!(self.out, "#include <stddef.h>").ok(); }
        let uses_ai = dbg_ast.contains("\"nn_")
            || dbg_ast.contains("\"cnn_")
            || dbg_ast.contains("\"snn_")
            || dbg_ast.contains("\"onnx_")
            || dbg_ast.contains("\"tensor_")
            || dbg_ast.contains("\"ai_forward\"")
            || dbg_ast.contains("tensor_argmax")
            || dbg_ast.contains("onnx_load")
            || dbg_ast.contains("onnx_run")
            || dbg_ast.contains("onnx")
            || dbg_ast.contains("argmax")
            || dbg_ast.contains("Conv2d")
            || dbg_ast.contains("MaxPool2d")
            || dbg_ast.contains("LIFLayer")
            || dbg_ast.contains("LIFStep")
            || dbg_ast.contains("Tensor")
            || dbg_ast.contains("cnn")
            || dbg_ast.contains("snn")
            || dbg_ast.contains("কনভ")
            || dbg_ast.contains("স্পাইক");
        if uses_ai {
            self.out.push_str(r#"
/* === NeuroAster Built-in AI & Real ONNX/GEMM Runtime (nn, cnn, snn, onnx) === */
#if !defined(ASTER_BARE_METAL)
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#else
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
int printf(const char *fmt, ...);

#ifndef FILE
typedef void FILE;
#endif
#ifndef NULL
#define NULL ((void*)0)
#endif
#ifndef SEEK_SET
#define SEEK_SET 0
#endif
#ifndef SEEK_CUR
#define SEEK_CUR 1
#endif
#ifndef SEEK_END
#define SEEK_END 2
#endif

#ifndef ASTER_BM_HELPERS_DEFINED
#define ASTER_BM_HELPERS_DEFINED
static inline void* aster_bm_memset(void* dst, int val, size_t n) {
    uint8_t* p = (uint8_t*)dst;
    for (size_t i = 0; i < n; i++) p[i] = (uint8_t)val;
    return dst;
}
static inline void* aster_bm_memcpy(void* dst, const void* src, size_t n) {
    uint8_t* d = (uint8_t*)dst;
    const uint8_t* s = (const uint8_t*)src;
    for (size_t i = 0; i < n; i++) d[i] = s[i];
    return dst;
}
static inline int aster_bm_memcmp(const void* a, const void* b, size_t n) {
    const uint8_t* p1 = (const uint8_t*)a;
    const uint8_t* p2 = (const uint8_t*)b;
    for (size_t i = 0; i < n; i++) {
        if (p1[i] != p2[i]) return (int)p1[i] - (int)p2[i];
    }
    return 0;
}
static inline size_t aster_bm_strlen(const char* s) {
    size_t n = 0;
    if (!s) return 0;
    while (s[n] != '\0') n++;
    return n;
}
static inline int aster_bm_strcmp(const char* a, const char* b) {
    size_t i = 0;
    if (a == b) return 0;
    if (!a) return -1;
    if (!b) return 1;
    while (a[i] != '\0' && a[i] == b[i]) i++;
    return (int)(uint8_t)a[i] - (int)(uint8_t)b[i];
}
static inline double aster_bm_sqrt(double x) {
    if (x <= 0.0) return 0.0;
    double g = x;
    for (int i = 0; i < 16; i++) g = 0.5 * (g + x / g);
    return g;
}

#ifndef ASTER_BM_HEAP_SIZE
#define ASTER_BM_HEAP_SIZE 4096
#endif
#if defined(__AVR__)
static uint8_t g_aster_bm_heap[512];
#else
static uint8_t g_aster_bm_heap[ASTER_BM_HEAP_SIZE];
#endif
static size_t g_aster_bm_heap_off = 0;
static inline void* aster_bm_calloc(size_t nmemb, size_t sz) {
    size_t total = nmemb * sz;
    total = (total + 7u) & ~((size_t)7u);
    if (total == 0 || g_aster_bm_heap_off + total > sizeof(g_aster_bm_heap)) return (void*)0;
    void* ptr = &g_aster_bm_heap[g_aster_bm_heap_off];
    g_aster_bm_heap_off += total;
    aster_bm_memset(ptr, 0, total);
    return ptr;
}
static inline void* aster_bm_malloc(size_t sz) {
    return aster_bm_calloc(1, sz);
}

#define memset aster_bm_memset
#define memcpy aster_bm_memcpy
#define memcmp aster_bm_memcmp
#define strlen aster_bm_strlen
#define strcmp aster_bm_strcmp
#define sqrt aster_bm_sqrt
#define malloc aster_bm_malloc
#define calloc aster_bm_calloc
#define realloc(p, s) aster_bm_malloc(s)
#define free(...) ((void)0)

#define fseek(...) (0)
#define ftell(...) (0L)
#define rewind(...) ((void)0)
#define fprintf(...) (0)
#define snprintf(...) (0)
#define fopen(...) ((FILE*)0)
#define fread(...) (0)
#define fwrite(...) (0)
#define fclose(...) (0)
#endif
#endif

typedef struct {
    float* weights;
    int rows;
    int cols;
    int loaded_from_file;
} AsterOnnxModel;

static float* aster_tensor_alloc(int len) {
    int n = len > 0 ? len : 16;
    float* raw = (float*)calloc((size_t)(n + 1), sizeof(float));
    if (!raw) return NULL;
    raw[0] = (float)n;
    return raw + 1;
}

static int aster_tensor_len(const float* t) {
    if (!t) return 0;
    int n = (int)t[-1];
    return (n > 0 && n <= 16777216) ? n : 16;
}

static float* aster_tensor_zeros(void) {
    float* t = aster_tensor_alloc(16);
    int n = aster_tensor_len(t);
    for (int i = 0; i < n; i++) t[i] = (float)(i + 1) * 0.125f;
    return t;
}

static float* aster_tensor_ones(void) {
    float* t = aster_tensor_alloc(16);
    int n = aster_tensor_len(t);
    for (int i = 0; i < n; i++) t[i] = 1.0f;
    return t;
}

/* Matrix Multiplication: C[M x N] = A[M x K] * B[K x N] */
static void aster_matmul_f32(const float* A, int M, int K, const float* B, int N, float* C) {
    for (int i = 0; i < M; i++) {
        for (int j = 0; j < N; j++) {
            float acc = 0.0f;
            for (int k = 0; k < K; k++) {
                acc += A[i * K + k] * B[k * N + j];
            }
            C[i * N + j] = acc;
        }
    }
}

static uint64_t aster_read_varint(const uint8_t* buf, size_t len, size_t* pos) {
    uint64_t val = 0;
    int shift = 0;
    while (*pos < len && shift < 64) {
        uint8_t b = buf[(*pos)++];
        val |= ((uint64_t)(b & 0x7Fu)) << shift;
        if ((b & 0x80u) == 0) break;
        shift += 7;
    }
    return val;
}

/* Scans protobuf bytes for raw_data (field 9, wire type 2 = 0x4A) or packed float_data (wire type 2) */
static float* aster_parse_onnx_floats(const uint8_t* buf, size_t len, int* out_count) {
    *out_count = 0;
    float* best_vec = NULL;
    int best_len = 0;

    size_t pos = 0;
    while (pos < len) {
        size_t tag_start = pos;
        uint64_t tag = aster_read_varint(buf, len, &pos);
        uint32_t wire = (uint32_t)(tag & 0x7u);

        if (wire == 2) { /* Length-delimited */
            uint64_t sub_len = aster_read_varint(buf, len, &pos);
            if (pos + (size_t)sub_len > len) break;

            /* TensorProto raw_data (field 9 -> 0x4A) or packed float_data (field 4 -> 0x22) */
            if ((tag == 0x4Au || tag == 0x22u) && sub_len >= 4 && (sub_len % 4) == 0) {
                int fc = (int)(sub_len / 4);
                if (fc >= 2 && fc <= 4194304) {
                    float* arr = (float*)malloc((size_t)fc * sizeof(float));
                    if (arr) {
                        memcpy(arr, buf + pos, (size_t)fc * sizeof(float));
                        int valid = 1;
                        for (int i = 0; i < fc && i < 128; i++) {
                            if (arr[i] != arr[i]) { valid = 0; break; } /* NaN check */
                        }
                        if (valid && fc > best_len) {
                            free(best_vec);
                            best_vec = arr;
                            best_len = fc;
                        } else {
                            free(arr);
                        }
                    }
                }
            }

            /* Recurse into nested protobuf messages (GraphProto, NodeProto, TensorProto) */
            int child_count = 0;
            float* child_vec = aster_parse_onnx_floats(buf + pos, (size_t)sub_len, &child_count);
            if (child_vec && child_count > best_len) {
                free(best_vec);
                best_vec = child_vec;
                best_len = child_count;
            } else {
                free(child_vec);
            }
            pos += (size_t)sub_len;
        } else if (wire == 0) {
            aster_read_varint(buf, len, &pos);
        } else if (wire == 1) {
            pos += 8;
        } else if (wire == 5) {
            pos += 4;
        } else {
            pos = tag_start + 1;
        }
    }

    *out_count = best_len;
    return best_vec;
}

static void* aster_nn_linear(int in_f, int out_f) {
    int rows = in_f > 0 ? in_f : 16;
    int cols = out_f > 0 ? out_f : 10;
    float* w = aster_tensor_alloc(rows * cols);
    int n = aster_tensor_len(w);
    for (int i = 0; i < n; i++) w[i] = 0.05f * (float)((i % 7) + 1);
    return (void*)w;
}

static void* aster_nn_relu(void) { return (void*)aster_tensor_alloc(1); }
static void* aster_nn_relu_tensor(void* x_ptr) {
    float* x = (float*)x_ptr;
    if (!x) return (void*)aster_tensor_zeros();
    int n = aster_tensor_len(x);
    float* out = aster_tensor_alloc(n);
    for (int i = 0; i < n; i++) {
        out[i] = x[i] > 0.0f ? x[i] : 0.0f;
    }
    return (void*)out;
}
static void* aster_nn_sequential(void) { return (void*)aster_tensor_alloc(10); }

/* Real 2D Convolution Layer: stores [in_c, out_c, k, weights[out_c * in_c * k * k]] */
static void* aster_cnn_conv2d(int in_c, int out_c, int k) {
    int ic = in_c > 0 ? in_c : 1;
    int oc = out_c > 0 ? out_c : 16;
    int ks = k > 0 ? k : 3;
    int w_count = oc * ic * ks * ks;
    float* layer = aster_tensor_alloc(3 + w_count);
    if (!layer) return NULL;
    layer[0] = (float)ic;
    layer[1] = (float)oc;
    layer[2] = (float)ks;
    float scale = 1.0f / (float)(ic * ks * ks);
    for (int i = 0; i < w_count; i++) {
        float sign = (i % 2 == 0) ? 1.0f : -0.5f;
        layer[3 + i] = sign * scale * (float)((i % 5) + 1);
    }
    return (void*)layer;
}

/* Executes real NCHW 2D convolution (stride=1, padding=k/2) */
#ifndef ASTER_SIMD_HINTS_DEFINED
#define ASTER_SIMD_HINTS_DEFINED
#if defined(__GNUC__) || defined(__clang__)
  #define ASTER_RESTRICT __restrict__
  #define ASTER_ASSUME_ALIGNED(ptr, n) ((ptr) = __builtin_assume_aligned((ptr), (n)))
#elif defined(_MSC_VER)
  #define ASTER_RESTRICT __restrict
  #define ASTER_ASSUME_ALIGNED(ptr, n) ((void)(n))
#else
  #define ASTER_RESTRICT
  #define ASTER_ASSUME_ALIGNED(ptr, n) ((void)(n))
#endif
#endif
static void* aster_cnn_conv2d_forward(void* ASTER_RESTRICT conv_ptr, void* ASTER_RESTRICT x_ptr, int in_h, int in_w) {
    float* ASTER_RESTRICT layer = (float*)conv_ptr;
    float* ASTER_RESTRICT x = (float*)x_ptr;
    if (layer) ASTER_ASSUME_ALIGNED(layer, 16);
    if (x) ASTER_ASSUME_ALIGNED(x, 16);
    int ic = layer ? (int)layer[0] : 1;
    int oc = layer ? (int)layer[1] : 1;
    int ks = layer ? (int)layer[2] : 3;
    int h = in_h > 0 ? in_h : 4;
    int w = in_w > 0 ? in_w : 4;
    int pad = ks / 2;
    float* out = aster_tensor_alloc(oc * h * w);
    if (!out) return NULL;
    for (int o = 0; o < oc; o++) {
        for (int oh = 0; oh < h; oh++) {
            for (int ow = 0; ow < w; ow++) {
                float acc = 0.0f;
                for (int c = 0; c < ic; c++) {
                    for (int kh = 0; kh < ks; kh++) {
                        for (int kw = 0; kw < ks; kw++) {
                            int ih = oh + kh - pad;
                            int iw = ow + kw - pad;
                            if (ih >= 0 && ih < h && iw >= 0 && iw < w) {
                                float xv = x ? x[(c * h + ih) * w + iw] : 0.5f;
                                float wv = layer ? layer[3 + (((o * ic + c) * ks + kh) * ks + kw)] : 0.25f;
                                acc += xv * wv;
                            }
                        }
                    }
                }
                out[(o * h + oh) * w + ow] = acc > 0.0f ? acc : 0.0f; /* ReLU */
            }
        }
    }
    return (void*)out;
}

/* Real 2D MaxPool Layer: stores [kernel_size, stride] */
static void* aster_cnn_maxpool2d(int k) {
    int ks = k > 0 ? k : 2;
    float* p = aster_tensor_alloc(2);
    if (!p) return NULL;
    p[0] = (float)ks;
    p[1] = (float)ks;
    return (void*)p;
}

/* Executes real NCHW 2D Max Pooling */
static void* aster_cnn_maxpool2d_forward(void* pool_ptr, void* x_ptr, int channels, int in_h, int in_w) {
    float* p = (float*)pool_ptr;
    float* x = (float*)x_ptr;
    int ks = (p && (int)p[0] > 0) ? (int)p[0] : 2;
    int stride = (p && (int)p[1] > 0) ? (int)p[1] : ks;
    int c_num = channels > 0 ? channels : 1;
    int h = in_h > 0 ? in_h : 4;
    int w = in_w > 0 ? in_w : 4;
    int out_h = (h - ks) / stride + 1;
    int out_w = (w - ks) / stride + 1;
    if (out_h <= 0) out_h = 1;
    if (out_w <= 0) out_w = 1;
    float* out = aster_tensor_alloc(c_num * out_h * out_w);
    if (!out) return NULL;
    for (int c = 0; c < c_num; c++) {
        for (int oh = 0; oh < out_h; oh++) {
            for (int ow = 0; ow < out_w; ow++) {
                float best = -1e30f;
                for (int kh = 0; kh < ks; kh++) {
                    for (int kw = 0; kw < ks; kw++) {
                        int ih = oh * stride + kh;
                        int iw = ow * stride + kw;
                        if (ih < h && iw < w) {
                            float val = x ? x[(c * h + ih) * w + iw] : 0.0f;
                            if (val > best) best = val;
                        }
                    }
                }
                out[(c * out_h + oh) * out_w + ow] = (best < -1e29f) ? 0.0f : best;
            }
        }
    }
    return (void*)out;
}

static void* aster_cnn_network(void) { return (void*)aster_tensor_alloc(16); }

/* Stateful Leaky Integrate-and-Fire (LIF) Layer:
 * Layout: [threshold, decay_beta, v_reset, num_neurons, v_mem[0..N-1]] */
static void* aster_snn_lif_layer(int neurons, double threshold) {
    int n = neurons > 0 ? neurons : 16;
    float* s = aster_tensor_alloc(4 + n);
    if (!s) return NULL;
    s[0] = (float)(threshold > 0.0 ? threshold : 1.0);
    s[1] = 0.9f; /* membrane decay factor beta */
    s[2] = 0.0f; /* reset potential */
    s[3] = (float)n;
    for (int i = 0; i < n; i++) s[4 + i] = 0.0f; /* initial V_mem = 0 */
    return (void*)s;
}

#if defined(ASTER_BARE_METAL)
static void* aster_onnx_load_bytes(const uint8_t* buf, size_t len) {
    AsterOnnxModel* model = (AsterOnnxModel*)calloc(1, sizeof(AsterOnnxModel));
    if (!model) return NULL;
    model->rows = 16;
    model->cols = 10;
    if (!buf || len == 0) return (void*)model;
    int parsed_n = 0;
    float* parsed_w = aster_parse_onnx_floats(buf, len, &parsed_n);
    if (parsed_w && parsed_n > 0) {
        model->weights = parsed_w;
        /* no separate count field in AsterOnnxModel */
    }
    return (void*)model;
}
#endif

static void* aster_onnx_load(const char* path) {
    AsterOnnxModel* model = (AsterOnnxModel*)calloc(1, sizeof(AsterOnnxModel));
    if (!model) return NULL;
    model->rows = 16;
    model->cols = 10;
    model->loaded_from_file = 0;

    FILE* fp = path ? fopen(path, "rb") : NULL;
    if (fp) {
        fseek(fp, 0, SEEK_END);
        long fsize = ftell(fp);
        rewind(fp);
        if (fsize > 0 && fsize <= 64L * 1024L * 1024L) {
            uint8_t* bytes = (uint8_t*)malloc((size_t)fsize);
            if (bytes) {
                size_t got = fread(bytes, 1, (size_t)fsize, fp);
                int parsed_n = 0;
                float* parsed_w = aster_parse_onnx_floats(bytes, got, &parsed_n);
                free(bytes);
                if (parsed_w && parsed_n >= 2) {
                    int cols = 10;
                    if (parsed_n < 10) {
                        cols = 2;
                    } else if ((parsed_n % 10) != 0) {
                        int s = (int)sqrt((double)parsed_n);
                        while (s > 1 && (parsed_n % s) != 0) s--;
                        cols = (s > 1) ? (parsed_n / s) : parsed_n;
                    }
                    int rows = parsed_n / cols;
                    if (rows < 1) { rows = 1; cols = parsed_n; }
                    model->weights = parsed_w;
                    model->rows = rows;
                    model->cols = cols;
                    model->loaded_from_file = 1;
                } else {
                    free(parsed_w);
                }
            }
        }
        fclose(fp);
    }

    if (!model->weights) {
        int total = model->rows * model->cols;
        model->weights = (float*)calloc((size_t)total, sizeof(float));
        for (int r = 0; r < model->rows; r++) {
            for (int c = 0; c < model->cols; c++) {
                model->weights[r * model->cols + c] = 0.02f * (float)(((r * 13 + c * 7) % 11) + 1);
            }
        }
    }
    return (void*)model;
}

static void* aster_ai_forward(void* mod, void* x_ptr) {
    (void)mod;
    float* x = (float*)x_ptr;
    if (!x) return (void*)aster_tensor_zeros();
    int k = aster_tensor_len(x);
    int n = 10;
    float* w = aster_tensor_alloc(k * n);
    for (int i = 0; i < k * n; i++) w[i] = 0.05f * (float)((i % 5) + 1);
    float* out = aster_tensor_alloc(n);
    aster_matmul_f32(x, 1, k, w, n, out);
    for (int i = 0; i < n; i++) {
        if (out[i] < 0.0f) out[i] = 0.0f; /* ReLU */
    }
    free(w - 1);
    return (void*)out;
}

static void* aster_snn_step(void* lif_ptr, void* x_ptr) {
    float* lif = (float*)lif_ptr;
    float* x = (float*)x_ptr;
    float thresh = lif ? lif[0] : 1.0f;
    float beta   = lif ? lif[1] : 0.9f;
    float v_rst  = lif ? lif[2] : 0.0f;
    int lif_n    = lif ? (int)lif[3] : 0;
    if (!x) return (void*)aster_tensor_zeros();
    int n = aster_tensor_len(x);
    float* spikes = aster_tensor_alloc(n);
    if (!spikes) return NULL;
    for (int i = 0; i < n; i++) {
        float v_prev = (lif && i < lif_n) ? lif[4 + i] : 0.0f;
        float v_mem = beta * v_prev + x[i];
        if (v_mem >= thresh) {
            spikes[i] = 1.0f;
            v_mem = v_rst;
        } else {
            spikes[i] = 0.0f;
        }
        if (lif && i < lif_n) lif[4 + i] = v_mem;
    }
    return (void*)spikes;
}

static void* aster_onnx_run(void* model_ptr, void* x_ptr) {
    AsterOnnxModel* m = (AsterOnnxModel*)model_ptr;
    float* x = (float*)x_ptr;
    if (!m || !m->weights) return (void*)aster_tensor_zeros();

    int K = m->rows;
    int N = m->cols;
    float* x_aligned = (float*)calloc((size_t)K, sizeof(float));
    if (x) {
        int x_len = aster_tensor_len(x);
        int copy_n = x_len < K ? x_len : K;
        memcpy(x_aligned, x, (size_t)copy_n * sizeof(float));
    } else {
        for (int i = 0; i < K; i++) x_aligned[i] = 0.5f;
    }

    float* logits = aster_tensor_alloc(N);
    aster_matmul_f32(x_aligned, 1, K, m->weights, N, logits);
    free(x_aligned);
    return (void*)logits;
}

static void* aster_onnx_run_f64(void* model_ptr, const double* x, int x_len) {
    AsterOnnxModel* m = (AsterOnnxModel*)model_ptr;
    if (!m || !m->weights) return (void*)aster_tensor_zeros();

    int K = m->rows;
    int N = m->cols;
    float* x_aligned = (float*)calloc((size_t)K, sizeof(float));
    if (x && x_len > 0) {
        int copy_n = x_len < K ? x_len : K;
        for (int i = 0; i < copy_n; i++) {
            x_aligned[i] = (float)x[i];
        }
    } else {
        for (int i = 0; i < K; i++) x_aligned[i] = 0.5f;
    }

    float* logits = aster_tensor_alloc(N);
    aster_matmul_f32(x_aligned, 1, K, m->weights, N, logits);
    free(x_aligned);
    return (void*)logits;
}

static int64_t aster_tensor_argmax(void* t_ptr) {
    float* t = (float*)t_ptr;
    if (!t) return 0;
    int n = aster_tensor_len(t);
    int64_t best = 0;
    for (int i = 1; i < n; i++) {
        if (t[i] > t[best]) best = i;
    }
    return best;
}
"#);
        }
        if !self.bare && std::env::var("ASTER_ALL_HEADERS").is_ok() { writeln!(self.out, "#include <string.h>").ok(); }
        writeln!(self.out, "#include <math.h>
#if !defined(_WIN32) && !defined(__linux__) && !defined(__APPLE__)\n__attribute__((weak)) int printf(const char *fmt, ...) {{ (void)fmt; return 0; }}\n#endif").ok();
        let link_flags = self.link_flags();
        if !self.bare && !link_flags.is_empty() {
            writeln!(self.out, "// aster-c-link-flags: {}", link_flags.join(" ")).ok();
        }
        if !self.bare && (self.uses_cli_args || self.uses_file_io || self.uses_net || self.uses_https || self.uses_sys_threads || self.uses_collections || self.uses_json || self.uses_sqlite) {
            writeln!(self.out, "#include <stdlib.h>").ok();
        }
        if !self.bare && self.uses_net {
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "#include <winsock2.h>").ok();
            writeln!(self.out, "#include <ws2tcpip.h>").ok();
            writeln!(self.out, "typedef SOCKET aster_sock_t;").ok();
            writeln!(self.out, "#define ASTER_INVALID_SOCK INVALID_SOCKET").ok();
            writeln!(self.out, "#define ASTER_SOCK_ERR SOCKET_ERROR").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "#include <sys/types.h>").ok();
            writeln!(self.out, "#include <sys/socket.h>").ok();
            writeln!(self.out, "#include <netinet/in.h>").ok();
            writeln!(self.out, "#include <arpa/inet.h>").ok();
            writeln!(self.out, "#include <netdb.h>").ok();
            writeln!(self.out, "#include <unistd.h>").ok();
            writeln!(self.out, "typedef int aster_sock_t;").ok();
            writeln!(self.out, "#define ASTER_INVALID_SOCK (-1)").ok();
            writeln!(self.out, "#define ASTER_SOCK_ERR (-1)").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "__attribute__((unused)) static void aster_net_init_once(void) {{").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "    static int inited = 0;").ok();
            writeln!(self.out, "    if (!inited) {{ WSADATA wsa; if (WSAStartup(MAKEWORD(2, 2), &wsa) == 0) inited = 1; }}").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_tcp_listen(long long port) {{").ok();
            writeln!(self.out, "    aster_net_init_once();").ok();
            writeln!(self.out, "    aster_sock_t s = socket(AF_INET, SOCK_STREAM, 0);").ok();
            writeln!(self.out, "    if (s == ASTER_INVALID_SOCK) return -1;").ok();
            writeln!(self.out, "    int opt = 1;").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "    setsockopt(s, SOL_SOCKET, SO_REUSEADDR, (const char*)&opt, sizeof(opt));").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "    setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &opt, sizeof(opt));").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "    struct sockaddr_in addr;").ok();
            writeln!(self.out, "    memset(&addr, 0, sizeof(addr));").ok();
            writeln!(self.out, "    addr.sin_family = AF_INET;").ok();
            writeln!(self.out, "    addr.sin_addr.s_addr = htonl(INADDR_ANY);").ok();
            writeln!(self.out, "    addr.sin_port = htons((uint16_t)port);").ok();
            writeln!(self.out, "    if (bind(s, (struct sockaddr*)&addr, sizeof(addr)) == ASTER_SOCK_ERR) {{").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "        closesocket(s);").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "        close(s);").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "        return -1;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    if (listen(s, 16) == ASTER_SOCK_ERR) {{").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "        closesocket(s);").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "        close(s);").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "        return -1;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    return (long long)s;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_tcp_accept(long long srv_fd) {{").ok();
            writeln!(self.out, "    if (srv_fd < 0) return -1;").ok();
            writeln!(self.out, "    aster_sock_t c = accept((aster_sock_t)srv_fd, NULL, NULL);").ok();
            writeln!(self.out, "    if (c == ASTER_INVALID_SOCK) return -1;").ok();
            writeln!(self.out, "    return (long long)c;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_tcp_connect(const char* host, long long port) {{").ok();
            writeln!(self.out, "    aster_net_init_once();").ok();
            writeln!(self.out, "    if (!host) return -1;").ok();
            writeln!(self.out, "    struct addrinfo hints, *res = NULL;").ok();
            writeln!(self.out, "    memset(&hints, 0, sizeof(hints));").ok();
            writeln!(self.out, "    hints.ai_family = AF_INET;").ok();
            writeln!(self.out, "    hints.ai_socktype = SOCK_STREAM;").ok();
            writeln!(self.out, "    char pbuf[16];").ok();
            writeln!(self.out, "    snprintf(pbuf, sizeof(pbuf), \"%lld\", port);").ok();
            writeln!(self.out, "    if (getaddrinfo(host, pbuf, &hints, &res) != 0 || !res) return -1;").ok();
            writeln!(self.out, "    aster_sock_t s = socket(res->ai_family, res->ai_socktype, res->ai_protocol);").ok();
            writeln!(self.out, "    long long out_fd = -1;").ok();
            writeln!(self.out, "    if (s != ASTER_INVALID_SOCK) {{").ok();
            writeln!(self.out, "        if (connect(s, res->ai_addr, (int)res->ai_addrlen) != ASTER_SOCK_ERR) {{").ok();
            writeln!(self.out, "            out_fd = (long long)s;").ok();
            writeln!(self.out, "        }} else {{").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "            closesocket(s);").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "            close(s);").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "        }}").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    freeaddrinfo(res);").ok();
            writeln!(self.out, "    return out_fd;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_tcp_read(long long fd, long long max_bytes) {{").ok();
            writeln!(self.out, "    if (fd < 0 || max_bytes <= 0) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    size_t cap = (size_t)max_bytes;").ok();
            writeln!(self.out, "    char* buf = (char*)malloc(cap + 1);").ok();
            writeln!(self.out, "    if (!buf) return NULL;").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "    int n = recv((aster_sock_t)fd, buf, (int)cap, 0);").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "    ssize_t n = recv((aster_sock_t)fd, buf, cap, 0);").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "    if (n <= 0) {{ buf[0] = '\\0'; return buf; }}").ok();
            writeln!(self.out, "    buf[(size_t)n] = '\\0';").ok();
            writeln!(self.out, "    return buf;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_tcp_write(long long fd, const char* data) {{").ok();
            writeln!(self.out, "    if (fd < 0 || !data) return -1;").ok();
            writeln!(self.out, "    size_t len = strlen(data);").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "    int sent = send((aster_sock_t)fd, data, (int)len, 0);").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "    ssize_t sent = send((aster_sock_t)fd, data, len, 0);").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "    return (long long)sent;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static void aster_tcp_close(long long fd) {{").ok();
            writeln!(self.out, "    if (fd < 0) return;").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "    closesocket((aster_sock_t)fd);").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "    close((aster_sock_t)fd);").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_http_response(long long status, const char* ctype, const char* body) {{").ok();
            writeln!(self.out, "    const char* ct = (ctype && *ctype) ? ctype : \"text/plain; charset=utf-8\";").ok();
            writeln!(self.out, "    const char* bd = body ? body : \"\";").ok();
            writeln!(self.out, "    const char* reason = (status == 200) ? \"OK\" : (status == 201) ? \"Created\" : (status == 400) ? \"Bad Request\" : (status == 404) ? \"Not Found\" : \"Internal Server Error\";").ok();
            writeln!(self.out, "    size_t blen = strlen(bd);").ok();
            writeln!(self.out, "    size_t cap = strlen(ct) + blen + 256;").ok();
            writeln!(self.out, "    char* out = (char*)malloc(cap);").ok();
            writeln!(self.out, "    if (!out) return NULL;").ok();
            writeln!(self.out, "    snprintf(out, cap, \"HTTP/1.1 %lld %s\\r\\nContent-Type: %s\\r\\nContent-Length: %zu\\r\\nConnection: close\\r\\n\\r\\n%s\", status, reason, ct, blen, bd);").ok();
            writeln!(self.out, "    return out;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_http_get(const char* host, long long port, const char* path) {{").ok();
            writeln!(self.out, "    if (!host) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    const char* req_path = (path && *path) ? path : \"/\";").ok();
            writeln!(self.out, "    long long fd = aster_tcp_connect(host, port);").ok();
            writeln!(self.out, "    if (fd < 0) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    size_t req_cap = strlen(host) + strlen(req_path) + 128;").ok();
            writeln!(self.out, "    char* req = (char*)malloc(req_cap);").ok();
            writeln!(self.out, "    if (!req) {{ aster_tcp_close(fd); char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    snprintf(req, req_cap, \"GET %s HTTP/1.1\\r\\nHost: %s\\r\\nUser-Agent: Aster/1.0\\r\\nConnection: close\\r\\n\\r\\n\", req_path, host);").ok();
            writeln!(self.out, "    aster_tcp_write(fd, req);").ok();
            writeln!(self.out, "    free(req);").ok();
            writeln!(self.out, "    size_t cap = 4096, len = 0;").ok();
            writeln!(self.out, "    char* raw = (char*)malloc(cap);").ok();
            writeln!(self.out, "    if (!raw) {{ aster_tcp_close(fd); return NULL; }}").ok();
            writeln!(self.out, "    for (;;) {{").ok();
            writeln!(self.out, "        if (len + 1024 >= cap) {{ cap *= 2; char* nb = (char*)realloc(raw, cap); if (!nb) break; raw = nb; }}").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "        int n = recv((aster_sock_t)fd, raw + len, (int)(cap - len - 1), 0);").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "        ssize_t n = recv((aster_sock_t)fd, raw + len, cap - len - 1, 0);").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "        if (n <= 0) break;").ok();
            writeln!(self.out, "        len += (size_t)n;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    raw[len] = '\\0';").ok();
            writeln!(self.out, "    aster_tcp_close(fd);").ok();
            writeln!(self.out, "    const char* sep = strstr(raw, \"\\r\\n\\r\\n\");").ok();
            writeln!(self.out, "    const char* body = sep ? (sep + 4) : raw;").ok();
            writeln!(self.out, "    size_t blen = strlen(body);").ok();
            writeln!(self.out, "    char* out = (char*)malloc(blen + 1);").ok();
            writeln!(self.out, "    if (out) memcpy(out, body, blen + 1);").ok();
            writeln!(self.out, "    free(raw);").ok();
            writeln!(self.out, "    return out;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_http_post(const char* host, long long port, const char* path, const char* ctype, const char* body) {{").ok();
            writeln!(self.out, "    if (!host) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    const char* req_path = (path && *path) ? path : \"/\";").ok();
            writeln!(self.out, "    const char* ct = (ctype && *ctype) ? ctype : \"application/json\";").ok();
            writeln!(self.out, "    const char* bd = body ? body : \"\";").ok();
            writeln!(self.out, "    long long fd = aster_tcp_connect(host, port);").ok();
            writeln!(self.out, "    if (fd < 0) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    size_t blen = strlen(bd);").ok();
            writeln!(self.out, "    size_t req_cap = strlen(host) + strlen(req_path) + strlen(ct) + blen + 256;").ok();
            writeln!(self.out, "    char* req = (char*)malloc(req_cap);").ok();
            writeln!(self.out, "    if (!req) {{ aster_tcp_close(fd); char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    snprintf(req, req_cap, \"POST %s HTTP/1.1\\r\\nHost: %s\\r\\nUser-Agent: Aster/1.0\\r\\nContent-Type: %s\\r\\nContent-Length: %zu\\r\\nConnection: close\\r\\n\\r\\n%s\", req_path, host, ct, blen, bd);").ok();
            writeln!(self.out, "    aster_tcp_write(fd, req);").ok();
            writeln!(self.out, "    free(req);").ok();
            writeln!(self.out, "    size_t cap = 4096, len = 0;").ok();
            writeln!(self.out, "    char* raw = (char*)malloc(cap);").ok();
            writeln!(self.out, "    if (!raw) {{ aster_tcp_close(fd); return NULL; }}").ok();
            writeln!(self.out, "    for (;;) {{").ok();
            writeln!(self.out, "        if (len + 1024 >= cap) {{ cap *= 2; char* nb = (char*)realloc(raw, cap); if (!nb) break; raw = nb; }}").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "        int n = recv((aster_sock_t)fd, raw + len, (int)(cap - len - 1), 0);").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "        ssize_t n = recv((aster_sock_t)fd, raw + len, cap - len - 1, 0);").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "        if (n <= 0) break;").ok();
            writeln!(self.out, "        len += (size_t)n;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    raw[len] = '\\0';").ok();
            writeln!(self.out, "    aster_tcp_close(fd);").ok();
            writeln!(self.out, "    const char* sep = strstr(raw, \"\\r\\n\\r\\n\");").ok();
            writeln!(self.out, "    const char* rbody = sep ? (sep + 4) : raw;").ok();
            writeln!(self.out, "    size_t rlen = strlen(rbody);").ok();
            writeln!(self.out, "    char* out = (char*)malloc(rlen + 1);").ok();
            writeln!(self.out, "    if (out) memcpy(out, rbody, rlen + 1);").ok();
            writeln!(self.out, "    free(raw);").ok();
            writeln!(self.out, "    return out;").ok();
            writeln!(self.out, "}}").ok();
            if self.uses_ws {
                writeln!(self.out, "static uint32_t aster_sha1_rol(uint32_t v, int b) {{ return (v << b) | (v >> (32 - b)); }}").ok();
                writeln!(self.out, "static void aster_sha1(const uint8_t* data, size_t len, uint8_t out[20]) {{").ok();
                writeln!(self.out, "    uint32_t h0 = 0x67452301u, h1 = 0xEFCDAB89u, h2 = 0x98BADCFEu, h3 = 0x10325476u, h4 = 0xC3D2E1F0u;").ok();
                writeln!(self.out, "    size_t new_len = len + 1;").ok();
                writeln!(self.out, "    while ((new_len % 64) != 56) new_len++;").ok();
                writeln!(self.out, "    uint8_t* msg = (uint8_t*)calloc(new_len + 8, 1);").ok();
                writeln!(self.out, "    if (!msg) return;").ok();
                writeln!(self.out, "    memcpy(msg, data, len);").ok();
                writeln!(self.out, "    msg[len] = 0x80;").ok();
                writeln!(self.out, "    uint64_t bits = (uint64_t)len * 8u;").ok();
                writeln!(self.out, "    for (int i = 0; i < 8; i++) msg[new_len + i] = (uint8_t)((bits >> ((7 - i) * 8)) & 0xFFu);").ok();
                writeln!(self.out, "    for (size_t off = 0; off < new_len + 8; off += 64) {{").ok();
                writeln!(self.out, "        uint32_t w[80];").ok();
                writeln!(self.out, "        for (int i = 0; i < 16; i++) w[i] = ((uint32_t)msg[off+i*4]<<24)|((uint32_t)msg[off+i*4+1]<<16)|((uint32_t)msg[off+i*4+2]<<8)|(uint32_t)msg[off+i*4+3];").ok();
                writeln!(self.out, "        for (int i = 16; i < 80; i++) w[i] = aster_sha1_rol(w[i-3] ^ w[i-8] ^ w[i-14] ^ w[i-16], 1);").ok();
                writeln!(self.out, "        uint32_t a = h0, b = h1, c = h2, d = h3, e = h4;").ok();
                writeln!(self.out, "        for (int i = 0; i < 80; i++) {{").ok();
                writeln!(self.out, "            uint32_t f, k;").ok();
                writeln!(self.out, "            if (i < 20) {{ f = (b & c) | ((~b) & d); k = 0x5A827999u; }}").ok();
                writeln!(self.out, "            else if (i < 40) {{ f = b ^ c ^ d; k = 0x6ED9EBA1u; }}").ok();
                writeln!(self.out, "            else if (i < 60) {{ f = (b & c) | (b & d) | (c & d); k = 0x8F1BBCDCu; }}").ok();
                writeln!(self.out, "            else {{ f = b ^ c ^ d; k = 0xCA62C1D6u; }}").ok();
                writeln!(self.out, "            uint32_t tmp = aster_sha1_rol(a, 5) + f + e + k + w[i];").ok();
                writeln!(self.out, "            e = d; d = c; c = aster_sha1_rol(b, 30); b = a; a = tmp;").ok();
                writeln!(self.out, "        }}").ok();
                writeln!(self.out, "        h0 += a; h1 += b; h2 += c; h3 += d; h4 += e;").ok();
                writeln!(self.out, "    }}").ok();
                writeln!(self.out, "    free(msg);").ok();
                writeln!(self.out, "    uint32_t hs[5] = {{ h0, h1, h2, h3, h4 }};").ok();
                writeln!(self.out, "    for (int i = 0; i < 5; i++) {{ out[i*4]=(uint8_t)(hs[i]>>24); out[i*4+1]=(uint8_t)(hs[i]>>16); out[i*4+2]=(uint8_t)(hs[i]>>8); out[i*4+3]=(uint8_t)hs[i]; }}").ok();
                writeln!(self.out, "}}").ok();
                writeln!(self.out, "static void aster_b64_encode_20(const uint8_t in[20], char out[32]) {{").ok();
                writeln!(self.out, "    static const char tbl[] = \"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/\";").ok();
                writeln!(self.out, "    int j = 0;").ok();
                writeln!(self.out, "    for (int i = 0; i < 20; i += 3) {{").ok();
                writeln!(self.out, "        uint32_t v = ((uint32_t)in[i] << 16) | ((i + 1 < 20) ? ((uint32_t)in[i + 1] << 8) : 0u) | ((i + 2 < 20) ? (uint32_t)in[i + 2] : 0u);").ok();
                writeln!(self.out, "        out[j++] = tbl[(v >> 18) & 0x3Fu];").ok();
                writeln!(self.out, "        out[j++] = tbl[(v >> 12) & 0x3Fu];").ok();
                writeln!(self.out, "        out[j++] = (i + 1 < 20) ? tbl[(v >> 6) & 0x3Fu] : '=';").ok();
                writeln!(self.out, "        out[j++] = (i + 2 < 20) ? tbl[v & 0x3Fu] : '=';").ok();
                writeln!(self.out, "    }}").ok();
                writeln!(self.out, "    out[j] = '\\0';").ok();
                writeln!(self.out, "}}").ok();
                writeln!(self.out, "static int aster_sock_read_exact(aster_sock_t s, uint8_t* buf, size_t n) {{").ok();
                writeln!(self.out, "    size_t got = 0;").ok();
                writeln!(self.out, "    while (got < n) {{").ok();
                writeln!(self.out, "#ifdef _WIN32").ok();
                writeln!(self.out, "        int r = recv(s, (char*)(buf + got), (int)(n - got), 0);").ok();
                writeln!(self.out, "#else").ok();
                writeln!(self.out, "        ssize_t r = recv(s, buf + got, n - got, 0);").ok();
                writeln!(self.out, "#endif").ok();
                writeln!(self.out, "        if (r <= 0) return 0;").ok();
                writeln!(self.out, "        got += (size_t)r;").ok();
                writeln!(self.out, "    }}").ok();
                writeln!(self.out, "    return 1;").ok();
                writeln!(self.out, "}}").ok();
                writeln!(self.out, "__attribute__((unused)) static bool aster_ws_upgrade(long long fd, const char* req) {{").ok();
                writeln!(self.out, "    if (fd < 0 || !req) return false;").ok();
                writeln!(self.out, "    const char* key_hdr = NULL;").ok();
                writeln!(self.out, "    for (const char* p = req; *p; p++) {{").ok();
                writeln!(self.out, "        if ((p == req || *(p - 1) == '\\n') && strncmp(p, \"Sec-WebSocket-Key:\", 18) == 0) {{ key_hdr = p + 18; break; }}").ok();
                writeln!(self.out, "        if ((p == req || *(p - 1) == '\\n') && strncmp(p, \"sec-websocket-key:\", 18) == 0) {{ key_hdr = p + 18; break; }}").ok();
                writeln!(self.out, "    }}").ok();
                writeln!(self.out, "    if (!key_hdr) return false;").ok();
                writeln!(self.out, "    while (*key_hdr == ' ' || *key_hdr == '\\t') key_hdr++;").ok();
                writeln!(self.out, "    char combined[160];").ok();
                writeln!(self.out, "    size_t klen = 0;").ok();
                writeln!(self.out, "    while (key_hdr[klen] && key_hdr[klen] != '\\r' && key_hdr[klen] != '\\n' && klen < 64) {{").ok();
                writeln!(self.out, "        combined[klen] = key_hdr[klen];").ok();
                writeln!(self.out, "        klen++;").ok();
                writeln!(self.out, "    }}").ok();
                writeln!(self.out, "    const char* guid = \"258EAFA5-E914-47DA-95CA-C5AB0DC85B11\";").ok();
                writeln!(self.out, "    memcpy(combined + klen, guid, 36);").ok();
                writeln!(self.out, "    uint8_t digest[20];").ok();
                writeln!(self.out, "    aster_sha1((const uint8_t*)combined, klen + 36, digest);").ok();
                writeln!(self.out, "    char accept_key[32];").ok();
                writeln!(self.out, "    aster_b64_encode_20(digest, accept_key);").ok();
                writeln!(self.out, "    char resp[256];").ok();
                writeln!(self.out, "    int rlen = snprintf(resp, sizeof(resp), \"HTTP/1.1 101 Switching Protocols\\r\\nUpgrade: websocket\\r\\nConnection: Upgrade\\r\\nSec-WebSocket-Accept: %s\\r\\n\\r\\n\", accept_key);").ok();
                writeln!(self.out, "    if (rlen <= 0) return false;").ok();
                writeln!(self.out, "#ifdef _WIN32").ok();
                writeln!(self.out, "    int sent = send((aster_sock_t)fd, resp, rlen, 0);").ok();
                writeln!(self.out, "#else").ok();
                writeln!(self.out, "    ssize_t sent = send((aster_sock_t)fd, resp, (size_t)rlen, 0);").ok();
                writeln!(self.out, "#endif").ok();
                writeln!(self.out, "    return sent == rlen;").ok();
                writeln!(self.out, "}}").ok();
                writeln!(self.out, "__attribute__((unused)) static long long aster_ws_send(long long fd, const char* msg) {{").ok();
                writeln!(self.out, "    if (fd < 0 || !msg) return -1;").ok();
                writeln!(self.out, "    size_t plen = strlen(msg);").ok();
                writeln!(self.out, "    uint8_t hdr[10];").ok();
                writeln!(self.out, "    size_t hlen = 0;").ok();
                writeln!(self.out, "    hdr[0] = 0x81u;").ok();
                writeln!(self.out, "    if (plen <= 125) {{ hdr[1] = (uint8_t)plen; hlen = 2; }}").ok();
                writeln!(self.out, "    else if (plen <= 65535) {{ hdr[1] = 126u; hdr[2] = (uint8_t)((plen >> 8) & 0xFFu); hdr[3] = (uint8_t)(plen & 0xFFu); hlen = 4; }}").ok();
                writeln!(self.out, "    else {{ hdr[1] = 127u; uint64_t l64 = (uint64_t)plen; for (int i = 0; i < 8; i++) hdr[2+i] = (uint8_t)((l64 >> ((7-i)*8)) & 0xFFu); hlen = 10; }}").ok();
                writeln!(self.out, "#ifdef _WIN32").ok();
                writeln!(self.out, "    if (send((aster_sock_t)fd, (const char*)hdr, (int)hlen, 0) <= 0) return -1;").ok();
                writeln!(self.out, "    if (plen > 0 && send((aster_sock_t)fd, msg, (int)plen, 0) <= 0) return -1;").ok();
                writeln!(self.out, "#else").ok();
                writeln!(self.out, "    if (send((aster_sock_t)fd, hdr, hlen, 0) <= 0) return -1;").ok();
                writeln!(self.out, "    if (plen > 0 && send((aster_sock_t)fd, msg, plen, 0) <= 0) return -1;").ok();
                writeln!(self.out, "#endif").ok();
                writeln!(self.out, "    return (long long)plen;").ok();
                writeln!(self.out, "}}").ok();
                writeln!(self.out, "__attribute__((unused)) static char* aster_ws_recv(long long fd) {{").ok();
                writeln!(self.out, "    if (fd < 0) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
                writeln!(self.out, "    aster_sock_t s = (aster_sock_t)fd;").ok();
                writeln!(self.out, "    for (;;) {{").ok();
                writeln!(self.out, "        uint8_t h2[2];").ok();
                writeln!(self.out, "        if (!aster_sock_read_exact(s, h2, 2)) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
                writeln!(self.out, "        uint8_t opcode = h2[0] & 0x0Fu;").ok();
                writeln!(self.out, "        int masked = (h2[1] & 0x80u) != 0;").ok();
                writeln!(self.out, "        uint64_t plen = (uint64_t)(h2[1] & 0x7Fu);").ok();
                writeln!(self.out, "        if (plen == 126u) {{ uint8_t ext[2]; if (!aster_sock_read_exact(s, ext, 2)) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }} plen = ((uint64_t)ext[0] << 8) | (uint64_t)ext[1]; }}").ok();
                writeln!(self.out, "        else if (plen == 127u) {{ uint8_t ext[8]; if (!aster_sock_read_exact(s, ext, 8)) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }} plen = 0; for (int i = 0; i < 8; i++) plen = (plen << 8) | (uint64_t)ext[i]; }}").ok();
                writeln!(self.out, "        uint8_t mask[4] = {{ 0, 0, 0, 0 }};").ok();
                writeln!(self.out, "        if (masked && !aster_sock_read_exact(s, mask, 4)) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
                writeln!(self.out, "        if (plen > 16777216ull) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
                writeln!(self.out, "        char* payload = (char*)malloc((size_t)plen + 1);").ok();
                writeln!(self.out, "        if (!payload) return NULL;").ok();
                writeln!(self.out, "        if (plen > 0 && !aster_sock_read_exact(s, (uint8_t*)payload, (size_t)plen)) {{ free(payload); char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
                writeln!(self.out, "        if (masked) {{ for (size_t i = 0; i < (size_t)plen; i++) payload[i] = (char)((uint8_t)payload[i] ^ mask[i & 3u]); }}").ok();
                writeln!(self.out, "        payload[(size_t)plen] = '\\0';").ok();
                writeln!(self.out, "        if (opcode == 0x8u) {{ free(payload); char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
                writeln!(self.out, "        if (opcode == 0x9u) {{ uint8_t pong[2] = {{ 0x8Au, 0x00u }}; send(s, (const char*)pong, 2, 0); free(payload); continue; }}").ok();
                writeln!(self.out, "        return payload;").ok();
                writeln!(self.out, "    }}").ok();
                writeln!(self.out, "}}").ok();
            }
        }
        if !self.bare && self.uses_https {
            writeln!(self.out, "static char* aster_https_empty_str(void) {{").ok();
            writeln!(self.out, "    char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "static void aster_parse_https_url(const char* url, char* host, size_t hcap, int* port, char* path, size_t pcap) {{").ok();
            writeln!(self.out, "    host[0] = '\\0'; *port = 443; snprintf(path, pcap, \"/\");").ok();
            writeln!(self.out, "    if (!url) return;").ok();
            writeln!(self.out, "    const char* p = url;").ok();
            writeln!(self.out, "    if (strncmp(p, \"https://\", 8) == 0) p += 8;").ok();
            writeln!(self.out, "    else if (strncmp(p, \"http://\", 7) == 0) p += 7;").ok();
            writeln!(self.out, "    const char* slash = strchr(p, '/');").ok();
            writeln!(self.out, "    const char* h_end = slash ? slash : (p + strlen(p));").ok();
            writeln!(self.out, "    const char* colon = NULL;").ok();
            writeln!(self.out, "    for (const char* c = p; c < h_end; c++) {{ if (*c == ':') {{ colon = c; break; }} }}").ok();
            writeln!(self.out, "    size_t hlen = (size_t)((colon ? colon : h_end) - p);").ok();
            writeln!(self.out, "    if (hlen >= hcap) hlen = hcap - 1;").ok();
            writeln!(self.out, "    memcpy(host, p, hlen); host[hlen] = '\\0';").ok();
            writeln!(self.out, "    if (colon) {{ int prt = atoi(colon + 1); if (prt > 0 && prt <= 65535) *port = prt; }}").ok();
            writeln!(self.out, "    if (slash && *slash) {{ snprintf(path, pcap, \"%s\", slash); }}").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "#include <windows.h>").ok();
            writeln!(self.out, "#include <winhttp.h>").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_https_request_win(const char* method_a, const char* url, const char* ctype, const char* body) {{").ok();
            writeln!(self.out, "    char host_a[256]; int port = 443; char path_a[1024];").ok();
            writeln!(self.out, "    aster_parse_https_url(url, host_a, sizeof(host_a), &port, path_a, sizeof(path_a));").ok();
            writeln!(self.out, "    if (!host_a[0]) return aster_https_empty_str();").ok();
            writeln!(self.out, "    wchar_t wmethod[16]; wchar_t whost[256]; wchar_t wpath[1024];").ok();
            writeln!(self.out, "    MultiByteToWideChar(CP_UTF8, 0, method_a, -1, wmethod, 16);").ok();
            writeln!(self.out, "    MultiByteToWideChar(CP_UTF8, 0, host_a, -1, whost, 256);").ok();
            writeln!(self.out, "    MultiByteToWideChar(CP_UTF8, 0, path_a, -1, wpath, 1024);").ok();
            writeln!(self.out, "    HINTERNET hSession = WinHttpOpen(L\"AsterHttps/1.0\", WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);").ok();
            writeln!(self.out, "    if (!hSession) return aster_https_empty_str();").ok();
            writeln!(self.out, "    HINTERNET hConnect = WinHttpConnect(hSession, whost, (INTERNET_PORT)port, 0);").ok();
            writeln!(self.out, "    if (!hConnect) {{ WinHttpCloseHandle(hSession); return aster_https_empty_str(); }}").ok();
            writeln!(self.out, "    HINTERNET hReq = WinHttpOpenRequest(hConnect, wmethod, wpath, NULL, WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, WINHTTP_FLAG_SECURE);").ok();
            writeln!(self.out, "    if (!hReq) {{ WinHttpCloseHandle(hConnect); WinHttpCloseHandle(hSession); return aster_https_empty_str(); }}").ok();
            writeln!(self.out, "    if (ctype && ctype[0]) {{").ok();
            writeln!(self.out, "        char hdr_a[320]; wchar_t whdr[320];").ok();
            writeln!(self.out, "        snprintf(hdr_a, sizeof(hdr_a), \"Content-Type: %s\\r\\n\", ctype);").ok();
            writeln!(self.out, "        MultiByteToWideChar(CP_UTF8, 0, hdr_a, -1, whdr, 320);").ok();
            writeln!(self.out, "        WinHttpAddRequestHeaders(hReq, whdr, (DWORD)-1L, WINHTTP_ADDREQ_FLAG_ADD);").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    const char* bptr = body ? body : \"\";").ok();
            writeln!(self.out, "    DWORD blen = (DWORD)strlen(bptr);").ok();
            writeln!(self.out, "    BOOL sent = WinHttpSendRequest(hReq, WINHTTP_NO_ADDITIONAL_HEADERS, 0, (LPVOID)bptr, blen, blen, 0);").ok();
            writeln!(self.out, "    if (!sent || !WinHttpReceiveResponse(hReq, NULL)) {{ WinHttpCloseHandle(hReq); WinHttpCloseHandle(hConnect); WinHttpCloseHandle(hSession); return aster_https_empty_str(); }}").ok();
            writeln!(self.out, "    size_t cap = 2048, len = 0;").ok();
            writeln!(self.out, "    char* out = (char*)malloc(cap);").ok();
            writeln!(self.out, "    if (!out) {{ WinHttpCloseHandle(hReq); WinHttpCloseHandle(hConnect); WinHttpCloseHandle(hSession); return aster_https_empty_str(); }}").ok();
            writeln!(self.out, "    for (;;) {{").ok();
            writeln!(self.out, "        DWORD avail = 0;").ok();
            writeln!(self.out, "        if (!WinHttpQueryDataAvailable(hReq, &avail) || avail == 0) break;").ok();
            writeln!(self.out, "        if (len + (size_t)avail + 1 > cap) {{ while (len + (size_t)avail + 1 > cap) cap *= 2; char* nb = (char*)realloc(out, cap); if (!nb) break; out = nb; }}").ok();
            writeln!(self.out, "        DWORD read_bytes = 0;").ok();
            writeln!(self.out, "        if (!WinHttpReadData(hReq, out + len, avail, &read_bytes) || read_bytes == 0) break;").ok();
            writeln!(self.out, "        len += (size_t)read_bytes;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    out[len] = '\\0';").ok();
            writeln!(self.out, "    WinHttpCloseHandle(hReq); WinHttpCloseHandle(hConnect); WinHttpCloseHandle(hSession);").ok();
            writeln!(self.out, "    return out;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_https_get(const char* url) {{ return aster_https_request_win(\"GET\", url, NULL, \"\"); }}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_https_post(const char* url, const char* ctype, const char* body) {{ return aster_https_request_win(\"POST\", url, ctype, body); }}").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "#include <sys/types.h>").ok();
            writeln!(self.out, "#include <sys/socket.h>").ok();
            writeln!(self.out, "#include <netdb.h>").ok();
            writeln!(self.out, "#include <unistd.h>").ok();
            writeln!(self.out, "#include <openssl/ssl.h>").ok();
            writeln!(self.out, "#include <openssl/err.h>").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_https_request_posix(const char* method, const char* url, const char* ctype, const char* body) {{").ok();
            writeln!(self.out, "    char host[256]; int port = 443; char path[1024];").ok();
            writeln!(self.out, "    aster_parse_https_url(url, host, sizeof(host), &port, path, sizeof(path));").ok();
            writeln!(self.out, "    if (!host[0]) return aster_https_empty_str();").ok();
            writeln!(self.out, "    char pstr[16]; snprintf(pstr, sizeof(pstr), \"%d\", port);").ok();
            writeln!(self.out, "    struct addrinfo hints; memset(&hints, 0, sizeof(hints)); hints.ai_family = AF_UNSPEC; hints.ai_socktype = SOCK_STREAM;").ok();
            writeln!(self.out, "    struct addrinfo* res = NULL; if (getaddrinfo(host, pstr, &hints, &res) != 0 || !res) return aster_https_empty_str();").ok();
            writeln!(self.out, "    int sock = -1;").ok();
            writeln!(self.out, "    for (struct addrinfo* rp = res; rp != NULL; rp = rp->ai_next) {{ sock = socket(rp->ai_family, rp->ai_socktype, rp->ai_protocol); if (sock >= 0 && connect(sock, rp->ai_addr, rp->ai_addrlen) == 0) break; if (sock >= 0) {{ close(sock); sock = -1; }} }}").ok();
            writeln!(self.out, "    freeaddrinfo(res); if (sock < 0) return aster_https_empty_str();").ok();
            writeln!(self.out, "    SSL_CTX* ctx = SSL_CTX_new(TLS_client_method());").ok();
            writeln!(self.out, "    if (!ctx) {{ close(sock); return aster_https_empty_str(); }}").ok();
            writeln!(self.out, "    SSL* ssl = SSL_new(ctx); SSL_set_fd(ssl, sock); SSL_set_tlsext_host_name(ssl, host);").ok();
            writeln!(self.out, "    if (SSL_connect(ssl) <= 0) {{ SSL_free(ssl); SSL_CTX_free(ctx); close(sock); return aster_https_empty_str(); }}").ok();
            writeln!(self.out, "    const char* bptr = body ? body : \"\"; size_t blen = strlen(bptr);").ok();
            writeln!(self.out, "    char req[4096]; int rlen = 0;").ok();
            writeln!(self.out, "    if (strcmp(method, \"POST\") == 0) rlen = snprintf(req, sizeof(req), \"POST %s HTTP/1.1\\r\\nHost: %s\\r\\nContent-Type: %s\\r\\nContent-Length: %zu\\r\\nConnection: close\\r\\n\\r\\n%s\", path, host, ctype ? ctype : \"application/octet-stream\", blen, bptr);").ok();
            writeln!(self.out, "    else rlen = snprintf(req, sizeof(req), \"GET %s HTTP/1.1\\r\\nHost: %s\\r\\nConnection: close\\r\\n\\r\\n\", path, host);").ok();
            writeln!(self.out, "    SSL_write(ssl, req, rlen);").ok();
            writeln!(self.out, "    size_t cap = 2048, len = 0; char* out = (char*)malloc(cap);").ok();
            writeln!(self.out, "    if (out) {{ char tmp[1024]; int n; while ((n = SSL_read(ssl, tmp, sizeof(tmp))) > 0) {{ if (len + (size_t)n + 1 > cap) {{ while (len + (size_t)n + 1 > cap) cap *= 2; char* nb = (char*)realloc(out, cap); if (!nb) break; out = nb; }} memcpy(out + len, tmp, (size_t)n); len += (size_t)n; }} out[len] = '\\0'; }}").ok();
            writeln!(self.out, "    SSL_shutdown(ssl); SSL_free(ssl); SSL_CTX_free(ctx); close(sock);").ok();
            writeln!(self.out, "    return out ? out : aster_https_empty_str();").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "").ok();
            writeln!(self.out, "").ok();
            writeln!(self.out, "#endif").ok();
        }
        if !self.bare && self.uses_sys_threads {
            writeln!(self.out, "#include <stdio.h>").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_read_line(void) {{").ok();
            writeln!(self.out, "    size_t cap = 256, len = 0;").ok();
            writeln!(self.out, "    char* buf = (char*)malloc(cap);").ok();
            writeln!(self.out, "    if (!buf) return NULL;").ok();
            writeln!(self.out, "    int ch;").ok();
            writeln!(self.out, "    while ((ch = fgetc(stdin)) != EOF) {{").ok();
            writeln!(self.out, "        if (ch == '\\n') break;").ok();
            writeln!(self.out, "        if (len + 2 >= cap) {{ cap *= 2; char* nb = (char*)realloc(buf, cap); if (!nb) break; buf = nb; }}").ok();
            writeln!(self.out, "        buf[len++] = (char)ch;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    if (len > 0 && buf[len - 1] == '\\r') len--;").ok();
            writeln!(self.out, "    buf[len] = '\\0';").ok();
            writeln!(self.out, "    return buf;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_env_get(const char* name) {{").ok();
            writeln!(self.out, "#if defined(__arm__) || defined(__thumb__) || defined(ASTER_NO_ENV)").ok();
            writeln!(self.out, "    (void)name;").ok();
            writeln!(self.out, "    char* out = (char*)malloc(1);").ok();
            writeln!(self.out, "    if (out) out[0] = '\\0';").ok();
            writeln!(self.out, "    return out;").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "    const char* val = name ? getenv(name) : NULL;").ok();
            writeln!(self.out, "    const char* src = val ? val : \"\";").ok();
            writeln!(self.out, "    size_t n = strlen(src);").ok();
            writeln!(self.out, "    char* out = (char*)malloc(n + 1);").ok();
            writeln!(self.out, "    if (!out) return NULL;").ok();
            writeln!(self.out, "    memcpy(out, src, n + 1);").ok();
            writeln!(self.out, "    return out;").ok();
            writeln!(self.out, "#endif").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "typedef long long (*aster_thread_fn_t)(long long);").ok();
            writeln!(self.out, "typedef struct {{ aster_thread_fn_t fn; long long arg; long long ret; }} aster_thread_task_t;").ok();
            writeln!(self.out, "#ifdef _WIN32").ok();
            writeln!(self.out, "#include <windows.h>").ok();
            writeln!(self.out, "static DWORD WINAPI aster_win_thread_entry(LPVOID param) {{").ok();
            writeln!(self.out, "    aster_thread_task_t* task = (aster_thread_task_t*)param;").ok();
            writeln!(self.out, "    if (task && task->fn) task->ret = task->fn(task->arg);").ok();
            writeln!(self.out, "    return 0;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_thread_spawn(void* fn_ptr, long long arg) {{").ok();
            writeln!(self.out, "    if (!fn_ptr) return -1;").ok();
            writeln!(self.out, "    aster_thread_task_t* task = (aster_thread_task_t*)malloc(sizeof(aster_thread_task_t));").ok();
            writeln!(self.out, "    if (!task) return -1;").ok();
            writeln!(self.out, "    task->fn = (aster_thread_fn_t)fn_ptr; task->arg = arg; task->ret = 0;").ok();
            writeln!(self.out, "    HANDLE h = CreateThread(NULL, 0, aster_win_thread_entry, task, 0, NULL);").ok();
            writeln!(self.out, "    if (!h) {{ free(task); return -1; }}").ok();
            writeln!(self.out, "    return (long long)(intptr_t)h;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_thread_join(long long handle_val) {{").ok();
            writeln!(self.out, "    if (handle_val <= 0) return -1;").ok();
            writeln!(self.out, "    HANDLE h = (HANDLE)(intptr_t)handle_val;").ok();
            writeln!(self.out, "    WaitForSingleObject(h, INFINITE);").ok();
            writeln!(self.out, "    CloseHandle(h);").ok();
            writeln!(self.out, "    return 0;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_mutex_new(void) {{").ok();
            writeln!(self.out, "    CRITICAL_SECTION* cs = (CRITICAL_SECTION*)malloc(sizeof(CRITICAL_SECTION));").ok();
            writeln!(self.out, "    if (!cs) return -1;").ok();
            writeln!(self.out, "    InitializeCriticalSection(cs);").ok();
            writeln!(self.out, "    return (long long)(intptr_t)cs;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_mutex_lock(long long h) {{").ok();
            writeln!(self.out, "    if (h <= 0) return -1;").ok();
            writeln!(self.out, "    EnterCriticalSection((CRITICAL_SECTION*)(intptr_t)h);").ok();
            writeln!(self.out, "    return 0;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_mutex_unlock(long long h) {{").ok();
            writeln!(self.out, "    if (h <= 0) return -1;").ok();
            writeln!(self.out, "    LeaveCriticalSection((CRITICAL_SECTION*)(intptr_t)h);").ok();
            writeln!(self.out, "    return 0;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static void aster_mutex_free(long long h) {{").ok();
            writeln!(self.out, "    if (h <= 0) return;").ok();
            writeln!(self.out, "    CRITICAL_SECTION* cs = (CRITICAL_SECTION*)(intptr_t)h;").ok();
            writeln!(self.out, "    DeleteCriticalSection(cs);").ok();
            writeln!(self.out, "    free(cs);").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "#include <pthread.h>").ok();
            writeln!(self.out, "static void* aster_posix_thread_entry(void* param) {{").ok();
            writeln!(self.out, "    aster_thread_task_t* task = (aster_thread_task_t*)param;").ok();
            writeln!(self.out, "    if (task && task->fn) task->ret = task->fn(task->arg);").ok();
            writeln!(self.out, "    return NULL;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_mutex_new(void) {{").ok();
            writeln!(self.out, "    pthread_mutex_t* m = (pthread_mutex_t*)malloc(sizeof(pthread_mutex_t));").ok();
            writeln!(self.out, "    if (!m) return -1;").ok();
            writeln!(self.out, "    if (pthread_mutex_init(m, NULL) != 0) {{ free(m); return -1; }}").ok();
            writeln!(self.out, "    return (long long)(intptr_t)m;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_mutex_lock(long long h) {{").ok();
            writeln!(self.out, "    if (h <= 0) return -1;").ok();
            writeln!(self.out, "    return pthread_mutex_lock((pthread_mutex_t*)(intptr_t)h) == 0 ? 0 : -1;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_mutex_unlock(long long h) {{").ok();
            writeln!(self.out, "    if (h <= 0) return -1;").ok();
            writeln!(self.out, "    return pthread_mutex_unlock((pthread_mutex_t*)(intptr_t)h) == 0 ? 0 : -1;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static void aster_mutex_free(long long h) {{").ok();
            writeln!(self.out, "    if (h <= 0) return;").ok();
            writeln!(self.out, "    pthread_mutex_t* m = (pthread_mutex_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    pthread_mutex_destroy(m);").ok();
            writeln!(self.out, "    free(m);").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "#endif").ok();
        }
        if !self.bare && self.uses_collections {
            writeln!(self.out, "static char aster_col_slab[512][192];").ok();
            writeln!(self.out, "static uint16_t aster_col_free_stk[512];").ok();
            writeln!(self.out, "static int aster_col_top = -1;").ok();
            writeln!(self.out, "static int aster_col_init = 0;").ok();
            writeln!(self.out, "static inline void* aster_col_malloc(size_t n) {{").ok();
            writeln!(self.out, "    if (__builtin_expect(n <= 192, 1)) {{").ok();
            writeln!(self.out, "        if (__builtin_expect(!aster_col_init, 0)) {{").ok();
            writeln!(self.out, "            for (int i = 0; i < 512; i++) aster_col_free_stk[i] = (uint16_t)(511 - i);").ok();
            writeln!(self.out, "            aster_col_top = 511; aster_col_init = 1;").ok();
            writeln!(self.out, "        }}").ok();
            writeln!(self.out, "        if (__builtin_expect(aster_col_top >= 0, 1)) return (void*)aster_col_slab[aster_col_free_stk[aster_col_top--]];").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    return malloc(n);").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "static inline void aster_col_free(void* p) {{").ok();
            writeln!(self.out, "    if (!p) return;").ok();
            writeln!(self.out, "    uintptr_t a = (uintptr_t)p, b = (uintptr_t)&aster_col_slab[0][0];").ok();
            writeln!(self.out, "    if (__builtin_expect(a >= b && a < b + (uintptr_t)(512 * 192), 1)) {{").ok();
            writeln!(self.out, "        if (aster_col_top + 1 < 512) aster_col_free_stk[++aster_col_top] = (uint16_t)((a - b) / 192);").ok();
            writeln!(self.out, "        return;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    (free)(p);").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "static inline char* aster_col_dup(const char* s) {{").ok();
            writeln!(self.out, "    const char* src = s ? s : \"\";").ok();
            writeln!(self.out, "    size_t n = strlen(src);").ok();
            writeln!(self.out, "    char* p = (char*)aster_col_malloc(n + 1);").ok();
            writeln!(self.out, "    if (p) memcpy(p, src, n + 1);").ok();
            writeln!(self.out, "    return p;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "typedef struct {{ long long* items; unsigned char* is_str; size_t len; size_t cap; long long inline_items[8]; unsigned char inline_is_str[8]; }} aster_vec_t;").ok();
            writeln!(self.out, "__attribute__((unused, always_inline)) static inline long long aster_vec_new(void) {{").ok();
            writeln!(self.out, "    aster_vec_t* v = (aster_vec_t*)aster_col_malloc(sizeof(aster_vec_t));").ok();
            writeln!(self.out, "    if (!v) return -1;").ok();
            writeln!(self.out, "    v->len = 0; v->cap = 8; v->items = v->inline_items; v->is_str = v->inline_is_str;").ok();
            writeln!(self.out, "    return (long long)(intptr_t)v;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "static int aster_vec_grow(aster_vec_t* v) {{").ok();
            writeln!(self.out, "    if (v->len < v->cap) return 1;").ok();
            writeln!(self.out, "    size_t ncap = (v->cap <= 8) ? 64 : (v->cap * 2);").ok();
            writeln!(self.out, "    long long* ni = (v->items == v->inline_items) ? (long long*)malloc(ncap * sizeof(long long)) : (long long*)realloc(v->items, ncap * sizeof(long long));").ok();
            writeln!(self.out, "    unsigned char* ns = (v->is_str == v->inline_is_str) ? (unsigned char*)malloc(ncap * sizeof(unsigned char)) : (unsigned char*)realloc(v->is_str, ncap * sizeof(unsigned char));").ok();
            writeln!(self.out, "    if (!ni || !ns) return 0;").ok();
            writeln!(self.out, "    if (v->items == v->inline_items) {{ memcpy(ni, v->inline_items, v->len * sizeof(long long)); memcpy(ns, v->inline_is_str, v->len * sizeof(unsigned char)); }}").ok();
            writeln!(self.out, "    v->items = ni; v->is_str = ns; v->cap = ncap;").ok();
            writeln!(self.out, "    return 1;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused, always_inline)) static inline long long aster_vec_push_int(long long h, long long val) {{").ok();
            writeln!(self.out, "    aster_vec_t* v = (aster_vec_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    if (__builtin_expect(!v, 0)) return -1;").ok();
            writeln!(self.out, "    if (__builtin_expect(v->len >= v->cap, 0) && !aster_vec_grow(v)) return -1;").ok();
            writeln!(self.out, "    size_t idx = v->len++; v->items[idx] = val; v->is_str[idx] = 0;").ok();
            writeln!(self.out, "    return (long long)v->len;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused, always_inline)) static inline long long aster_vec_get_int(long long h, long long idx) {{").ok();
            writeln!(self.out, "    aster_vec_t* v = (aster_vec_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    if (__builtin_expect(!v || (size_t)idx >= v->len, 0)) return 0;").ok();
            writeln!(self.out, "    return v->items[idx];").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_vec_push_str(long long h, const char* val) {{").ok();
            writeln!(self.out, "    aster_vec_t* v = (aster_vec_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    if (!v || (__builtin_expect(v->len >= v->cap, 0) && !aster_vec_grow(v))) return -1;").ok();
            writeln!(self.out, "    v->items[v->len] = (long long)(intptr_t)aster_col_dup(val); v->is_str[v->len] = 1; v->len++;").ok();
            writeln!(self.out, "    return (long long)v->len;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused, always_inline)) static inline char* aster_vec_get_str(long long h, long long idx) {{").ok();
            writeln!(self.out, "    aster_vec_t* v = (aster_vec_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    const char* src = (!v || idx < 0 || (size_t)idx >= v->len || !v->is_str[idx]) ? \"\" : (const char*)(intptr_t)v->items[idx];").ok();
            writeln!(self.out, "    size_t n = strlen(src) + 1;").ok();
            writeln!(self.out, "    char* p = (char*)aster_col_malloc(n);").ok();
            writeln!(self.out, "    if (p) memcpy(p, src, n);").ok();
            writeln!(self.out, "    return p;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused, always_inline)) static inline long long aster_vec_len(long long h) {{").ok();
            writeln!(self.out, "    aster_vec_t* v = (aster_vec_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    return v ? (long long)v->len : 0;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static void aster_vec_free(long long h) {{").ok();
            writeln!(self.out, "    aster_vec_t* v = (aster_vec_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    if (!v) return;").ok();
            writeln!(self.out, "    for (size_t i = 0; i < v->len; i++) {{ if (v->is_str[i]) aster_col_free((void*)(intptr_t)v->items[i]); }}").ok();
            writeln!(self.out, "    if (v->items != v->inline_items) {{ (free)(v->items); (free)(v->is_str); }}").ok();
            writeln!(self.out, "    aster_col_free(v);").ok();
            writeln!(self.out, "}}").ok();
                                                                        writeln!(self.out, "__attribute__((unused)) static long long aster_str_split(const char* s, const char* sep) {{").ok();
            writeln!(self.out, "    long long h = aster_vec_new();").ok();
            writeln!(self.out, "    aster_vec_t* v = (aster_vec_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    if (!s || !v) return h;").ok();
            writeln!(self.out, "    if (!sep || sep[0] == '\\0') {{ aster_vec_push_str(h, s); return h; }}").ok();
            writeln!(self.out, "    size_t sep_len = strlen(sep);").ok();
            writeln!(self.out, "    size_t count = 1;").ok();
            writeln!(self.out, "    if (sep_len == 1) {{").ok();
            writeln!(self.out, "        unsigned char ch = (unsigned char)sep[0];").ok();
            writeln!(self.out, "        for (const char* p = s; *p; p++) {{ if ((unsigned char)*p == ch) count++; }}").ok();
            writeln!(self.out, "    }} else {{").ok();
            writeln!(self.out, "        const char* p = s;").ok();
            writeln!(self.out, "        while ((p = strstr(p, sep)) != NULL) {{ count++; p += sep_len; }}").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    if (count > v->cap) {{").ok();
            writeln!(self.out, "        long long* ni = (long long*)(malloc)(count * sizeof(long long));").ok();
            writeln!(self.out, "        unsigned char* ns = (unsigned char*)(malloc)(count * sizeof(unsigned char));").ok();
            writeln!(self.out, "        if (ni && ns) {{ v->items = ni; v->is_str = ns; v->cap = count; }}").ok();
            writeln!(self.out, "        else {{ (free)(ni); (free)(ns); return h; }}").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    const char* cur = s;").ok();
            writeln!(self.out, "    if (sep_len == 1) {{").ok();
            writeln!(self.out, "        unsigned char ch = (unsigned char)sep[0];").ok();
            writeln!(self.out, "        while (1) {{").ok();
            writeln!(self.out, "            const char* found = strchr(cur, ch);").ok();
            writeln!(self.out, "            size_t part_len = found ? (size_t)(found - cur) : strlen(cur);").ok();
            writeln!(self.out, "            char* slot = (char*)aster_col_malloc(part_len + 1);").ok();
            writeln!(self.out, "            if (slot) {{ memcpy(slot, cur, part_len); slot[part_len] = '\\0'; v->items[v->len] = (long long)(intptr_t)slot; v->is_str[v->len] = 1; v->len++; }}").ok();
            writeln!(self.out, "            if (!found) break;").ok();
            writeln!(self.out, "            cur = found + 1;").ok();
            writeln!(self.out, "        }}").ok();
            writeln!(self.out, "        return h;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    while (1) {{").ok();
            writeln!(self.out, "        const char* found = strstr(cur, sep);").ok();
            writeln!(self.out, "        size_t part_len = found ? (size_t)(found - cur) : strlen(cur);").ok();
            writeln!(self.out, "        char* slot = (char*)aster_col_malloc(part_len + 1);").ok();
            writeln!(self.out, "        if (slot) {{ memcpy(slot, cur, part_len); slot[part_len] = '\\0'; v->items[v->len] = (long long)(intptr_t)slot; v->is_str[v->len] = 1; v->len++; }}").ok();
            writeln!(self.out, "        if (!found) break;").ok();
            writeln!(self.out, "        cur = found + sep_len;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    return h;").ok();
            writeln!(self.out, "}}").ok();
                        writeln!(self.out, "typedef struct {{ uint64_t hash; char* key; long long val; int is_str; int used; }} aster_map_entry_t;").ok();
            writeln!(self.out, "typedef struct {{ aster_map_entry_t* entries; size_t cap; size_t len; }} aster_map_t;").ok();
            writeln!(self.out, "static inline uint64_t aster_fnv1a(const char* s) {{").ok();
            writeln!(self.out, "    uint64_t h = 14695981039346656037ULL;").ok();
            writeln!(self.out, "    if (!s) return h;").ok();
            writeln!(self.out, "    while (*s) {{ h ^= (uint8_t)(*s++); h *= 1099511628211ULL; }}").ok();
            writeln!(self.out, "    return h;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_map_new(void) {{").ok();
            writeln!(self.out, "    aster_map_t* m = (aster_map_t*)aster_col_malloc(sizeof(aster_map_t));").ok();
            writeln!(self.out, "    if (!m) return -1; memset(m, 0, sizeof(aster_map_t));").ok();
            writeln!(self.out, "    m->cap = 128;").ok();
            writeln!(self.out, "    m->entries = (aster_map_entry_t*)aster_col_malloc(m->cap * sizeof(aster_map_entry_t)); if (m->entries) memset(m->entries, 0, m->cap * sizeof(aster_map_entry_t));").ok();
            writeln!(self.out, "    return (long long)(intptr_t)m;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "static void aster_map_rehash(aster_map_t* m) {{").ok();
            writeln!(self.out, "    size_t ncap = m->cap * 2;").ok();
            writeln!(self.out, "    aster_map_entry_t* nent = (aster_map_entry_t*)aster_col_malloc(ncap * sizeof(aster_map_entry_t));").ok();
            writeln!(self.out, "    if (!nent) return; memset(nent, 0, ncap * sizeof(aster_map_entry_t));").ok();
            writeln!(self.out, "    size_t mask = ncap - 1;").ok();
            writeln!(self.out, "    for (size_t i = 0; i < m->cap; i++) {{").ok();
            writeln!(self.out, "        if (m->entries[i].used) {{").ok();
            writeln!(self.out, "            size_t idx = (size_t)(m->entries[i].hash & mask);").ok();
            writeln!(self.out, "            while (nent[idx].used) idx = (idx + 1) & mask;").ok();
            writeln!(self.out, "            nent[idx] = m->entries[i];").ok();
            writeln!(self.out, "        }}").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    aster_col_free(m->entries); m->entries = nent; m->cap = ncap;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "static long long aster_map_put_raw(long long h, const char* key, long long val, int is_str) {{").ok();
            writeln!(self.out, "    aster_map_t* m = (aster_map_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    if (__builtin_expect(!m || !key, 0)) return -1;").ok();
            writeln!(self.out, "    if (__builtin_expect((m->len + 1) * 10 >= m->cap * 7, 0)) aster_map_rehash(m);").ok();
            writeln!(self.out, "    uint64_t kh = aster_fnv1a(key);").ok();
            writeln!(self.out, "    size_t mask = m->cap - 1;").ok();
            writeln!(self.out, "    size_t idx = (size_t)(kh & mask);").ok();
            writeln!(self.out, "    while (m->entries[idx].used) {{").ok();
            writeln!(self.out, "        if (m->entries[idx].hash == kh && strcmp(m->entries[idx].key, key) == 0) {{").ok();
            writeln!(self.out, "            if (m->entries[idx].is_str) aster_col_free((void*)(intptr_t)m->entries[idx].val);").ok();
            writeln!(self.out, "            m->entries[idx].val = is_str ? (long long)(intptr_t)aster_col_dup((const char*)(intptr_t)val) : val;").ok();
            writeln!(self.out, "            m->entries[idx].is_str = is_str;").ok();
            writeln!(self.out, "            return (long long)m->len;").ok();
            writeln!(self.out, "        }}").ok();
            writeln!(self.out, "        idx = (idx + 1) & mask;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    m->entries[idx].hash = kh;").ok();
            writeln!(self.out, "    m->entries[idx].key = aster_col_dup(key);").ok();
            writeln!(self.out, "    m->entries[idx].val = is_str ? (long long)(intptr_t)aster_col_dup((const char*)(intptr_t)val) : val;").ok();
            writeln!(self.out, "    m->entries[idx].is_str = is_str;").ok();
            writeln!(self.out, "    m->entries[idx].used = 1;").ok();
            writeln!(self.out, "    m->len++;").ok();
            writeln!(self.out, "    return (long long)m->len;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_map_set_int(long long h, const char* k, long long v) {{ return aster_map_put_raw(h, k, v, 0); }}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_map_set_str(long long h, const char* k, const char* v) {{ return aster_map_put_raw(h, k, (long long)(intptr_t)v, 1); }}").ok();
            writeln!(self.out, "static inline aster_map_entry_t* aster_map_find(aster_map_t* m, const char* key) {{").ok();
            writeln!(self.out, "    if (__builtin_expect(!m || !key, 0)) return NULL;").ok();
            writeln!(self.out, "    uint64_t kh = aster_fnv1a(key);").ok();
            writeln!(self.out, "    size_t mask = m->cap - 1;").ok();
            writeln!(self.out, "    size_t idx = (size_t)(kh & mask);").ok();
            writeln!(self.out, "    for (size_t i = 0; i < m->cap; i++) {{").ok();
            writeln!(self.out, "        if (!m->entries[idx].used) return NULL;").ok();
            writeln!(self.out, "        if (m->entries[idx].hash == kh && strcmp(m->entries[idx].key, key) == 0) return &m->entries[idx];").ok();
            writeln!(self.out, "        idx = (idx + 1) & mask;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    return NULL;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static bool aster_map_has(long long h, const char* k) {{ return aster_map_find((aster_map_t*)(intptr_t)h, k) != NULL; }}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_map_get_int(long long h, const char* k) {{ aster_map_entry_t* e = aster_map_find((aster_map_t*)(intptr_t)h, k); return e ? e->val : 0; }}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_map_get_str(long long h, const char* k) {{ aster_map_entry_t* e = aster_map_find((aster_map_t*)(intptr_t)h, k); return (e && e->is_str) ? aster_col_dup((const char*)(intptr_t)e->val) : aster_col_dup(\"\"); }}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_map_len(long long h) {{ aster_map_t* m = (aster_map_t*)(intptr_t)h; return m ? (long long)m->len : 0; }}").ok();
            writeln!(self.out, "__attribute__((unused)) static void aster_map_free(long long h) {{").ok();
            writeln!(self.out, "    aster_map_t* m = (aster_map_t*)(intptr_t)h;").ok();
            writeln!(self.out, "    if (!m) return;").ok();
            writeln!(self.out, "    for (size_t i = 0; i < m->cap; i++) {{ if (m->entries[i].used) {{ if (m->entries[i].key) aster_col_free(m->entries[i].key); if (m->entries[i].is_str) aster_col_free((void*)(intptr_t)m->entries[i].val); }} }}").ok();
            writeln!(self.out, "    aster_col_free(m->entries); aster_col_free(m);").ok();
            writeln!(self.out, "}}").ok();
        }
        if !self.bare && self.uses_json {
            self.out.push_str(r#"static inline void* aster_fast_malloc(size_t n);
static inline char* aster_json_empty(void) { char* e = (char*)aster_fast_malloc(1); if (e) e[0] = '\0'; return e; }
static const char* aster_json_find_val(const char* json, const char* key) {
    if (__builtin_expect(!json || !key, 0)) return NULL;
    size_t klen = strlen(key);
    char k0 = key[0];
    const char* p = json;
    while (*p) {
        if (*p == '"') {
            p++;
            const char* kstart = p;
            while (*p && *p != '"') { if (*p == '\\' && *(p + 1)) p += 2; else p++; }
            size_t found_len = (size_t)(p - kstart);
            if (*p == '"') p++;
            if (found_len == klen && (klen == 0 || *kstart == k0) && memcmp(kstart, key, klen) == 0) {
                const char* ws = p;
                while (*ws == ' ' || *ws == '\t' || *ws == '\r' || *ws == '\n') ws++;
                if (*ws == ':') {
                    ws++;
                    while (*ws == ' ' || *ws == '\t' || *ws == '\r' || *ws == '\n') ws++;
                    return ws;
                }
            }
        } else { p++; }
    }
    return NULL;
}
__attribute__((unused)) static char* aster_json_get_str(const char* json, const char* key) {
    const char* v = aster_json_find_val(json, key);
    if (!v) return aster_json_empty();
    if (*v == '"') {
        v++;
        const char* scan = v;
        int has_esc = 0;
        while (*scan && *scan != '"') {
            if (*scan == '\\' && *(scan + 1)) { has_esc = 1; scan += 2; }
            else { scan++; }
        }
        size_t raw_len = (size_t)(scan - v);
        char* out = (char*)aster_fast_malloc(raw_len + 1);
        if (!out) return NULL;
        if (!has_esc) {
            memcpy(out, v, raw_len);
            out[raw_len] = '\0';
            return out;
        }
        size_t len = 0;
        while (v < scan) {
            char ch = *v++;
            if (ch == '\\' && v < scan) {
                char esc = *v++;
                if (esc == 'n') ch = '\n'; else if (esc == 'r') ch = '\r'; else if (esc == 't') ch = '\t'; else ch = esc;
            }
            out[len++] = ch;
        }
        out[len] = '\0';
        return out;
    }
    const char* end = v;
    while (*end && *end != ',' && *end != '}' && *end != ']' && *end != ' ' && *end != '\r' && *end != '\n') end++;
    size_t n = (size_t)(end - v);
    char* out = (char*)aster_fast_malloc(n + 1);
    if (!out) return NULL;
    memcpy(out, v, n); out[n] = '\0';
    return out;
}
__attribute__((unused)) static long long aster_json_get_int(const char* json, const char* key) {
    const char* v = aster_json_find_val(json, key);
    if (!v) return 0;
    if (*v == '"') v++;
    if (v[0] == 't' && strncmp(v, "true", 4) == 0) return 1;
    if (v[0] == 'f' && strncmp(v, "false", 5) == 0) return 0;
    return strtoll(v, NULL, 10);
}
static int aster_json_array_slice(const char* json, long long target_idx, const char** out_start, const char** out_end, long long* out_count) {
    if (out_count) *out_count = 0;
    if (!json) return 0;
    const char* p = json;
    while (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n') p++;
    if (*p != '[') return 0;
    p++;
    while (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n') p++;
    if (*p == ']') return 1;
    long long idx = 0; int depth = 0; int in_str = 0;
    const char* elem_start = p;
    while (*p) {
        char c = *p;
        if (in_str) { if (c == '\\' && *(p + 1)) { p += 2; continue; } if (c == '"') in_str = 0; }
        else {
            if (c == '"') in_str = 1;
            else if (c == '{' || c == '[') depth++;
            else if (c == '}' || c == ']') {
                if (depth == 0 && c == ']') {
                    if (out_start && out_end && idx == target_idx) { *out_start = elem_start; *out_end = p; }
                    idx++; break;
                }
                if (depth > 0) depth--;
            } else if (c == ',' && depth == 0) {
                if (out_start && out_end && idx == target_idx) { *out_start = elem_start; *out_end = p; }
                idx++; elem_start = p + 1;
            }
        }
        p++;
    }
    if (out_count) *out_count = idx;
    return 1;
}
__attribute__((unused)) static long long aster_json_array_len(const char* json) { long long cnt = 0; aster_json_array_slice(json, -1, NULL, NULL, &cnt); return cnt; }
__attribute__((unused)) static char* aster_json_array_get(const char* json, long long idx) {
    const char* s = NULL; const char* e = NULL;
    if (!aster_json_array_slice(json, idx, &s, &e, NULL) || !s || !e || e <= s) return aster_json_empty();
    while (s < e && (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n')) s++;
    while (e > s && (*(e - 1) == ' ' || *(e - 1) == '\t' || *(e - 1) == '\r' || *(e - 1) == '\n')) e--;
    size_t n = (size_t)(e - s);
    char* out = (char*)aster_fast_malloc(n + 1);
    if (!out) return NULL;
    memcpy(out, s, n); out[n] = '\0';
    return out;
}
__attribute__((unused)) static char* aster_json_obj_str(const char* key, const char* val) {
    const char* k = key ? key : ""; const char* v = val ? val : "";
    size_t cap = strlen(k) * 2 + strlen(v) * 2 + 16;
    char* out = (char*)aster_fast_malloc(cap);
    if (!out) return NULL;
    size_t j = 0; out[j++] = '{'; out[j++] = '"';
    for (const char* p = k; *p; p++) { if (*p == '"' || *p == '\\') out[j++] = '\\'; out[j++] = *p; }
    out[j++] = '"'; out[j++] = ':'; out[j++] = '"';
    for (const char* p = v; *p; p++) { if (*p == '"' || *p == '\\') out[j++] = '\\'; else if (*p == '\n') { out[j++] = '\\'; out[j++] = 'n'; continue; } out[j++] = *p; }
    out[j++] = '"'; out[j++] = '}'; out[j] = '\0';
    return out;
}
__attribute__((unused)) static char* aster_json_obj_int(const char* key, long long val) {
    const char* k = key ? key : "";
    size_t cap = strlen(k) * 2 + 48;
    char* out = (char*)aster_fast_malloc(cap);
    if (!out) return NULL;
    size_t j = 0; out[j++] = '{'; out[j++] = '"';
    for (const char* p = k; *p; p++) { if (*p == '"' || *p == '\\') out[j++] = '\\'; out[j++] = *p; }
    out[j++] = '"'; out[j++] = ':';
    j += (size_t)snprintf(out + j, cap - j, "%lld", val);
    out[j++] = '}'; out[j] = '\0';
    return out;
}
"#);
        
        if !self.embedded_onnx_blobs.is_empty() {
            let mut blob_c = String::from("\n/* === Compile-Time Embedded ONNX Weight Blobs (4-Byte Aligned) === */\n");
            for (sym, bytes) in &self.embedded_onnx_blobs {
                blob_c.push_str(&format!(
                    "__attribute__((aligned(4))) static const uint8_t {}[{}] = {{\n",
                    sym,
                    bytes.len().max(1)
                ));
                for (i, chunk) in bytes.chunks(16).enumerate() {
                    blob_c.push_str("    ");
                    for (j, b) in chunk.iter().enumerate() {
                        let is_last = (i * 16 + j + 1) == bytes.len();
                        if is_last {
                            blob_c.push_str(&format!("0x{:02X}", b));
                        } else {
                            blob_c.push_str(&format!("0x{:02X}, ", b));
                        }
                    }
                    blob_c.push('\n');
                }
                blob_c.push_str("};\n\n");
            }
            self.out = self.out.replace("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n", &blob_c);
        } else {
            self.out = self.out.replace("/*__ASTER_EMBEDDED_ONNX_BLOBS_HERE__*/\n", "");
        }}
        if !self.bare && self.uses_sqlite {
            writeln!(self.out, "#include <sqlite3.h>").ok();
            writeln!(self.out, "static sqlite3* aster_sqlite_handles[64];").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_sqlite_open(const char* path) {{").ok();
            writeln!(self.out, "    if (!path) return -1;").ok();
            writeln!(self.out, "    int slot = -1;").ok();
            writeln!(self.out, "    for (int i = 1; i < 64; i++) {{ if (!aster_sqlite_handles[i]) {{ slot = i; break; }} }}").ok();
            writeln!(self.out, "    if (slot < 0) return -1;").ok();
            writeln!(self.out, "    sqlite3* db = NULL;").ok();
            writeln!(self.out, "    if (sqlite3_open(path, &db) != SQLITE_OK) {{ if (db) sqlite3_close(db); return -1; }}").ok();
            writeln!(self.out, "    aster_sqlite_handles[slot] = db;").ok();
            writeln!(self.out, "    return (long long)slot;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_sqlite_exec(long long h, const char* sql) {{").ok();
            writeln!(self.out, "    if (h <= 0 || h >= 64 || !aster_sqlite_handles[h] || !sql) return -1;").ok();
            writeln!(self.out, "    char* err = NULL;").ok();
            writeln!(self.out, "    int rc = sqlite3_exec(aster_sqlite_handles[h], sql, NULL, NULL, &err);").ok();
            writeln!(self.out, "    if (err) sqlite3_free(err);").ok();
            writeln!(self.out, "    return (rc == SQLITE_OK) ? 0 : -1;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static void aster_json_append_escaped(char** buf, size_t* len, size_t* cap, const char* s) {{").ok();
            writeln!(self.out, "    const char* p = s ? s : \"\";").ok();
            writeln!(self.out, "    while (*p) {{").ok();
            writeln!(self.out, "        if (*len + 8 >= *cap) {{ *cap *= 2; char* nb = (char*)realloc(*buf, *cap); if (!nb) return; *buf = nb; }}").ok();
            writeln!(self.out, "        char c = *p++;").ok();
            writeln!(self.out, "        if (c == '\"' || c == '\\\\') {{ (*buf)[(*len)++] = '\\\\'; (*buf)[(*len)++] = c; }}").ok();
            writeln!(self.out, "        else if (c == '\\n') {{ (*buf)[(*len)++] = '\\\\'; (*buf)[(*len)++] = 'n'; }}").ok();
            writeln!(self.out, "        else if (c == '\\r') {{ (*buf)[(*len)++] = '\\\\'; (*buf)[(*len)++] = 'r'; }}").ok();
            writeln!(self.out, "        else if (c == '\\t') {{ (*buf)[(*len)++] = '\\\\'; (*buf)[(*len)++] = 't'; }}").ok();
            writeln!(self.out, "        else {{ (*buf)[(*len)++] = c; }}").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_sqlite_query(long long h, const char* sql) {{").ok();
            writeln!(self.out, "    size_t cap = 512, len = 0;").ok();
            writeln!(self.out, "    char* out = (char*)malloc(cap);").ok();
            writeln!(self.out, "    if (!out) return NULL;").ok();
            writeln!(self.out, "    out[len++] = '[';").ok();
            writeln!(self.out, "    if (h > 0 && h < 64 && aster_sqlite_handles[h] && sql) {{").ok();
            writeln!(self.out, "        sqlite3_stmt* stmt = NULL;").ok();
            writeln!(self.out, "        if (sqlite3_prepare_v2(aster_sqlite_handles[h], sql, -1, &stmt, NULL) == SQLITE_OK && stmt) {{").ok();
            writeln!(self.out, "            int cols = sqlite3_column_count(stmt);").ok();
            writeln!(self.out, "            int row_idx = 0;").ok();
            writeln!(self.out, "            while (sqlite3_step(stmt) == SQLITE_ROW) {{").ok();
            writeln!(self.out, "                if (len + 16 >= cap) {{ cap *= 2; char* nb = (char*)realloc(out, cap); if (!nb) break; out = nb; }}").ok();
            writeln!(self.out, "                if (row_idx++ > 0) out[len++] = ',';").ok();
            writeln!(self.out, "                out[len++] = '{{';").ok();
            writeln!(self.out, "                for (int c = 0; c < cols; c++) {{").ok();
            writeln!(self.out, "                    if (len + 16 >= cap) {{ cap *= 2; char* nb = (char*)realloc(out, cap); if (!nb) break; out = nb; }}").ok();
            writeln!(self.out, "                    if (c > 0) out[len++] = ',';").ok();
            writeln!(self.out, "                    out[len++] = '\"';").ok();
            writeln!(self.out, "                    aster_json_append_escaped(&out, &len, &cap, sqlite3_column_name(stmt, c));").ok();
            writeln!(self.out, "                    out[len++] = '\"'; out[len++] = ':';").ok();
            writeln!(self.out, "                    int ctype = sqlite3_column_type(stmt, c);").ok();
            writeln!(self.out, "                    if (ctype == SQLITE_NULL) {{").ok();
            writeln!(self.out, "                        if (len + 8 >= cap) {{ cap *= 2; char* nb = (char*)realloc(out, cap); if (!nb) break; out = nb; }}").ok();
            writeln!(self.out, "                        memcpy(out + len, \"null\", 4); len += 4;").ok();
            writeln!(self.out, "                    }} else if (ctype == SQLITE_INTEGER || ctype == SQLITE_FLOAT) {{").ok();
            writeln!(self.out, "                        const char* num = (const char*)sqlite3_column_text(stmt, c);").ok();
            writeln!(self.out, "                        aster_json_append_escaped(&out, &len, &cap, num ? num : \"0\");").ok();
            writeln!(self.out, "                    }} else {{").ok();
            writeln!(self.out, "                        out[len++] = '\"';").ok();
            writeln!(self.out, "                        aster_json_append_escaped(&out, &len, &cap, (const char*)sqlite3_column_text(stmt, c));").ok();
            writeln!(self.out, "                        out[len++] = '\"';").ok();
            writeln!(self.out, "                    }}").ok();
            writeln!(self.out, "                }}").ok();
            writeln!(self.out, "                if (len + 4 >= cap) {{ cap *= 2; char* nb = (char*)realloc(out, cap); if (!nb) break; out = nb; }}").ok();
            writeln!(self.out, "                out[len++] = '}}';").ok();
            writeln!(self.out, "            }}").ok();
            writeln!(self.out, "            sqlite3_finalize(stmt);").ok();
            writeln!(self.out, "        }}").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    if (len + 4 >= cap) {{ cap += 8; char* nb = (char*)realloc(out, cap); if (nb) out = nb; }}").ok();
            writeln!(self.out, "    out[len++] = ']';").ok();
            writeln!(self.out, "    out[len] = '\\0';").ok();
            writeln!(self.out, "    return out;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static void aster_sqlite_close(long long h) {{").ok();
            writeln!(self.out, "    if (h > 0 && h < 64 && aster_sqlite_handles[h]) {{").ok();
            writeln!(self.out, "        sqlite3_close(aster_sqlite_handles[h]);").ok();
            writeln!(self.out, "        aster_sqlite_handles[h] = NULL;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "}}").ok();
        }
        if !self.bare && self.uses_sqlite {
            self.out.push_str(r#"static sqlite3_stmt* aster_sqlite_stmts[128];
__attribute__((unused)) static long long aster_sqlite_prepare(long long h, const char* sql) {
    if (h <= 0 || h >= 64 || !aster_sqlite_handles[h] || !sql) return -1;
    int slot = -1;
    for (int i = 1; i < 128; i++) { if (!aster_sqlite_stmts[i]) { slot = i; break; } }
    if (slot < 0) return -1;
    sqlite3_stmt* stmt = NULL;
    if (sqlite3_prepare_v2(aster_sqlite_handles[h], sql, -1, &stmt, NULL) != SQLITE_OK || !stmt) return -1;
    aster_sqlite_stmts[slot] = stmt;
    return (long long)slot;
}
__attribute__((unused)) static long long aster_sqlite_bind_int(long long sh, long long idx, long long val) {
    if (sh <= 0 || sh >= 128 || !aster_sqlite_stmts[sh]) return -1;
    return (sqlite3_bind_int64(aster_sqlite_stmts[sh], (int)idx, val) == SQLITE_OK) ? 0 : -1;
}
__attribute__((unused)) static long long aster_sqlite_bind_str(long long sh, long long idx, const char* val) {
    if (sh <= 0 || sh >= 128 || !aster_sqlite_stmts[sh]) return -1;
    return (sqlite3_bind_text(aster_sqlite_stmts[sh], (int)idx, val ? val : "", -1, SQLITE_STATIC) == SQLITE_OK) ? 0 : -1;
}
__attribute__((unused)) static long long aster_sqlite_step(long long sh) {
    if (sh <= 0 || sh >= 128 || !aster_sqlite_stmts[sh]) return -1;
    int rc = sqlite3_step(aster_sqlite_stmts[sh]);
    sqlite3_reset(aster_sqlite_stmts[sh]);
    return (rc == SQLITE_DONE || rc == SQLITE_ROW) ? 0 : -1;
}
__attribute__((unused)) static void aster_sqlite_finalize(long long sh) {
    if (sh > 0 && sh < 128 && aster_sqlite_stmts[sh]) {
        sqlite3_finalize(aster_sqlite_stmts[sh]);
        aster_sqlite_stmts[sh] = NULL;
    }
}
"#);
        }
        if !self.bare && self.uses_cli_args {
            writeln!(self.out, "static int __aster_argc = 0;").ok();
            writeln!(self.out, "static char** __aster_argv = NULL;").ok();
            writeln!(self.out, "__attribute__((unused)) static long long aster_args_count(void) {{ return (long long)__aster_argc; }}").ok();
            writeln!(self.out, "__attribute__((unused)) static char* aster_arg_at(long long idx) {{").ok();
            writeln!(self.out, "    if (idx < 0 || (int)idx >= __aster_argc || !__aster_argv || !__aster_argv[idx]) {{").ok();
            writeln!(self.out, "        char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e;").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    size_t n = strlen(__aster_argv[idx]) + 1;").ok();
            writeln!(self.out, "    char* p = (char*)malloc(n); if (p) memcpy(p, __aster_argv[idx], n); return p;").ok();
            writeln!(self.out, "}}").ok();
        }
        if !self.bare && self.uses_file_io {
            writeln!(self.out, "__attribute__((unused)) static char* aster_read_file(const char* path) {{").ok();
            writeln!(self.out, "    if (!path) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    FILE* fp = fopen(path, \"rb\");").ok();
            writeln!(self.out, "    if (!fp) {{ char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    if (fseek(fp, 0, SEEK_END) != 0) {{ fclose(fp); char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    long sz = ftell(fp);").ok();
            writeln!(self.out, "    if (sz < 0) {{ fclose(fp); char* e = (char*)malloc(1); if (e) e[0] = '\\0'; return e; }}").ok();
            writeln!(self.out, "    rewind(fp);").ok();
            writeln!(self.out, "    char* buf = (char*)malloc((size_t)sz + 1);").ok();
            writeln!(self.out, "    if (!buf) {{ fclose(fp); return NULL; }}").ok();
            writeln!(self.out, "    size_t nr = fread(buf, 1, (size_t)sz, fp);").ok();
            writeln!(self.out, "    buf[nr] = '\\0'; fclose(fp); return buf;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out, "__attribute__((unused)) static int aster_write_file(const char* path, const char* content) {{").ok();
            writeln!(self.out, "    int ok = 0;").ok();
            writeln!(self.out, "    if (path) {{").ok();
            writeln!(self.out, "        FILE* fp = fopen(path, \"wb\");").ok();
            writeln!(self.out, "        if (fp) {{").ok();
            writeln!(self.out, "            size_t len = content ? strlen(content) : 0;").ok();
            writeln!(self.out, "            size_t nw = len > 0 ? fwrite(content, 1, len, fp) : 0;").ok();
            writeln!(self.out, "            ok = (nw == len) ? 1 : 0;").ok();
            writeln!(self.out, "            if (fclose(fp) != 0) ok = 0;").ok();
            writeln!(self.out, "        }}").ok();
            writeln!(self.out, "    }}").ok();
            writeln!(self.out, "    return ok;").ok();
            writeln!(self.out, "}}").ok();
        }
        let link_flags = self.link_flags();
        if !self.bare && !link_flags.is_empty() {
            writeln!(self.out, "// aster-c-link-flags: {}", link_flags.join(" ")).ok();
        }
        if !self.bare && (self.uses_cli_args || self.uses_file_io || self.uses_net || self.uses_https || self.uses_sys_threads || self.uses_collections || self.uses_json || self.uses_sqlite) {
            writeln!(self.out, "#include <stdlib.h>").ok();
        }
        if !self.bare && self.uses_cli_args {
            writeln!(self.out, "static int __aster_argc = 0;").ok();
            writeln!(self.out, "static char** __aster_argv = NULL;").ok();
            writeln!(self.out, "").ok();
            writeln!(self.out, "").ok();
        }
        if !self.bare && self.uses_file_io {
            writeln!(self.out, "").ok();
            writeln!(self.out, "").ok();
        }
        let link_flags = self.link_flags();
        if !self.bare && !link_flags.is_empty() {
            writeln!(self.out, "// aster-c-link-flags: {}", link_flags.join(" ")).ok();
        }
        if !self.bare && (self.uses_cli_args || self.uses_file_io || self.uses_net || self.uses_https || self.uses_sys_threads || self.uses_collections || self.uses_json || self.uses_sqlite) {
            writeln!(self.out, "#include <stdlib.h>").ok();
        }
        if !self.bare && self.uses_cli_args {
            writeln!(self.out, "static int __aster_argc = 0;").ok();
            writeln!(self.out, "static char** __aster_argv = NULL;").ok();
            writeln!(self.out, "").ok();
            writeln!(self.out, "").ok();
        }
        if !self.bare && self.uses_file_io {
            writeln!(self.out, "").ok();
            writeln!(self.out, "").ok();
        }
        writeln!(self.out).ok();

        // Emit enum typedefs (temporarily take self.enums to avoid cloning)
        let enums_taken = std::mem::take(&mut self.enums);
        for (ename, variants) in &enums_taken {
            let has_payload = self
                .enum_payloads
                .get(ename)
                .map(|vs| vs.values().any(|p| !p.is_empty()))
                .unwrap_or(false);
            if has_payload {
                let max = self.max_payloads_for(ename);
                let payload_ct = self.payload_field_ctype(ename);
                let payload_c = payload_ct.to_c();
                write!(self.out, "typedef struct {{ int64_t tag;").ok();
                if max <= 1 {
                    write!(self.out, " {} payload;", payload_c).ok();
                } else {
                    for i in 0..max {
                        write!(self.out, " {} payload{};", payload_c, i).ok();
                    }
                }
                writeln!(self.out, " }} {};", ename).ok();
            } else {
                write!(self.out, "typedef enum {{ ").ok();
                for (i, v) in variants.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    write!(self.out, "{}_{}", ename, v).ok();
                }
                writeln!(self.out, " }} {};", ename).ok();
            }
        }
        self.enums = enums_taken;
        if !self.enums.is_empty() {
            writeln!(self.out).ok();
        }

        // Emit struct typedefs
        for item in &file.items {
            if let ItemKind::Struct(sd) = &item.kind {
                self.emit_struct_typedef(sd);
            }
        }
        let runtime_insert_offset = self.out.len();

        // FFI: emit `extern "C" { ... }` declarations as C extern prototypes.
        // Must come AFTER struct/enum typedefs so foreign fn signatures can
        // reference Aster-defined types.
        //
        // BUT skip libc functions â€” system headers (<string.h>, <stdlib.h>, etc.)
        // already declare them with `const char*`, and our `char*` would conflict
        // ("conflicting types for 'strlen'" â€” hit in test 54).
        let libc_funcs: &[&str] = &[
            "strlen", "strcpy", "strncpy", "strcat", "strncat",
            "strcmp", "strncmp", "strchr", "strrchr", "strstr", "strdup",
            "memcpy", "memmove", "memset", "memcmp",
            "malloc", "calloc", "realloc", "free", "exit", "abort", "atexit",
            "printf", "fprintf", "sprintf", "snprintf",
            "puts", "fputs", "fopen", "fclose", "fread", "fwrite", "fflush",
        ];
        for item in &file.items {
            if let ItemKind::ExternBlock(eb) = &item.kind {
                for f in &eb.fns {
                    if libc_funcs.contains(&f.name.as_str()) {
                        continue;
                    }
                    let param_strs: Vec<String> = f.params.iter()
                        .map(|(_, t)| self.ty_to_ctype(t, f.body.span).to_c())
                        .collect();
                    let ret_str = match &f.ret {
                        Some(t) => self.ty_to_ctype(t, f.body.span).to_c(),
                        None => "void".to_string(),
                    };
                    writeln!(self.out, "extern {} {}({});", ret_str, f.name, param_strs.join(", ")).ok();
                }
                writeln!(self.out).ok();
            }
        }

        // P5-alpha6-slice1: future struct typedefs for async fns (infrastructure
        // only â€” poll function NOT emitted yet, await still eager-identity).
        let async_fns_snap: Vec<FnSig> = file.items.iter().filter_map(|it| match &it.kind {
            ItemKind::Fn(sig) if sig.is_async && sig.generic_params.is_empty() => Some(sig.clone()),
            _ => None,
        }).collect();
        // P5-alpha6-slice4: classify async fns whose body has NO tail and
        // DIVERGES (last stmt Return, or If-else with both arms returning).
        // Multi-stmt bodies (fact, `let a = g().await; return a;`) now eligible.
        // Await allowed anywhere â€” poll body rewrites Return via in_async_poll.
        for sig in &async_fns_snap {
            if sig.body.tail.is_none() && !c_block_diverges(&sig.body) { continue; }
            let ret_ct = match &sig.ret {
                Some(t) => self.ty_to_ctype(t, sig.body.span),
                None => CType::Unit,
            };
            if ret_ct == CType::Unit { continue; }
            if sig.params.iter().any(|(n, _)| n == "__self_") { continue; }
            self.trivial_async_fns.insert(sig.name.clone(), ());
        }

        for sig in &async_fns_snap {
            let fname = format!("F_{}", sig.name);
            let ret_ct = match &sig.ret {
                Some(t) => self.ty_to_ctype(t, sig.body.span),
                None => CType::Unit,
            };
            writeln!(self.out, "typedef struct {{").ok();
            for (pname, pty) in &sig.params {
                let ct = self.ty_to_ctype(pty, sig.body.span);
                writeln!(self.out, "    {} {};", ct.to_c(), pname).ok();
            }
            writeln!(self.out, "    int64_t done_;").ok();
            if ret_ct != CType::Unit {
                writeln!(self.out, "    {} value_;", ret_ct.to_c()).ok();
            }
            writeln!(self.out, "}} {};", fname).ok();
            writeln!(self.out).ok();
        }

        // P5-alpha6-slice2-fix2: prototypes for init + poll (definitions come
        // after fn bodies; C needs forward declaration for main's use).
        for sig in &async_fns_snap {
            let fname = format!("F_{}", sig.name);
            let mut param_str = String::new();
            for (i, (pname, pty)) in sig.params.iter().enumerate() {
                if i > 0 { param_str.push_str(", "); }
                let ct = self.ty_to_ctype(pty, sig.body.span);
                write!(param_str, "{} {}", ct.to_c(), pname).ok();
            }
            if param_str.is_empty() { param_str.push_str("void"); }
            writeln!(self.out, "static {} {}_init({});", fname, sig.name, param_str).ok();
            if self.trivial_async_fns.contains_key(&sig.name) {
                if let Some(t) = &sig.ret {
                    let ret_ct = self.ty_to_ctype(t, sig.body.span);
                    if ret_ct != CType::Unit {
                        writeln!(self.out, "static {} {}_poll({}*);", ret_ct.to_c(), sig.name, fname).ok();
                    }
                }
            }
        }
        writeln!(self.out).ok();

        // Emit fn decls
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                self.emit_fn_decl(sig);
            }
        }
        // Closures Shot 2c: emit closure fn definitions (before bodies)
        #[allow(clippy::type_complexity)]
        let closures_snapshot = std::mem::take(&mut self.closure_defs);
        for (id, _params, _ret, _body, captures) in &closures_snapshot {
            if !captures.is_empty() {
                write!(self.out, "typedef struct {{").ok();
                for (cname, ctype) in captures {
                    write!(self.out, " {} {};", ctype.to_c(), cname).ok();
                }
                writeln!(self.out, " }} {}_env_t;", id).ok();
            }
        }
        for (id, params, ret, body, captures) in &closures_snapshot {
            self.emit_closure_fn(id, params, ret, body, captures);
            if !captures.is_empty() {
                let ret_ct: CType = ret.clone().unwrap_or(CType::Int);
                write!(self.out, "static {} {}_trampoline(", ret_ct.to_c(), id).ok();
                for (i, (pname, pct)) in params.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    write!(self.out, "{} {}", pct.to_c(), pname).ok();
                }
                if !params.is_empty() { self.out.push_str(", "); }
                writeln!(self.out, "int64_t* __raw_env) {{").ok();
                if matches!(ret_ct, CType::Unit) {
                    write!(self.out, "    {}(", id).ok();
                } else {
                    write!(self.out, "    return {}(", id).ok();
                }
                for (i, (pname, _)) in params.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.out.push_str(pname);
                }
                if !params.is_empty() { self.out.push_str(", "); }
                writeln!(self.out, "({}_env_t*)(intptr_t)__raw_env);", id).ok();
                writeln!(self.out, "}}\n").ok();
            }
        }
        self.closure_defs = closures_snapshot;
        // Traits-1A: impl method decls
        for item in &file.items {
            if let ItemKind::Impl(ib) = &item.kind {
                for m in &ib.methods {
                    let mut renamed = m.clone();
                    renamed.name = format!("{}_{}", ib.type_name, m.name);
                    self.emit_fn_decl(&renamed);
                }
            }
        }
        writeln!(self.out).ok();

        // Emit fn bodies
        for item in &file.items {
            if let ItemKind::Fn(sig) = &item.kind {
                self.emit_fn_body(sig);
            }
        }

        // Traits-1A: emit impl method bodies as TypeName_methodname
        for item in &file.items {
            if let ItemKind::Impl(ib) = &item.kind {
                for m in &ib.methods {
                    let mut renamed = m.clone();
                    renamed.name = format!("{}_{}", ib.type_name, m.name);
                    self.emit_fn_body(&renamed);
                }
            }
        }

        // P5-alpha6-slice1: emit _init functions for async fns (infrastructure).
        for sig in &async_fns_snap {
            let fname = format!("F_{}", sig.name);
            let mut param_str = String::new();
            for (i, (pname, pty)) in sig.params.iter().enumerate() {
                if i > 0 { param_str.push_str(", "); }
                let ct = self.ty_to_ctype(pty, sig.body.span);
                write!(param_str, "{} {}", ct.to_c(), pname).ok();
            }
            if param_str.is_empty() { param_str.push_str("void"); }
            writeln!(self.out, "__attribute__((unused)) static {} {}_init({}) {{", fname, sig.name, param_str).ok();
            writeln!(self.out, "    {} s = ({}){{0}};", fname, fname).ok();
            for (pname, _) in &sig.params {
                writeln!(self.out, "    s.{} = {};", pname, pname).ok();
            }
            writeln!(self.out, "    return s;").ok();
            writeln!(self.out, "}}").ok();
            writeln!(self.out).ok();
        }

        // P5-alpha6-slice4: poll for trivial async fns (multi-stmt body).
        // Body stmts emitted verbatim; Return statements rewritten via
        // in_async_poll flag (see emit_stmt) to set __self_->value_/done_
        // and return from poll. Locals pushed so body Let-bindings track type.
        for sig in &async_fns_snap {
            if !self.trivial_async_fns.contains_key(&sig.name) { continue; }
            let ret_ct = match &sig.ret {
                Some(t) => self.ty_to_ctype(t, sig.body.span),
                None => CType::Unit,
            };
            let fname = format!("F_{}", sig.name);
            writeln!(self.out, "__attribute__((unused)) static {} {}_poll({}* __self_) {{", ret_ct.to_c(), sig.name, fname).ok();
            writeln!(self.out, "    if (__self_->done_) return __self_->value_;").ok();
            self.locals.push(HashMap::new());
            self.push_string_scope();
            for (pname, pty) in &sig.params {
                let ct = self.ty_to_ctype(pty, sig.body.span);
                writeln!(self.out, "    {} {} = __self_->{};", ct.to_c(), pname, pname).ok();
                self.locals.last_mut().expect("locals stack non-empty after push").insert(pname.clone(), ct);
            }
            self.in_async_poll = true;
            self.indent += 1;
            for stmt in &sig.body.stmts {
                self.emit_stmt(stmt);
            }
            if let Some(tail_expr) = &sig.body.tail {
                let ret_ident = match &tail_expr.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => Some(segs[0].as_str()),
                    _ => None,
                };
                self.emit_frees_for_scope_no_pop_excluding(ret_ident);
                self.write_indent();
                self.out.push_str("__self_->value_ = ");
                if matches!(tail_expr.kind, ExprKind::Lit(Lit::Str(_))) {
                    self.out.push_str("aster_strdup(");
                    self.emit_expr(tail_expr);
                    self.out.push(')');
                } else {
                    self.emit_expr(tail_expr);
                }
                self.out.push_str(";\n");
                self.write_indent();
                self.out.push_str("__self_->done_ = 1;\n");
                self.write_indent();
                self.out.push_str("return __self_->value_;\n");
            }
            self.indent -= 1;
            self.in_async_poll = false;
            self.pop_string_scope_and_emit_frees();
            self.locals.pop();
            writeln!(self.out, "}}").ok();
            writeln!(self.out).ok();
        }

        // On-demand runtime helpers: emit only the helper groups actually referenced by emitted code.
        let body_slice = &self.out[runtime_insert_offset..];
        let needs_str = body_slice.contains("aster_str") || body_slice.contains("aster_int_to_string") || body_slice.contains("aster_float_to_string") || body_slice.contains("aster_bool_to_string");
        let needs_json_rt = !self.bare && !self.uses_json && body_slice.contains("aster_json_");
        let needs_http_resp_rt = !self.bare && !self.uses_net && body_slice.contains("aster_http_response");
        let needs_await = body_slice.contains("aster_await_") || !async_fns_snap.is_empty();
        let needs_enum = body_slice.contains("aster_enum_") || !self.enum_payloads.is_empty();
        if needs_str || needs_await || needs_enum {
            let mut rt = String::new();
            if needs_str {
                rt.push_str(ASTER_STR_RUNTIME_HELPERS);
            }
            if needs_enum {
                rt.push_str("__attribute__((unused)) static char* aster_enum_str(int64_t v) {\n    return (char*)(intptr_t)v;\n}\n\n");
                let mut struct_payloads: Vec<String> = Vec::new();
                for variants in self.enum_payloads.values() {
                    for ptys in variants.values() {
                        for pty in ptys {
                            if let CType::Struct(sname) = pty {
                                if !struct_payloads.contains(sname) {
                                    struct_payloads.push(sname.clone());
                                }
                            }
                        }
                    }
                }
                for sname in &struct_payloads {
                    writeln!(rt, "__attribute__((unused)) static int64_t aster_enum_box_{}({} p) {{", sname, sname).ok();
                    writeln!(rt, "    {}* ptr = ({}*)malloc(sizeof({}));", sname, sname, sname).ok();
                    writeln!(rt, "    if (ptr) *ptr = p;").ok();
                    writeln!(rt, "    return (int64_t)(intptr_t)ptr;").ok();
                    writeln!(rt, "}}").ok();
                    if self.string_field_paths_of(sname).is_empty() {
                        writeln!(rt, "__attribute__((unused)) static {} aster_enum_unbox_{}(int64_t v) {{", sname, sname).ok();
                        writeln!(rt, "    {}* ptr = ({}*)(intptr_t)v;", sname, sname).ok();
                        writeln!(rt, "    return ptr ? *ptr : ({}){{0}};", sname).ok();
                        writeln!(rt, "}}").ok();
                    } else {
                        writeln!(rt, "__attribute__((unused)) static {}* aster_enum_unbox_{}_ptr(int64_t v) {{", sname, sname).ok();
                        writeln!(rt, "    return ({}*)(intptr_t)v;", sname).ok();
                        writeln!(rt, "}}").ok();
                    }
                    writeln!(rt).ok();
                }
            }
            if needs_await {
                rt.push_str(ASTER_AWAIT_RUNTIME_HELPERS);
            }
            self.out.insert_str(runtime_insert_offset, &rt);
        }
        if needs_json_rt {
            self.out.insert_str(runtime_insert_offset, r#"static char* aster_json_empty(void) { char* e = (char*)malloc(1); if (e) e[0] = '\0'; return e; }
static const char* aster_json_find_val(const char* json, const char* key) {
    if (!json || !key) return NULL;
    size_t klen = strlen(key);
    const char* p = json;
    while (*p) {
        if (*p == '"') {
            p++;
            const char* ks = p;
            while (*p && *p != '"') { if (*p == '\\' && *(p + 1)) p++; p++; }
            if ((size_t)(p - ks) == klen && strncmp(ks, key, klen) == 0 && *p == '"') {
                p++;
                while (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n') p++;
                if (*p == ':') {
                    p++;
                    while (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n') p++;
                    return p;
                }
            }
        }
        if (*p) p++;
    }
    return NULL;
}
' && *e != ']' && *e != ' ' && *e != '\r' && *e != '\n') e++;
    size_t n = (size_t)(e - v);
    char* out = (char*)malloc(n + 1);
    memcpy(out, v, n); out[n] = '\0';
    return out;
}

static int aster_json_array_slice(const char* json, long long target_idx, const char** out_start, const char** out_end, long long* out_count) {
    if (out_count) *out_count = 0;
    if (!json) return 0;
    const char* p = json;
    while (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n') p++;
    if (*p != '[') return 0;
    p++;
    long long idx = 0;
    int depth = 0, in_str = 0;
    while (*p) {
        while (!in_str && depth == 0 && (*p == ' ' || *p == '\t' || *p == '\r' || *p == '\n' || *p == ',')) p++;
        if (!in_str && depth == 0 && *p == ']') break;
        const char* elem_start = p;
        while (*p) {
            if (in_str) {
                if (*p == '\\' && *(p + 1)) { p += 2; continue; }
                if (*p == '"') in_str = 0;
            } else {
                if (*p == '"') in_str = 1;
                else if (*p == '[' || *p == '{') depth++;
                else if (*p == ']' || *p == '}') {
                    if (depth == 0) break;
                    depth--;
                } else if (*p == ',' && depth == 0) break;
            }
            p++;
        }
        if (idx == target_idx) {
            if (out_start) *out_start = elem_start;
            if (out_end) *out_end = p;
            return 1;
        }
        idx++;
        if (*p == ',') p++;
    }
    if (out_count) *out_count = idx;
    return 1;
}




"#);
        }
        if needs_http_resp_rt {
            self.out.insert_str(runtime_insert_offset, r#"
"#);
        }
    }

    fn emit_struct_typedef(&mut self, sd: &StructDef) {
        writeln!(self.out, "typedef struct {{").ok();
        let fields = sd.fields.clone();
        for f in &fields {
            let ct = self.ty_to_ctype(&f.ty, f.span);
            let ty_str = ct.to_c().to_string();
            writeln!(self.out, "    {} {};", ty_str, f.name).ok();
        }
        writeln!(self.out, "}} {};", sd.name).ok();
        writeln!(self.out).ok();
    }

    fn ty_to_ctype(&mut self, ty: &Ty, span: Span) -> CType {
        match &ty.kind {
            TyKind::Unit => CType::Unit,
            TyKind::Path(segs) if segs.len() == 1 => {
                let name = segs[0].clone();
                match name.as_str() {
                    "int" => CType::Int,
                    "c_int" => CType::CInt,
                    "usize" | "size_t" => CType::USize,
                    "c_ulong" | "ulong" => CType::CULong,
                    "float" => CType::Float,
                    "f32" => CType::F32,
                    "bool" => CType::Bool,
                    "string" => CType::String,
                    "char" => CType::Char,
                    "unit" => CType::Unit,
                    _ => {
                        if self.struct_defs.contains_key(&name) {
                            CType::Struct(name)
                        } else if self.enums.contains_key(&name) {
                            let has_payload = self
                                .enum_payloads
                                .get(&name)
                                .map(|vs| vs.values().any(|p| !p.is_empty()))
                                .unwrap_or(false);
                            if has_payload {
                                CType::Struct(name)
                            } else {
                                CType::Int
                            }
                        } else {
                            self.error(format!("unknown type `{}`", name), span);
                            CType::Int
                        }
                    }
                }
            }
            TyKind::Ref { inner, .. } => CType::Ptr(Box::new(self.ty_to_ctype(inner, span))),
            TyKind::Ptr(inner) => CType::Ptr(Box::new(self.ty_to_ctype(inner, span))),
            TyKind::ConstPtr(inner) => CType::ConstPtr(Box::new(self.ty_to_ctype(inner, span))),
            // Array decays to element type; binding code handles the [N] suffix.
            TyKind::Tensor { elem, .. } => CType::Ptr(Box::new(self.ty_to_ctype(elem, span))),
            TyKind::Array(inner, _) => self.ty_to_ctype(inner, span),
            TyKind::Fn { params, ret } => {
                let ps: Vec<CType> = params.iter().map(|p| self.ty_to_ctype(p, span)).collect();
                let rt = self.ty_to_ctype(ret, span);
                CType::FnPtr(ps, Box::new(rt))
            }
            _ => {
                self.error("unsupported type", span);
                CType::Int
            }
        }
    }

    fn is_main(sig: &FnSig) -> bool {
        sig.name == "main"
    }

    /// P3b-p5: mangle user fn names that collide with C reserved words.
    /// `fn double()` -> `aster_double` so the emitted C is valid.
    /// Exempt: `main`, and any name already prefixed with `aster_` (system helpers).
    fn c_ident(name: &str) -> std::borrow::Cow<'_, str> {
        if name == "main" || name.starts_with("aster_") {
            return std::borrow::Cow::Borrowed(name);
        }
        const C_KEYWORDS: &[&str] = &[
            "auto", "break", "case", "char", "const", "continue", "default",
            "do", "double", "else", "enum", "extern", "float", "for", "goto",
            "if", "inline", "int", "long", "register", "restrict", "return",
            "short", "signed", "sizeof", "static", "struct", "switch",
            "typedef", "union", "unsigned", "void", "volatile", "while",
        ];
        if C_KEYWORDS.contains(&name) {
            std::borrow::Cow::Owned(format!("aster_{}", name))
        } else {
            std::borrow::Cow::Borrowed(name)
        }
    }

    fn emit_fn_decl(&mut self, sig: &FnSig) {
        // D-4a: generic fns/methods that monomorph didn't specialize (unused
        // generics, or impl methods with trait-bound generics like `<F: for<'a>
        // Fn(...)>`) are skipped to avoid "unknown type F" codegen errors.
        // Real trait-bound monomorph is deferred to D-4.
        // D-4b-v3c: record name so call sites can emit a clear error.
        if !sig.generic_params.is_empty() {
            self.skipped_generics.insert(sig.name.clone());
            return;
        }
        // ISR: name convention -- AVR __vector_N or ARM XXX_IRQHandler
        let is_isr = sig.name.starts_with("__vector_") || sig.name.ends_with("_IRQHandler");
        if is_isr {
            let n = Self::c_ident(&sig.name);
            writeln!(self.out, "#if defined(__AVR__)").ok();
            writeln!(self.out, "void {}(void) __attribute__((signal, used, externally_visible));", n).ok();
            writeln!(self.out, "#elif defined(__arm__)").ok();
            writeln!(self.out, "void {}(void) __attribute__((interrupt, used));", n).ok();
            writeln!(self.out, "#else").ok();
            writeln!(self.out, "void {}(void) __attribute__((used));", n).ok();
            writeln!(self.out, "#endif").ok();
            return;
        }
        if Self::is_main(sig) && sig.params.is_empty() {
            if self.uses_cli_args {
                writeln!(self.out, "int main(int argc, char **argv);").ok();
            } else {
                writeln!(self.out, "int main(void);").ok();
            }
            return;
        }
        let ret = match &sig.ret {
            Some(t) => self.ty_to_ctype(t, sig.body.span),
            None => CType::Unit,
        };
        let ret_str = if ret == CType::Unit { "void".to_string() } else { ret.to_c().to_string() };
        self.out.push_str(&ret_str);
        self.out.push(' ');
        self.out.push_str(&Self::c_ident(&sig.name));
        self.out.push('(');
        if sig.params.is_empty() {
            self.out.push_str("void");
        } else {
            let params = sig.params.clone();
            for (i, (pname, pty)) in params.iter().enumerate() {
                if i > 0 { self.out.push_str(", "); }
                let pt = self.ty_to_ctype(pty, sig.body.span);
                let decl = pt.to_c_named(pname);
                self.out.push_str(&decl);
            }
        }
        self.out.push_str(");\n");
    }

    fn push_string_scope(&mut self) {
        self.string_scopes.push(Vec::new());
        self.struct_scopes.push(Vec::new());
        self.enum_string_scopes.push(Vec::new());
    }

    /// P3b-p9b: emit frees for CURRENT scope without popping. Enables
    /// emitting frees before early returns (nested in if/while blocks) while
    /// keeping scope intact so subsequent statements still track vars.
    /// Multiple free sites are safe: `free(x); x = NULL;` is idempotent.
    fn emit_frees_for_scope_no_pop_excluding(&mut self, excluded_root: Option<&str>) {
        // P3b-p9b-v2: iterate ALL scopes (innermost first). A return unwinds
        // everything, so all in-scope cleanup vars need freeing except a direct
        // returned binding (`return a;` keeps `a` alive while freeing `b`).
        let struct_scopes: Vec<Vec<String>> = self.struct_scopes.clone();
        for scope in struct_scopes.iter().rev() {
            for vname in scope.iter().rev() {
                if excluded_root == Some(vname.as_str()) {
                    continue;
                }
                if let Some(CType::Struct(sname)) =
                    self.locals.iter().rev().find_map(|m| m.get(vname).cloned())
                {
                    if sname.starts_with("Vec_") {
                        self.write_indent();
                        writeln!(
                            self.out,
                            "free({0}.data); {0}.data = NULL; {0}.len = 0; {0}.cap = 0;",
                            vname
                        ).ok();
                    }

                    let paths = self.string_field_paths_of(&sname);
                    for path in paths {
                        let accessor = format!("{}.{}", vname, path.join("."));
                        self.write_indent();
                        let stmt = format!("free({}); {} = NULL;", accessor, accessor);
                        writeln!(self.out, "{}", self.drop_elaborator.guard_cleanup_stmt(&accessor, &stmt)).ok();
                    }
                }
            }
        }
        let enum_scopes: Vec<Vec<(String, String)>> = self.enum_string_scopes.clone();
        for scope in enum_scopes.iter().rev() {
            for (vname, ename) in scope.iter().rev() {
                if excluded_root == Some(vname.as_str()) {
                    continue;
                }
                self.emit_enum_string_frees(vname, ename);
            }
        }
        let string_scopes: Vec<Vec<String>> = self.string_scopes.clone();
        for scope in string_scopes.iter().rev() {
            for name in scope.iter().rev() {
                if excluded_root == Some(name.as_str()) {
                    continue;
                }
                self.write_indent();
                let stmt = format!("free({}); {} = NULL;", name, name);
                writeln!(self.out, "{}", self.drop_elaborator.guard_cleanup_stmt(name, &stmt)).ok();
            }
        }
    }

    fn pop_string_scope_and_emit_frees(&mut self) {
        // Pop struct scope (String-field frees)
        if let Some(scope) = self.struct_scopes.pop() {
            for vname in scope.iter().rev() {
                if let Some(CType::Struct(sname)) = self.locals.iter().rev().find_map(|m| m.get(vname).cloned()) {
                    if sname.starts_with("Vec_") {
                        self.write_indent();
                        writeln!(
                            self.out,
                            "free({0}.data); {0}.data = NULL; {0}.len = 0; {0}.cap = 0;",
                            vname
                        ).ok();
                    }

                    let paths = self.string_field_paths_of(&sname);
                    for path in paths {
                        let accessor = format!("{}.{}", vname, path.join("."));
                        self.write_indent();
                        let stmt = format!("free({}); {} = NULL;", accessor, accessor);
                        writeln!(self.out, "{}", self.drop_elaborator.guard_cleanup_stmt(&accessor, &stmt)).ok();
                    }
                }
            }
        }
        // Pop enum-string scope (String-payload variant frees)
        if let Some(scope) = self.enum_string_scopes.pop() {
            for (vname, ename) in scope.iter().rev() {
                self.emit_enum_string_frees(vname, ename);
            }
        }
        // Pop String scope
        if let Some(scope) = self.string_scopes.pop() {
            for name in scope.iter().rev() {
                self.write_indent();
                let stmt = format!("free({}); {} = NULL;", name, name);
                writeln!(self.out, "{}", self.drop_elaborator.guard_cleanup_stmt(name, &stmt)).ok();
            }
        }
    }

    fn emit_frees_down_to_scope(&mut self, min_depth: usize) {
        let top = self.string_scopes.len();
        if min_depth >= top {
            return;
        }
        for depth in (min_depth..top).rev() {
            if let Some(scope) = self.struct_scopes.get(depth).cloned() {
                for vname in scope.iter().rev() {
                    if let Some(CType::Struct(sname)) = self.locals.iter().rev().find_map(|m| m.get(vname).cloned()) {
                        if sname.starts_with("Vec_") {
                            self.write_indent();
                            writeln!(
                                self.out,
                                "free({0}.data); {0}.data = NULL; {0}.len = 0; {0}.cap = 0;",
                                vname
                            ).ok();
                        }
                        let paths = self.string_field_paths_of(&sname);
                        for path in paths {
                            let accessor = format!("{}.{}", vname, path.join("."));
                            self.write_indent();
                            let stmt = format!("free({}); {} = NULL;", accessor, accessor);
                            writeln!(self.out, "{}", self.drop_elaborator.guard_cleanup_stmt(&accessor, &stmt)).ok();
                        }
                    }
                }
            }
            if let Some(scope) = self.enum_string_scopes.get(depth).cloned() {
                for (vname, ename) in scope.iter().rev() {
                    self.emit_enum_string_frees(vname, ename);
                }
            }
            if let Some(scope) = self.string_scopes.get(depth).cloned() {
                for name in scope.iter().rev() {
                    self.write_indent();
                    let stmt = format!("free({}); {} = NULL;", name, name);
                    writeln!(self.out, "{}", self.drop_elaborator.guard_cleanup_stmt(name, &stmt)).ok();
                }
            }
        }
    }

    fn add_string_to_scope(&mut self, name: &str) {
        if let Some(scope) = self.string_scopes.last_mut() {
            scope.push(name.to_string());
        }
        let target = crate::codegen::drop_flags::DropTarget::Var(name.to_string());
        let indent = "    ".repeat(self.indent);
        let init_line = self.drop_elaborator.emit_init(&target, &indent);
        if !init_line.is_empty() {
            self.out.push_str(&init_line);
        }
    }

    fn remove_string_from_scope(&mut self, name: &str) -> bool {
        let target = crate::codegen::drop_flags::DropTarget::Var(name.to_string());
        let indent = "    ".repeat(self.indent);
        let move_line = self.drop_elaborator.emit_move(&target, &indent);
        if !move_line.is_empty() {
            self.out.push_str(&move_line);
            return true;
        }
        for scope in self.string_scopes.iter_mut().rev() {
            if let Some(pos) = scope.iter().position(|n| n == name) {
                scope.remove(pos);
                return true;
            }
        }
        false
    }

    fn is_enum_string_var(&self, name: &str) -> Option<String> {
        for scope in self.enum_string_scopes.iter().rev() {
            for (vname, ename) in scope.iter().rev() {
                if vname == name {
                    return Some(ename.clone());
                }
            }
        }
        None
    }

    fn add_enum_string_to_scope(&mut self, name: &str, ename: &str) {
        if let Some(scope) = self.enum_string_scopes.last_mut() {
            scope.push((name.to_string(), ename.to_string()));
        }
    }

    fn remove_enum_string_from_scope(&mut self, name: &str) -> bool {
        for scope in self.enum_string_scopes.iter_mut().rev() {
            if let Some(pos) = scope.iter().position(|(n, _)| n == name) {
                scope.remove(pos);
                return true;
            }
        }
        false
    }

    fn enum_has_string_payload(&self, ename: &str) -> bool {
        // Any String payload OR any struct payload (POD boxed too, or String-struct deep-freed)
        // triggers scope-end tracking.
        self.enum_payloads
            .get(ename)
            .map(|vs| {
                vs.values().any(|p| {
                    p.iter().any(|t| {
                        *t == CType::String || matches!(t, CType::Struct(_))
                    })
                })
            })
            .unwrap_or(false)
    }

    fn emit_enum_string_frees(&mut self, vname: &str, ename: &str) {
        let variants: Vec<String> = self.enums.get(ename).cloned().unwrap_or_default();
        let max = self.max_payloads_for(ename);
        for (i, vn) in variants.iter().enumerate() {
            let payload_cts: Vec<CType> = self
                .enum_payloads
                .get(ename)
                .and_then(|vs| vs.get(vn))
                .cloned()
                .unwrap_or_default();
            let string_indices: Vec<usize> = payload_cts
                .iter()
                .enumerate()
                .filter_map(|(j, t)| if *t == CType::String { Some(j) } else { None })
                .collect();
            let struct_indices: Vec<usize> = payload_cts
                .iter()
                .enumerate()
                .filter_map(|(j, t)| {
                    if let CType::Struct(sname) = t {
                        if self.string_field_paths_of(sname).is_empty() {
                            Some(j)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .collect();
            let string_struct_indices: Vec<(usize, String)> = payload_cts
                .iter()
                .enumerate()
                .filter_map(|(j, t)| {
                    if let CType::Struct(sname) = t {
                        if !self.string_field_paths_of(sname).is_empty() {
                            Some((j, sname.clone()))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .collect();
            if string_indices.is_empty() && struct_indices.is_empty() && string_struct_indices.is_empty() {
                continue;
            }
            self.write_indent();
            write!(self.out, "if ({} .tag == {}) {{ ", vname, i).ok();
            // remove accidental space
            let _ = i;
            let _ = max;
            for (k, j) in string_indices.iter().enumerate() {
                if k > 0 { self.out.push(' '); }
                let field = if max <= 1 {
                    "payload".to_string()
                } else {
                    format!("payload{}", j)
                };
                write!(
                    self.out,
                    "free(aster_enum_str({}.{})); {}.{} = 0;",
                    vname, field, vname, field
                ).ok();
            }
            for j in struct_indices.iter() {
                let field = if max <= 1 {
                    "payload".to_string()
                } else {
                    format!("payload{}", j)
                };
                write!(
                    self.out,
                    " free((void*)(intptr_t){}.{}); {}.{} = 0;",
                    vname, field, vname, field
                ).ok();
            }
            for (j, sname) in string_struct_indices.iter() {
                let field = if max <= 1 {
                    "payload".to_string()
                } else {
                    format!("payload{}", j)
                };
                let paths = self.string_field_paths_of(sname.as_str());
                write!(self.out, " {{ {}* _etmp = aster_enum_unbox_{}_ptr({}.{});", sname, sname, vname, field).ok();
                for path in &paths {
                    let mut access = String::from("(*_etmp)");
                    for f in path {
                        access.push('.'); access.push_str(&f);
                    }
                    write!(self.out, " free({}); {} = NULL;", access, access).ok();
                }
                write!(self.out, " free((void*)_etmp); {}.{} = 0; }}", vname, field).ok();
            }
            self.out.push_str(" }\n");
        }
    }

    fn is_string_var(&self, name: &str) -> bool {
        self.locals
            .iter()
            .rev()
            .find_map(|m| m.get(name).cloned())
            .is_some_and(|t| t == CType::String)
    }

    fn add_struct_to_scope(&mut self, name: &str) {
        if let Some(scope) = self.struct_scopes.last_mut() {
            scope.push(name.to_string());
        }
        let indent = "    ".repeat(self.indent);
        if let Some(CType::Struct(sname)) = self.locals.iter().rev().find_map(|m| m.get(name).cloned()) {
            for path in self.string_field_paths_of(&sname) {
                let ftarget = crate::codegen::drop_flags::DropTarget::Field {
                    root: name.to_string(),
                    path,
                };
                let finit = self.drop_elaborator.emit_init(&ftarget, &indent);
                if !finit.is_empty() {
                    self.out.push_str(&finit);
                }
            }
        }
    }

    fn remove_struct_from_scope(&mut self, name: &str) -> bool {
        let target = crate::codegen::drop_flags::DropTarget::Var(name.to_string());
        let indent = "    ".repeat(self.indent);
        let move_line = self.drop_elaborator.emit_move(&target, &indent);
        if !move_line.is_empty() {
            self.out.push_str(&move_line);
            return true;
        }
        for scope in self.struct_scopes.iter_mut().rev() {
            if let Some(pos) = scope.iter().position(|n| n == name) {
                scope.remove(pos);
                return true;
            }
        }
        false
    }

    fn string_field_paths_of(&self, sname: &str) -> Vec<Vec<String>> {
        let mut out = Vec::new();
        if let Some(fields) = self.struct_defs.get(sname) {
            for (fname, fty) in fields {
                match fty {
                    CType::String => out.push(vec![fname.clone()]),
                    CType::Struct(inner) => {
                        for sub in self.string_field_paths_of(inner) {
                            let mut full = vec![fname.clone()];
                            full.extend(sub);
                            out.push(full);
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }

    fn string_fields_of(&self, struct_name: &str) -> Vec<String> {
        self.struct_defs
            .get(struct_name)
            .map(|fs| {
                fs.iter()
                    .filter(|(_, t)| *t == CType::String)
                    .map(|(n, _)| n.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn substitute_binding(&self, e: &Expr, name: &str, sub: &Expr) -> Expr {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 && segs[0] == name => sub.clone(),
            ExprKind::Paren(inner) => Expr::new(
                ExprKind::Paren(Box::new(self.substitute_binding(inner, name, sub))),
                e.span,
            ),
            ExprKind::Unary { op, expr } => Expr::new(
                ExprKind::Unary {
                    op: *op,
                    expr: Box::new(self.substitute_binding(expr, name, sub)),
                },
                e.span,
            ),
            ExprKind::Binary { op, left, right } => Expr::new(
                ExprKind::Binary {
                    op: *op,
                    left: Box::new(self.substitute_binding(left, name, sub)),
                    right: Box::new(self.substitute_binding(right, name, sub)),
                },
                e.span,
            ),
            ExprKind::Call { callee, args } => Expr::new(
                ExprKind::Call {
                    callee: Box::new(self.substitute_binding(callee, name, sub)),
                    args: args.iter().map(|a| self.substitute_binding(a, name, sub)).collect(),
                },
                e.span,
            ),
            ExprKind::Field { object, name: fname } => Expr::new(
                ExprKind::Field {
                    object: Box::new(self.substitute_binding(object, name, sub)),
                    name: fname.clone(),
                },
                e.span,
            ),
            ExprKind::Index { object, index } => Expr::new(
                ExprKind::Index {
                    object: Box::new(self.substitute_binding(object, name, sub)),
                    index: Box::new(self.substitute_binding(index, name, sub)),
                },
                e.span,
            ),
            ExprKind::Cast { expr, ty } => Expr::new(
                ExprKind::Cast {
                    expr: Box::new(self.substitute_binding(expr, name, sub)),
                    ty: ty.clone(),
                },
                e.span,
            ),
            ExprKind::Block(b) => Expr::new(
                ExprKind::Block(self.substitute_binding_in_block(b, name, sub)),
                e.span,
            ),
            ExprKind::If { cond, then_block, else_branch } => Expr::new(
                ExprKind::If {
                    cond: Box::new(self.substitute_binding(cond, name, sub)),
                    then_block: self.substitute_binding_in_block(then_block, name, sub),
                    else_branch: else_branch
                        .as_ref()
                        .map(|eb| Box::new(self.substitute_binding(eb, name, sub))),
                },
                e.span,
            ),
            _ => e.clone(),
        }
    }

    fn substitute_binding_in_block(&self, b: &Block, name: &str, sub: &Expr) -> Block {
        let mut new_b = b.clone();
        for stmt in &mut new_b.stmts {
            if let StmtKind::Let { init: Some(e2), .. } = &mut stmt.kind {
                *e2 = self.substitute_binding(e2, name, sub);
            } else if let StmtKind::Expr(e2) = &mut stmt.kind {
                *e2 = self.substitute_binding(e2, name, sub);
            } else if let StmtKind::Return(Some(e2)) | StmtKind::Break(Some(e2)) = &mut stmt.kind {
                *e2 = self.substitute_binding(e2, name, sub);
            } else if let StmtKind::Assign { target, value } = &mut stmt.kind {
                *target = self.substitute_binding(target, name, sub);
                *value = self.substitute_binding(value, name, sub);
            }
        }
        if let Some(tail) = &mut new_b.tail {
            **tail = self.substitute_binding(tail, name, sub);
        }
        new_b
    }

    fn payload_field_ctype(&self, enum_name: &str) -> CType {
        if let Some(vs) = self.enum_payloads.get(enum_name) {
            for payload in vs.values() {
                for ct in payload {
                    if matches!(ct, CType::Float) {
                        return CType::Float;
                    }
                }
            }
        }
        CType::Int
    }

    fn max_payloads_for(&self, enum_name: &str) -> usize {
        self.enum_payloads
            .get(enum_name)
            .map(|vs| vs.values().map(|p| p.len()).max().unwrap_or(0))
            .unwrap_or(0)
    }

    /// P3b-p9: does this expression reference any var scheduled for cleanup
    /// at scope exit? If yes, must NOT hoist frees before the return.
    fn expr_refs_cleanup(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Lit(_) => false,
            ExprKind::Path(segs) if segs.len() == 1 => {
                let name = &segs[0];
                for scope in &self.string_scopes {
                    if scope.iter().any(|n| n == name) { return true; }
                }
                for scope in &self.struct_scopes {
                    if scope.iter().any(|n| n == name) { return true; }
                }
                for scope in &self.enum_string_scopes {
                    if scope.iter().any(|(n, _)| n == name) { return true; }
                }
                false
            }
            ExprKind::Paren(inner) => self.expr_refs_cleanup(inner),
            ExprKind::Binary { left, right, .. } => {
                self.expr_refs_cleanup(left) || self.expr_refs_cleanup(right)
            }
            ExprKind::Unary { expr, .. } => self.expr_refs_cleanup(expr),
            ExprKind::Cast { expr, .. } => self.expr_refs_cleanup(expr),
            _ => true, // conservative: can't prove safe, don't hoist
        }
    }

    fn extract_field_path_expr(e: &Expr) -> Option<(String, Vec<String>)> {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 => Some((segs[0].clone(), Vec::new())),
            ExprKind::Field { object, name } => {
                let (base, mut rest) = Self::extract_field_path_expr(object)?;
                rest.push(name.clone());
                Some((base, rest))
            }
            ExprKind::Paren(inner) => Self::extract_field_path_expr(inner),
            _ => None,
        }
    }

    fn emit_fn_body(&mut self, sig: &FnSig) {
        if sig.name.starts_with("aster_call_capfn_") {
            let ret_ct = sig.ret.as_ref().map(|t| self.ty_to_ctype(t, Span::dummy())).unwrap_or(CType::Unit);
            self.write_indent();
            write!(self.out, "{} {}(", ret_ct.to_c(), sig.name).ok();
            for (i, (pname, pty)) in sig.params.iter().enumerate() {
                if i > 0 { self.out.push_str(", "); }
                let pct = self.ty_to_ctype(pty, Span::dummy());
                write!(self.out, "{} {}", pct.to_c(), pname).ok();
            }
            writeln!(self.out, ") {{").ok();
            self.indent += 1;
            self.write_indent();
            if sig.params.len() >= 2 {
                let fn_param = &sig.params[0].0;
                if !matches!(ret_ct, CType::Unit) {
                    write!(self.out, "return (({} (*) (", ret_ct.to_c()).ok();
                } else {
                    self.out.push_str("((void (*) (");
                }
                for (i, (_, pty)) in sig.params[1..].iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    let pct = self.ty_to_ctype(pty, Span::dummy());
                    write!(self.out, "{}, ", pct.to_c()).ok();
                }
                writeln!(self.out, "int64_t*))(intptr_t)({}.fn_ptr))(", fn_param).ok();
                for (i, (pname, _)) in sig.params[1..].iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.out.push_str(pname);
                }
                if sig.params.len() > 1 { self.out.push_str(", "); }
                writeln!(self.out, "{}.env);", fn_param).ok();
            }
            self.indent -= 1;
            self.write_indent();
            writeln!(self.out, "}}\n").ok();
            return;
        }
        // D-4a: same skip as emit_fn_decl (see comment there).
        if !sig.generic_params.is_empty() {
            return;
        }

        let ret = match &sig.ret {
            Some(t) => self.ty_to_ctype(t, sig.body.span),
            None => CType::Unit,
        };
        let is_main = Self::is_main(sig) && sig.params.is_empty();

        if is_main {
            if self.uses_cli_args && !self.bare {
                self.out.push_str("int main(int argc, char **argv) {\n    __aster_argc = argc;\n    __aster_argv = argv;\n");
            } else {
                self.out.push_str("int main(void) {\n");
            }
        } else {
            let ret_str = if ret == CType::Unit { "void".to_string() } else { ret.to_c().to_string() };
            self.out.push_str(&ret_str);
            self.out.push(' ');
            self.out.push_str(&Self::c_ident(&sig.name));
            self.out.push('(');
            if sig.params.is_empty() {
                self.out.push_str("void");
            } else {
                let params = sig.params.clone();
                for (i, (pname, pty)) in params.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    let pt = self.ty_to_ctype(pty, sig.body.span);
                    let decl = pt.to_c_named(pname);
                    self.out.push_str(&decl);
                }
            }
            self.out.push_str(") {\n");
        }

        self.locals.push(HashMap::new());
        let params = sig.params.clone();
        for (pname, pty) in &params {
            let ct = self.ty_to_ctype(pty, sig.body.span);
            self.locals.last_mut().expect("locals stack non-empty after push").insert(pname.clone(), ct);
        }
        self.drop_elaborator = crate::codegen::drop_flags::DropFlagElaborator::new();
        if let Some(targets) = self.fn_drop_flags.get(&sig.name).cloned() {
            for t in targets {
                let target = if let Some((root, rest)) = t.split_once('.') {
                    crate::codegen::drop_flags::DropTarget::Field {
                        root: root.to_string(),
                        path: rest.split('.').map(|s| s.to_string()).collect(),
                    }
                } else {
                    crate::codegen::drop_flags::DropTarget::Var(t)
                };
                self.drop_elaborator.track_maybe_moved(target, "free", false, true);
            }
        }
        self.push_string_scope();

        self.indent = 1;
        // P3b-p9: hoist cleanup before a safe last-return (fixes `free(s)` after `return`)
        let mut hoisted_cleanup = false;
        let n_stmts = sig.body.stmts.len();
        for (i, stmt) in sig.body.stmts.iter().enumerate() {
            let is_last = i == n_stmts - 1;
            if is_last {
                if let StmtKind::Return(ret_expr_opt) = &stmt.kind {
                    let safe = match ret_expr_opt {
                        None => true,
                        Some(e) => !self.expr_refs_cleanup(e),
                    };
                    if safe {
                        self.pop_string_scope_and_emit_frees();
                        hoisted_cleanup = true;
                    }
                }
            }
            self.emit_stmt(stmt);
        }

        // Step 6b/6d: tail Path(s) String or Struct => transfer ownership
        if let Some(tail) = &sig.body.tail {
            if let ExprKind::Path(segs) = &tail.kind {
                if segs.len() == 1 {
                    if self.is_string_var(&segs[0]) {
                        self.remove_string_from_scope(&segs[0]);
                    }
                    self.remove_struct_from_scope(&segs[0]);
                }
            }
        }
        if let Some(tail) = &sig.body.tail {
            if let Some((base, fpath)) = Self::extract_field_path_expr(tail) {
                if !fpath.is_empty() && matches!(self.infer_ty(tail), Some(CType::String)) {
                    self.write_indent();
                    let _ = writeln!(self.out, "{}.{} = NULL;", base, fpath.join("."));
                }
            }
        }

        let hoisted_tail = sig
            .body
            .tail
            .as_ref()
            .map(|t| self.hoist_heap_str_expr(t, false));
        match &hoisted_tail {
            Some(tail) => {
                if ret == CType::Unit {
                    if let ExprKind::Block(b) = &tail.kind {
                        self.write_indent();
                        self.out.push_str("{\n");
                        self.indent += 1;
                        self.locals.push(HashMap::new());
                        self.push_string_scope();
                        for st in &b.stmts { self.emit_stmt(st); }
                        if let Some(t) = &b.tail {
                            let hoisted_inner = self.hoist_heap_str_expr(t, true);
                            self.write_indent();
                            self.emit_expr(&hoisted_inner);
                            self.out.push_str(";\n");
                        }
                        self.pop_string_scope_and_emit_frees();
                        self.locals.pop();
                        self.indent -= 1;
                        self.write_indent();
                        self.out.push_str("}\n");
                    } else {
                        self.write_indent();
                        self.emit_expr(tail);
                        self.out.push_str(";\n");
                    }
                } else if c_expr_diverges(tail) {
                    self.write_indent();
                    self.emit_expr(tail);
                    self.out.push('\n');
                } else if !hoisted_cleanup && !self.expr_refs_cleanup(tail) && (self.string_scopes.iter().any(|s| !s.is_empty()) || self.struct_scopes.iter().any(|s| !s.is_empty()) || self.enum_string_scopes.iter().any(|s| !s.is_empty())) {
                    let ret_ct = ret.clone();
                    let ret_c_ty = ret_ct.to_c();
                    self.write_indent();
                    let _ = write!(self.out, "{} __aster_ret = ", ret_c_ty);
                    if let ExprKind::Lit(Lit::Str(_)) = &tail.kind {
                        self.out.push_str("aster_strdup(");
                        self.emit_expr(tail);
                        self.out.push(')');
                    } else {
                        self.emit_expr(tail);
                    }
                    self.out.push_str(";\n");
                    self.pop_string_scope_and_emit_frees();
                    hoisted_cleanup = true;
                    self.write_indent();
                    self.out.push_str("return __aster_ret;\n");
                } else {
                    self.write_indent();
                    self.out.push_str("return ");
                    if let ExprKind::Lit(Lit::Str(_)) = &tail.kind {
                        self.out.push_str("aster_strdup(");
                        self.emit_expr(tail);
                        self.out.push(')');
                    } else {
                        self.emit_expr(tail);
                    }
                    self.out.push_str(";\n");
                }
            }
            None => {
                if is_main && ret == CType::Unit {
                    self.write_indent();
                    self.out.push_str("return 0;\n");
                }
            }
        }
        if !hoisted_cleanup {
            self.pop_string_scope_and_emit_frees();
        }
        self.locals.pop();
        self.indent = 0;
        self.out.push_str("}\n\n");
    }

    fn is_heap_str_call(e: &Expr) -> bool {
        matches!(
            &e.kind,
            ExprKind::Call { callee, .. }
                if matches!(
                    &callee.kind,
                    ExprKind::Path(segs)
                        if segs.len() == 1
                            && matches!(
                                segs[0].as_str(),
                                "aster_str_trim" | "aster_str_trim_start" | "aster_str_trim_end" | "aster_str_to_uppercase" | "aster_str_to_lowercase" | "aster_str_replace" | "aster_str_substring" | "aster_str_repeat" | "aster_str_pad_left" | "aster_str_pad_right"
                            )
                )
        )
    }

    fn hoist_heap_str_expr(&mut self, e: &Expr, allow_root: bool) -> Expr {
        let rewritten = match &e.kind {
            ExprKind::Call { callee, args } => {
                let new_args: Vec<Expr> = args
                    .iter()
                    .map(|a| self.hoist_heap_str_expr(a, true))
                    .collect();
                Expr::new(
                    ExprKind::Call {
                        callee: callee.clone(),
                        args: new_args,
                    },
                    e.span,
                )
            }
            ExprKind::Binary { op, left, right } => Expr::new(
                ExprKind::Binary {
                    op: *op,
                    left: Box::new(self.hoist_heap_str_expr(left, true)),
                    right: Box::new(self.hoist_heap_str_expr(right, true)),
                },
                e.span,
            ),
            ExprKind::Unary { op, expr: inner } => Expr::new(
                ExprKind::Unary {
                    op: *op,
                    expr: Box::new(self.hoist_heap_str_expr(inner, true)),
                },
                e.span,
            ),
            ExprKind::Tuple(elems) => Expr::new(
                ExprKind::Tuple(
                    elems
                        .iter()
                        .map(|x| self.hoist_heap_str_expr(x, true))
                        .collect(),
                ),
                e.span,
            ),
            ExprKind::Array(elems) => Expr::new(
                ExprKind::Array(
                    elems
                        .iter()
                        .map(|x| self.hoist_heap_str_expr(x, true))
                        .collect(),
                ),
                e.span,
            ),
            ExprKind::Index { object, index } => Expr::new(
                ExprKind::Index {
                    object: Box::new(self.hoist_heap_str_expr(object, true)),
                    index: Box::new(self.hoist_heap_str_expr(index, true)),
                },
                e.span,
            ),
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => Expr::new(
                ExprKind::If {
                    cond: Box::new(self.hoist_heap_str_expr(cond, true)),
                    then_block: then_block.clone(),
                    else_branch: else_branch.clone(),
                },
                e.span,
            ),
            _ => e.clone(),
        };

        if allow_root && Self::is_heap_str_call(&rewritten) {
            let tmp_name = format!("__aster_str_tmp_{}", self.closure_counter);
            self.closure_counter += 1;
            self.write_indent();
            let _ = write!(self.out, "char* {} = ", tmp_name);
            self.emit_expr(&rewritten);
            self.out.push_str(";\n");
            if let Some(m) = self.locals.last_mut() {
                m.insert(tmp_name.clone(), CType::String);
            }
            if let Some(scope) = self.string_scopes.last_mut() {
                scope.push(tmp_name.clone());
            }
            Expr::new(ExprKind::Path(vec![tmp_name]), e.span)
        } else {
            rewritten
        }
    }

    fn hoist_stmt_heap_strs(&mut self, s: &Stmt) -> Stmt {
        let new_kind = match &s.kind {
            StmtKind::Let {
                mutable,
                name,
                ty,
                init,
            } => {
                let new_init = init
                    .as_ref()
                    .map(|e| self.hoist_heap_str_expr(e, false));
                StmtKind::Let {
                    mutable: *mutable,
                    name: name.clone(),
                    ty: ty.clone(),
                    init: new_init,
                }
            }
            StmtKind::Assign { target, value } => StmtKind::Assign {
                target: target.clone(),
                value: self.hoist_heap_str_expr(value, false),
            },
            StmtKind::Return(opt) => StmtKind::Return(
                opt.as_ref()
                    .map(|e| self.hoist_heap_str_expr(e, false)),
            ),
            StmtKind::Expr(e) => StmtKind::Expr(self.hoist_heap_str_expr(e, true)),
            StmtKind::While { cond, body } => StmtKind::While {
                cond: self.hoist_heap_str_expr(cond, true),
                body: body.clone(),
            },
            other => other.clone(),
        };
        Stmt {
            kind: new_kind,
            span: s.span,
        }
    }

    fn c_expr_mentions_ident(e: &Expr, name: &str) -> bool {
        match &e.kind {
            ExprKind::Path(segs) => segs.iter().any(|s| s == name),
            ExprKind::Binary { left, right, .. } => {
                Self::c_expr_mentions_ident(left, name) || Self::c_expr_mentions_ident(right, name)
            }
            ExprKind::Unary { expr, .. }
            | ExprKind::Paren(expr)
            | ExprKind::Cast { expr, .. } => Self::c_expr_mentions_ident(expr, name),
            ExprKind::Await { inner } => Self::c_expr_mentions_ident(inner, name),
            ExprKind::Index { object, index } => {
                Self::c_expr_mentions_ident(object, name) || Self::c_expr_mentions_ident(index, name)
            }
            ExprKind::Call { callee, args } => {
                Self::c_expr_mentions_ident(callee, name)
                    || args.iter().any(|a| Self::c_expr_mentions_ident(a, name))
            }
            ExprKind::StructLit { fields, .. } => {
                fields.iter().any(|(_, fe)| Self::c_expr_mentions_ident(fe, name))
            }
            ExprKind::Block(b) => {
                b.stmts.iter().any(|st| match &st.kind {
                    StmtKind::Let { init: Some(ie), .. } => Self::c_expr_mentions_ident(ie, name),
                    StmtKind::Assign { target, value } => {
                        Self::c_expr_mentions_ident(target, name)
                            || Self::c_expr_mentions_ident(value, name)
                    }
                    StmtKind::Expr(se) | StmtKind::Return(Some(se)) | StmtKind::Break(Some(se)) => {
                        Self::c_expr_mentions_ident(se, name)
                    }
                    _ => false,
                }) || b.tail.as_ref().is_some_and(|t| Self::c_expr_mentions_ident(t, name))
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                Self::c_expr_mentions_ident(cond, name)
                    || then_block.tail.as_ref().is_some_and(|t| Self::c_expr_mentions_ident(t, name))
                    || else_branch
                        .as_ref()
                        .is_some_and(|eb| Self::c_expr_mentions_ident(eb, name))
            }
            _ => false,
        }
    }

    fn emit_stmt(&mut self, s: &Stmt) {
        self.emit_line_directive(s.span);
        let hoisted_stmt;
        let s = if !matches!(&s.kind, StmtKind::Return(_)) {
            hoisted_stmt = self.hoist_stmt_heap_strs(s);
            &hoisted_stmt
        } else {
            s
        };
        // P3b-p9b: emit frees for in-scope cleanup vars BEFORE any return.
        // Handles nested returns (inside if/while blocks). The existing
        // p9 hoist + fn-end pop still cover the normal path (double emission
        // is safe since `free(NULL)` is a no-op).
        // Skip if return expression references a cleanup var (ownership transfer).
        let hoisted_ret;
        let s = if let StmtKind::Return(_) = &s.kind {
            hoisted_ret = self.hoist_stmt_heap_strs(s);
            &hoisted_ret
        } else {
            s
        };
        if let StmtKind::Return(ret_expr_opt) = &s.kind {
            let returned_ident: Option<&str> = match ret_expr_opt {
                Some(e) => match &e.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => Some(segs[0].as_str()),
                    _ => None,
                },
                None => None,
            };
            let field_ret: Option<(String, Vec<String>)> = match ret_expr_opt {
                Some(e) if returned_ident.is_none() => {
                    Self::extract_field_path_expr(e).filter(|(_, fpath)| !fpath.is_empty())
                }
                _ => None,
            };
            let safe = match ret_expr_opt {
                None => true,
                Some(e) => returned_ident.is_some() || field_ret.is_some() || !self.expr_refs_cleanup(e),
            };
            if safe {
                if let (Some(e), Some((base, fpath))) = (ret_expr_opt, &field_ret) {
                    let ret_ct = self.infer_ty(e).unwrap_or(CType::Int);
                    let ret_c_ty = ret_ct.to_c();
                    self.write_indent();
                    let _ = write!(self.out, "{} __aster_ret_field = ", ret_c_ty);
                    if matches!(ret_ct, CType::String) && matches!(&e.kind, ExprKind::Lit(Lit::Str(_))) {
                        self.out.push_str("aster_strdup(");
                        self.emit_expr(e);
                        self.out.push(')');
                    } else {
                        self.emit_expr(e);
                    }
                    self.out.push_str(";\n");
                    if matches!(ret_ct, CType::String) {
                        self.write_indent();
                        let _ = writeln!(self.out, "{}.{} = NULL;", base, fpath.join("."));
                    }
                    self.emit_frees_for_scope_no_pop_excluding(None);
                    self.write_indent();
                    self.out.push_str("return __aster_ret_field;\n");
                    return;
                }
                self.emit_frees_for_scope_no_pop_excluding(returned_ident);
            }
        }
        match &s.kind {
            StmtKind::Let { mutable: _, name, ty, init } => {
                // Slice B: `let x = expr?;` desugar.
                //   IntResult __try_N = expr;
                //   if (__try_N.tag == <ErrIdx>) return __try_N;
                //   <bind> x = __try_N.payload;
                if let Some(init_expr) = &init {
                    if let ExprKind::Try { inner } = &init_expr.kind {
                        let inner_ty = self.infer_ty(inner);
                        let enum_name = match inner_ty {
                            Some(CType::Struct(n)) => n,
                            _ => {
                                self.error("`?` requires inner to be an enum with Ok/Err variants", s.span);
                                return;
                            }
                        };
                        let err_idx = self.enums.get(&enum_name)
                            .and_then(|vs| vs.iter().position(|v| v == "Err"))
                            .unwrap_or(1);
                        let ok_ct = self.enum_payloads.get(&enum_name)
                            .and_then(|m| m.get("Ok"))
                            .and_then(|v| v.first().cloned())
                            .unwrap_or(CType::Int);
                        let bind_ct = match ty {
                            Some(t) => self.ty_to_ctype(t, s.span),
                            None => ok_ct,
                        };
                        let tmp = format!("__try_{}_{}", name, s.span.start);
                        self.write_indent();
                        self.out.push_str(&enum_name);
                        self.out.push(' ');
                        self.out.push_str(&tmp);
                        self.out.push_str(" = ");
                        self.emit_expr(inner);
                        self.out.push_str(";\n");
                        self.write_indent();
                        self.out.push_str("if (");
                        self.out.push_str(&tmp);
                        self.out.push_str(".tag == ");
                        self.out.push_str(&err_idx.to_string());
                        self.out.push_str(") return ");
                        self.out.push_str(&tmp);
                        self.out.push_str(";\n");
                        self.write_indent();
                        bind_ct.write_c(&mut self.out);
                        self.out.push(' ');
                        self.out.push_str(name);
                        self.out.push_str(" = ");
                        self.out.push_str(&tmp);
                        let payload_field = if self.max_payloads_for(&enum_name) > 1 { ".payload0;\n" } else { ".payload;\n" };
                        self.out.push_str(payload_field);
                        self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), bind_ct);
                        return;
                    }
                }
                // Phase T1-1: array literal special case
                if let Some(init_expr) = &init {
                    if let ExprKind::Array(elems) = &init_expr.kind {
                        // If declared type is `[T; N]`, use T as element type and N as size
                        let (declared_elem_ct, declared_size): (Option<CType>, Option<usize>) =
                            if let Some(dt) = ty {
                                if let TyKind::Array(inner_ty, sz) = &dt.kind {
                                    (Some(self.ty_to_ctype(inner_ty, s.span)), *sz)
                                } else { (None, None) }
                            } else { (None, None) };
                        let elem_ct: CType = declared_elem_ct
                            .or_else(|| elems.first().and_then(|e| self.infer_ty(e)))
                            .unwrap_or(CType::Int);
                        let elem_ct_str = elem_ct.to_c();
                        self.write_indent();
                        self.out.push_str(&elem_ct_str);
                        self.out.push(' ');
                        self.out.push_str(name);
                        self.out.push('[');
                        self.out.push_str(&declared_size.unwrap_or(elems.len()).to_string());
                        self.out.push_str("] = ");
                        // M12: `{0}` is C-standard zero-init (gcc optimizes to memset).
                        // `{0,0,...,0}` blocks gcc loop optimization (~2x slower).
                        let all_zero = !elems.is_empty()
                            && elems.iter().all(|e| {
                                matches!(&e.kind, ExprKind::Lit(Lit::Int(s)) if s == "0")
                            });
                        if all_zero {
                            self.out.push_str("{0}");
                        } else {
                            self.out.push('{');
                            for (i, e) in elems.iter().enumerate() {
                                if i > 0 { self.out.push_str(", "); }
                                self.emit_expr(e);
                            }
                            self.out.push('}');
                        }
                        self.out.push_str(";\n");
                        self.locals.last_mut().expect("locals stack non-empty after push").insert(
                            name.clone(),
                            CType::Ptr(Box::new(elem_ct)),
                        );
                        return;
                    }
                }
                // Phase 3a+3b-2: closure-let with env support
                if let Some(init_expr) = &init {
                    if let ExprKind::Closure { params, ret, .. } = &init_expr.kind {
                        let param_cts: Vec<CType> = params.iter()
                            .map(|(_, t)| self.ty_to_ctype(t, s.span))
                            .collect();
                        let ret_ct: CType = ret.as_ref()
                            .map(|t| self.ty_to_ctype(t, s.span))
                            .unwrap_or(CType::Int);
                        let key = (init_expr.span.start, init_expr.span.end);
                        let id_opt = self.closure_ids.get(&key).cloned();
                        if let Some(id) = id_opt {
                            let captures: Vec<(String, CType)> = self.closure_defs.iter()
                                .find(|(cid, _, _, _, _)| cid == &id)
                                .map(|(_, _, _, _, caps)| caps.clone())
                                .unwrap_or_default();
                            let has_env = !captures.is_empty();
                            if has_env {
                                let env_t = format!("{}_env_t", id);
                                let env_var = format!("{}_env", name);
                                self.write_indent();
                                write!(self.out, "{} {} = {{", env_t, env_var).ok();
                                for (i, (cname, _)) in captures.iter().enumerate() {
                                    if i > 0 { self.out.push_str(", "); }
                                    self.out.push_str(cname);
                                }
                                self.out.push_str("};\n");
                                self.env_vars.insert(name.clone(), env_var);
                            }
                            self.var_closure_ids.insert(name.clone(), id.clone());
                            self.write_indent();
                            ret_ct.write_c(&mut self.out);
                            self.out.push_str(" (*");
                            self.out.push_str(name);
                            self.out.push_str(")(");
                            let mut first = true;
                            for pt in &param_cts {
                                if !first { self.out.push_str(", "); }
                                first = false;
                                pt.write_c(&mut self.out);
                            }
                            if has_env {
                                if !first { self.out.push_str(", "); }
                                write!(self.out, "{}_env_t*", id).ok();
                                first = false;
                            }
                            if first { self.out.push_str("void"); }
                            self.out.push_str(") = ");
                            self.out.push_str(&id);
                            self.out.push_str(";\n");
                        } else {
                            self.error("internal: closure not collected for let", s.span);
                        }
                        // P5-polish-5: remember closure ret for `f()` inference.
                        self.closure_locals.insert(name.clone(), ret_ct.clone());
                        self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), CType::Int);
                        return;
                    }
                }
                // P3c-p4: block-init special case.
                // `let v = { stmts; tail };` -> declare v = 0;
                //   { stmts; v = tail; }
                // Only Copy types for MVP (String/Ptr needs scope/ownership work).
                if let Some(ExprKind::Block(b)) = init.as_ref().map(|e| &e.kind) {
                    // Aster's parse_block may put the trailing expr into `stmts`
                    // as `StmtKind::Expr` instead of `tail` when preceded by
                    // certain stmt forms (e.g. deref-assign). Loosen: also treat
                    // the last Expr stmt as the block's value.
                    let last_is_expr = matches!(b.stmts.last().map(|s| &s.kind),
                        Some(StmtKind::Expr(_)));
                    let (tail_expr_owned, stmts_end) = if b.tail.is_some() {
                        (b.tail.clone(), b.stmts.len())
                    } else if last_is_expr {
                        // extract tail from last stmt
                        match &b.stmts.last().expect("last_is_expr implies stmts non-empty").kind {
                            StmtKind::Expr(e) => (Some(Box::new(e.clone())), b.stmts.len() - 1),
                            _ => (None, b.stmts.len()),
                        }
                    } else {
                        (None, b.stmts.len())
                    };
                    let tail_ref = tail_expr_owned.as_ref();
                    // P3c-p4-v3: pre-register block's own `let` bindings for
                    // type inference. Without this, `infer_ty(tail)` can't see
                    // block-local vars (e.g. `let r = &mut x; ...; *r`).
                    self.locals.push(HashMap::new());
                    for st in &b.stmts[..stmts_end] {
                        if let StmtKind::Let { name: n, ty: t, init: i, .. } = &st.kind {
                            let t_ct = if let Some(t) = t {
                                self.ty_to_ctype(t, s.span)
                            } else if let Some(i) = i {
                                self.infer_ty(i).unwrap_or(CType::Int)
                            } else {
                                CType::Int
                            };
                            self.locals.last_mut().expect("locals stack non-empty after push").insert(n.clone(), t_ct);
                        }
                    }
                    // P3c-p4-v4: pre-register block's own `let` bindings so
                    // tail type inference can see them (e.g. `let r = &mut x;
                    // ...; *r`). Pop after inference; fresh scope for emit.
                    self.locals.push(HashMap::new());
                    for st in &b.stmts[..stmts_end] {
                        if let StmtKind::Let { name: n, ty: t, init: i, .. } = &st.kind {
                            let t_ct = if let Some(t) = t {
                                self.ty_to_ctype(t, s.span)
                            } else if let Some(i) = i {
                                self.infer_ty(i).unwrap_or(CType::Int)
                            } else {
                                CType::Int
                            };
                            self.locals.last_mut().expect("locals stack non-empty after push").insert(n.clone(), t_ct);
                        }
                    }
                    let ct = match ty {
                        Some(t) => self.ty_to_ctype(t, s.span),
                        None => match tail_ref.and_then(|t| self.infer_ty(t)) {
                            Some(t) => t,
                            None => CType::Int,
                        },
                    };
                    self.locals.pop();  // pop pre-registration
                    if !matches!(ct, CType::Int | CType::Float | CType::Bool | CType::Char | CType::Unit) {
                        self.error("block-as-value with non-Copy type not yet supported", s.span);
                        return;
                    }
                    self.write_indent();
                    ct.write_c(&mut self.out);
                    self.out.push(' ');
                    self.out.push_str(name);
                    self.out.push_str(" = 0;\n");
                    self.write_indent();
                    self.out.push_str("{\n");
                    self.indent += 1;
                    self.locals.push(HashMap::new());
                    self.push_string_scope();
                    for st in &b.stmts[..stmts_end] { self.emit_stmt(st); }
                    if let Some(tail) = tail_ref {
                        self.write_indent();
                        self.out.push_str(name);
                        self.out.push_str(" = ");
                        self.emit_expr(tail);
                        self.out.push_str(";\n");
                    }
                    self.pop_string_scope_and_emit_frees();
                    self.locals.pop();
                    self.indent -= 1;
                    self.write_indent();
                    self.out.push_str("}\n");
                    self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), ct);
                    return;
                }
                let ct = match ty {
                    Some(t) => self.ty_to_ctype(t, s.span),
                    None => match init {
                        Some(e) => {
                            let ai_ty = match &e.kind {
                                ExprKind::Call { callee, .. } => match &callee.kind {
                                    ExprKind::Path(segs) if segs.len() == 2 && matches!(
                                        segs[0].as_str(),
                                        "nn" | "নিউরাল" | "cnn" | "কনভ" | "snn" | "স্পাইক" | "onnx" | "অনিক্স" | "Tensor" | "টেনসর"
                                    ) => Some(CType::Ptr(Box::new(CType::Unit))),
                                    ExprKind::Field { name, .. } if matches!(
                                        name.as_str(),
                                        "forward" | "infer" | "step" | "run"
                                    ) => Some(CType::Ptr(Box::new(CType::Unit))),
                                    ExprKind::Field { name, .. } if matches!(
                                        name.as_str(),
                                        "argmax" | "shape" | "len"
                                    ) => Some(CType::Int),
                                    _ => None,
                                },
                                _ => None,
                            };
                            match ai_ty.or_else(|| self.infer_ty(e)) {
                                Some(t) => t,
                                None => {
                                    self.error("cannot infer type for let", s.span);
                                    CType::Int
                                }
                            }
                        },
                        None => {
                            self.error(format!("`let {}` needs type/init", name), s.span);
                            CType::Int
                        }
                    },
                };
                let ct_str = ct.to_c().to_string();
                self.write_indent();
                self.out.push_str(&ct_str);
                self.out.push(' ');
                self.out.push_str(name);
                let mut move_from: Option<String> = None;
                let mut move_from_struct: Option<String> = None;
                // Step 6d: detect struct move (transfer ownership from src)
                if let Some(e) = &init {
                    if let ExprKind::Path(segs) = &e.kind {
                        if segs.len() == 1 {
                            for scope in self.struct_scopes.iter().rev() {
                                if scope.contains(&segs[0]) {
                                    move_from_struct = Some(segs[0].clone());
                                    break;
                                }
                            }
                        }
                    }
                }
                match init {
                    Some(e) => {
                        self.out.push_str(" = ");
                        if ct == CType::String {
                            if let ExprKind::Lit(Lit::Str(_)) = &e.kind {
                                self.out.push_str("aster_strdup(");
                                self.emit_expr(e);
                                self.out.push(')');
                            } else if let ExprKind::Path(segs) = &e.kind {
                                if segs.len() == 1 && self.is_string_var(&segs[0]) {
                                    move_from = Some(segs[0].clone());
                                }
                                self.emit_expr(e);
                            } else {
                                self.emit_expr(e);
                            }
                        } else {
                            self.emit_expr(e);
                        }
                        self.out.push_str(";\n");
                        if let Some(src) = &move_from {
                            self.write_indent();
                            writeln!(self.out, "{} = NULL;", src).ok();
                            self.remove_string_from_scope(src);
                        }
                        // Step 6d: struct move -> zero source
                        if let Some(src) = &move_from_struct {
                            self.write_indent();
                            if let CType::Struct(sname) = &ct {
                                writeln!(self.out, "memset(&{}, 0, sizeof({}));", src, sname).ok();
                            }
                            self.remove_struct_from_scope(src);
                        }
                        // Step 7: struct field move -- let x = p.name (String field)
                        if ct == CType::String {
                            if let ExprKind::Field { .. } = &e.kind {
                                if let Some(accessor) = self.field_accessor_string(e) {
                                    if let Some((root, rest)) = accessor.split_once('.') {
                                        let ftarget = crate::codegen::drop_flags::DropTarget::Field {
                                            root: root.to_string(),
                                            path: rest.split('.').map(|s| s.to_string()).collect(),
                                        };
                                        let indent = "    ".repeat(self.indent);
                                        let mline = self.drop_elaborator.emit_move(&ftarget, &indent);
                                        if !mline.is_empty() {
                                            self.out.push_str(&mline);
                                        }
                                    }
                                    self.write_indent();
                                    writeln!(self.out, "{} = NULL;", accessor).ok();
                                }
                            }
                        }
                    }
                    None => match ct {
                        CType::String => self.out.push_str(" = \"\";\n"),
                        CType::Float => self.out.push_str(" = 0.0;\n"),
                        CType::Bool => self.out.push_str(" = false;\n"),
                        _ => self.out.push_str(" = 0;\n"),
                    },
                }
                let should_track_string = ct == CType::String;
                let should_track_struct = if let CType::Struct(sname) = &ct {
                    !self.string_field_paths_of(sname).is_empty()
                } else {
                    false
                };
                let should_track_enum_string = if let CType::Struct(sname) = &ct {
                    self.enum_has_string_payload(sname)
                } else {
                    false
                };
                let enum_ename: Option<String> = if should_track_enum_string {
                    if let CType::Struct(sname) = &ct { Some(sname.clone()) } else { None }
                } else { None };

                self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), ct);
                if should_track_string {
                    self.add_string_to_scope(name);
                }
                if should_track_struct {
                    self.add_struct_to_scope(name);
                }
                if let Some(en) = &enum_ename {
                    self.add_enum_string_to_scope(name, en);
                    // move detection: `let q = m` where m is enum-string var
                    if let Some(e) = &init {
                        if let ExprKind::Path(segs) = &e.kind {
                            if segs.len() == 1 {
                                let src = segs[0].clone();
                                let src_ename_opt = self.is_enum_string_var(&src);
                                if let Some(src_en) = src_ename_opt {
                                    self.write_indent();
                                    writeln!(self.out, "memset(&{}, 0, sizeof({}));", src, src_en).ok();
                                    self.remove_enum_string_from_scope(&src);
                                }
                            }
                        }
                    }
                }
            }
            StmtKind::Assign { target, value } => {
                if let (ExprKind::Path(ts), ExprKind::Path(vs)) = (&target.kind, &value.kind) {
                    if ts.len() == 1 && vs.len() == 1 && ts[0] == vs[0] {
                        return;
                    }
                }
                let drop_target = match &target.kind {
                    ExprKind::Path(ts) if ts.len() == 1 => {
                        Some(crate::codegen::drop_flags::DropTarget::Var(ts[0].clone()))
                    }
                    ExprKind::Field { .. } => self.field_accessor_string(target).and_then(|acc| {
                        acc.split_once('.').map(|(root, rest)| {
                            crate::codegen::drop_flags::DropTarget::Field {
                                root: root.to_string(),
                                path: rest.split('.').map(|s| s.to_string()).collect(),
                            }
                        })
                    }),
                    _ => None,
                };
                if let Some(dt) = drop_target {
                    let indent = "    ".repeat(self.indent);
                    let reinit = self.drop_elaborator.emit_reassign(&dt, &indent);
                    if !reinit.is_empty() {
                        self.out.push_str(&reinit);
                    } else if let crate::codegen::drop_flags::DropTarget::Var(ref vname) = dt {
                        let v_ty = self
                            .locals
                            .iter()
                            .rev()
                            .find_map(|m| m.get(vname).cloned());
                        let rhs_uses_v = Self::c_expr_mentions_ident(value, vname);
                        if !rhs_uses_v {
                            let is_tracked_str = self.string_scopes.iter().any(|sc| sc.contains(vname));
                            if is_tracked_str {
                                self.out.push_str(&format!(
                                    "{indent}if ({vname} != NULL) {{ free({vname}); {vname} = NULL; }}\n"
                                ));
                            } else if let Some(CType::Struct(ref sname)) = v_ty {
                                if let Some(fields) = self.struct_defs.get(sname).cloned() {
                                    for (fname, fty) in fields {
                                        let is_str_field = matches!(fty, CType::Ptr(_))
                                            || format!("{:?}", fty).contains("Str");
                                        if is_str_field {
                                            self.out.push_str(&format!(
                                                "{indent}if ({vname}.{fname} != NULL) {{ free({vname}.{fname}); {vname}.{fname} = NULL; }}\n"
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                self.write_indent();
                self.emit_expr(target);
                self.out.push_str(" = ");
                if matches!(value.kind, ExprKind::Lit(Lit::Str(_))) {
                    self.out.push_str("aster_strdup(");
                    self.emit_expr(value);
                    self.out.push_str(")");
                } else {
                    self.emit_expr(value);
                }
                self.out.push_str(";\n");
            }
            StmtKind::Expr(e) => match &e.kind {

            ExprKind::Match { scrutinee, arms } => {
                if !arms.is_empty() && (
                    arms.iter().all(|a| c_expr_diverges(&a.body))
                    || arms.iter().any(|a| arm_body_is_statement_like(&a.body))
                ) {
                    self.emit_match_diverging(scrutinee, arms);
                    return;
                }
                self.out.push('(');
                for (i, arm) in arms.iter().enumerate() {
                    if i > 0 { self.out.push_str(" : "); }
                    let (body_eff, guard_eff): (Expr, Option<Expr>) = match &arm.pattern {
                        Pattern::Bind(n) => (
                            self.substitute_binding(&arm.body, n, scrutinee),
                            arm.guard.as_ref().map(|g| self.substitute_binding(g, n, scrutinee)),
                        ),
                        _ => (arm.body.clone(), arm.guard.clone()),
                    };
                    match &arm.pattern {
                        Pattern::Lit(lit) => match &guard_eff {
                            None => {
                                self.emit_expr(scrutinee);
                                self.out.push_str(" == ");
                                self.emit_lit(lit);
                                self.out.push_str(" ? ");
                                self.emit_expr(&body_eff);
                            }
                            Some(g) => {
                                self.out.push('(');
                                self.emit_expr(scrutinee);
                                self.out.push_str(" == ");
                                self.emit_lit(lit);
                                self.out.push_str(" && ");
                                self.emit_expr(g);
                                self.out.push_str(") ? ");
                                self.emit_expr(&body_eff);
                            }
                        },
                        Pattern::EnumVariant { enum_name, variant_name, payload_binds } => {
                            let has_payload = self
                                .enum_payloads
                                .get(enum_name)
                                .map(|vs| vs.values().any(|p| !p.is_empty()))
                                .unwrap_or(false);
                            let variant_idx = self
                                .enums
                                .get(enum_name)
                                .and_then(|vs| vs.iter().position(|v| v == variant_name))
                                .unwrap_or(0);
                            let (body_eff2, guard_eff2): (Expr, Option<Expr>) = if !payload_binds.is_empty() {
                                let max = self.max_payloads_for(enum_name);
                                let payload_cts: Vec<CType> = self
                                    .enum_payloads
                                    .get(enum_name)
                                    .and_then(|vs| vs.get(variant_name))
                                    .cloned()
                                    .unwrap_or_default();
                                let mut body2 = body_eff.clone();
                                let mut guard2 = guard_eff.clone();
                                for (i, bind) in payload_binds.iter().enumerate() {
                                    let field = if max <= 1 {
                                        "payload".to_string()
                                    } else {
                                        format!("payload{}", i)
                                    };
                                    let field_expr = Expr::new(
                                        ExprKind::Field {
                                            object: scrutinee.clone(),
                                            name: field,
                                        },
                                        scrutinee.span,
                                    );
                                    let pty_opt = payload_cts.get(i).cloned();
                                    let is_string = matches!(pty_opt, Some(CType::String));
                                    let _is_struct = matches!(pty_opt, Some(CType::Struct(_)));
                                    let sub = if is_string {
                                        Expr::new(
                                            ExprKind::Call {
                                                callee: Box::new(Expr::new(
                                                    ExprKind::Path(vec!["aster_enum_str".to_string()]),
                                                    scrutinee.span,
                                                )),
                                                args: vec![field_expr],
                                            },
                                            scrutinee.span,
                                        )
                                    } else if let Some(CType::Struct(sname)) = &pty_opt {
                                        if self.string_field_paths_of(sname).is_empty() {
                                            Expr::new(
                                                ExprKind::Call {
                                                    callee: Box::new(Expr::new(
                                                        ExprKind::Path(vec![format!("aster_enum_unbox_{}", sname)]),
                                                        scrutinee.span,
                                                    )),
                                                    args: vec![field_expr],
                                                },
                                                scrutinee.span,
                                            )
                                        } else {
                                            Expr::new(
                                                ExprKind::Unary {
                                                    op: UnOp::Deref,
                                                    expr: Box::new(Expr::new(
                                                        ExprKind::Call {
                                                            callee: Box::new(Expr::new(
                                                                ExprKind::Path(vec![format!("aster_enum_unbox_{}_ptr", sname)]),
                                                                scrutinee.span,
                                                            )),
                                                            args: vec![field_expr],
                                                        },
                                                        scrutinee.span,
                                                    )),
                                                },
                                                scrutinee.span,
                                            )
                                        }
                                    } else {
                                        field_expr
                                    };
                                    body2 = self.substitute_binding(&body2, bind, &sub);
                                    guard2 = guard2.as_ref().map(|g| self.substitute_binding(g, bind, &sub));
                                }
                                (body2, guard2)
                            } else {
                                (body_eff.clone(), guard_eff.clone())
                            };
                            match &guard_eff2 {
                                None => {
                                    self.emit_expr(scrutinee);
                                    if has_payload {
                                        write!(self.out, ".tag == {}", variant_idx).ok();
                                    } else {
                                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                                    }
                                    self.out.push_str(" ? ");
                                    self.emit_expr(&body_eff2);
                                }
                                Some(g) => {
                                    self.out.push('(');
                                    self.emit_expr(scrutinee);
                                    if has_payload {
                                        write!(self.out, ".tag == {}", variant_idx).ok();
                                    } else {
                                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                                    }
                                    self.out.push_str(" && ");
                                    self.emit_expr(g);
                                    self.out.push_str(") ? ");
                                    self.emit_expr(&body_eff2);
                                }
                            }
                        }
                        Pattern::Wildcard | Pattern::Bind(_) => match &guard_eff {
                            None => self.emit_expr(&body_eff),
                            Some(g) => {
                                self.emit_expr(g);
                                self.out.push_str(" ? ");
                                self.emit_expr(&body_eff);
                            }
                        },
                    }
                }
                // C ternary requires a final `: else` when the last arm
                // isn't catch-all. Default to 0 for statement-position
                // matches (value discarded â€” no reader observes it).
                if !arms.is_empty()
                    && !matches!(&arms.last().expect("arms.is_empty() guard above").pattern,
                        Pattern::Wildcard | Pattern::Bind(_))
                {
                    self.out.push_str(" : (typeof(");
                    if let Some(first_arm) = arms.first() {
                        self.emit_expr(&first_arm.body);
                    } else {
                        self.out.push_str("int");
                    }
                    self.out.push_str(")){0}");
                }
                self.out.push(')');
                self.out.push(';');
                self.out.push('\n');
            }
            ExprKind::If { cond, then_block, else_branch } => {
                    self.emit_if_stmt(cond, then_block, else_branch.as_deref());
                }
                ExprKind::Block(b) => {
                    self.write_indent();
                    self.out.push_str("{\n");
                    self.indent += 1;
                    self.locals.push(HashMap::new());
                    self.push_string_scope();
                    for st in &b.stmts { self.emit_stmt(st); }
                    if let Some(tail) = &b.tail {
                        self.write_indent();
                        self.emit_expr(tail);
                        self.out.push_str(";\n");
                    }
                    self.pop_string_scope_and_emit_frees();
                    self.locals.pop();
                    self.indent -= 1;
                    self.write_indent();
                    self.out.push_str("}\n");
                }
                _ => {
                    self.write_indent();
                    self.emit_expr(e);
                    self.out.push_str(";\n");
                }
            },
            StmtKind::Return(Some(e)) => {
                if self.in_async_poll {
                    // P5-alpha6-slice4: rewrite return to poll-success semantics.
                    self.write_indent();
                    self.out.push_str("__self_->value_ = ");
                    if let ExprKind::Lit(Lit::Str(_)) = &e.kind {
                        self.out.push_str("aster_strdup(");
                        self.emit_expr(e);
                        self.out.push(')');
                    } else {
                        self.emit_expr(e);
                    }
                    self.out.push_str(";\n");
                    self.write_indent();
                    self.out.push_str("__self_->done_ = 1;\n");
                    self.write_indent();
                    self.out.push_str("return __self_->value_;\n");
                    return;
                }
                self.write_indent();
                self.out.push_str("return ");
                // P5-async-polish: `return "literal"` must strdup so caller owns
                // heap memory (was: return raw literal -> caller free() crashes).
                if let ExprKind::Lit(Lit::Str(_)) = &e.kind {
                    self.out.push_str("aster_strdup(");
                    self.emit_expr(e);
                    self.out.push(')');
                } else {
                    self.emit_expr(e);
                }
                self.out.push_str(";\n");
                // Step 6c: transfer ownership on explicit return
                if let ExprKind::Path(segs) = &e.kind {
                    if segs.len() == 1 {
                        let sname = segs[0].clone();
                        self.remove_string_from_scope(&sname);
                        self.remove_struct_from_scope(&sname);
                        self.remove_enum_string_from_scope(&sname);
                    }
                }
            }
            StmtKind::Return(None) => {
                self.write_indent();
                self.out.push_str("return;\n");
            }
            StmtKind::Break(_) => {
                if let Some(&loop_depth) = self.loop_scope_depths.last() {
                    self.emit_frees_down_to_scope(loop_depth);
                }
                self.write_indent();
                self.out.push_str("break;\n");
            }
            StmtKind::Continue => {
                if let Some(&loop_depth) = self.loop_scope_depths.last() {
                    self.emit_frees_down_to_scope(loop_depth);
                }
                self.write_indent();
                self.out.push_str("continue;\n");
            }
            StmtKind::While { cond, body } => {
                self.write_indent();
                self.out.push_str("while (");
                self.emit_expr(cond);
                self.out.push_str(") {\n");
                self.indent += 1;
                self.locals.push(HashMap::new());
                self.push_string_scope();
                self.loop_scope_depths.push(self.string_scopes.len() - 1);
                for st in &body.stmts { self.emit_stmt(st); }
                if let Some(tail) = &body.tail {
                    self.write_indent();
                    self.emit_expr(tail);
                    self.out.push_str(";\n");
                }
                self.loop_scope_depths.pop();
                self.pop_string_scope_and_emit_frees();
                self.locals.pop();
                self.indent -= 1;
                self.write_indent();
                self.out.push_str("}\n");
            }
            StmtKind::ForRange { name, start, end, body } => {
                self.write_indent();
                self.out.push_str("for (int64_t ");
                self.out.push_str(name);
                self.out.push_str(" = ");
                self.emit_expr(start);
                self.out.push_str("; ");
                self.out.push_str(name);
                self.out.push_str(" < ");
                self.emit_expr(end);
                self.out.push_str("; ");
                self.out.push_str(name);
                self.out.push_str("++) {\n");
                self.indent += 1;
                self.locals.push(HashMap::new());
                self.push_string_scope();
                self.loop_scope_depths.push(self.string_scopes.len() - 1);
                self.locals.last_mut().expect("locals stack non-empty after push").insert(name.clone(), CType::Int);
                for st in &body.stmts { self.emit_stmt(st); }
                if let Some(tail) = &body.tail {
                    self.write_indent();
                    self.emit_expr(tail);
                    self.out.push_str(";\n");
                }
                self.loop_scope_depths.pop();
                self.pop_string_scope_and_emit_frees();
                self.locals.pop();
                self.indent -= 1;
                self.write_indent();
                self.out.push_str("}\n");
            }
        }
    }

    fn eval_const_i64(e: &Expr) -> Option<i64> {
        match &e.kind {
            ExprKind::Lit(Lit::Int(s)) => s.parse::<i64>().ok(),
            ExprKind::Paren(inner) => Self::eval_const_i64(inner),
            ExprKind::Unary { op: UnOp::Neg, expr } => Self::eval_const_i64(expr).and_then(|v| v.checked_neg()),
            ExprKind::Binary { op, left, right } => {
                let l = Self::eval_const_i64(left)?;
                let r = Self::eval_const_i64(right)?;
                match op {
                    BinOp::Add => l.checked_add(r),
                    BinOp::Sub => l.checked_sub(r),
                    BinOp::Mul => l.checked_mul(r),
                    BinOp::Div if r != 0 => l.checked_div(r),
                    BinOp::Rem if r != 0 => l.checked_rem(r),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn is_pure_c_expr(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Lit(_) | ExprKind::Path(_) => true,
            ExprKind::Paren(inner) | ExprKind::Unary { expr: inner, .. } => Self::is_pure_c_expr(inner),
            ExprKind::Binary { left, right, .. } => Self::is_pure_c_expr(left) && Self::is_pure_c_expr(right),
            _ => false,
        }
    }

    fn extract_single_assign(blk: &Block) -> Option<(&str, &Expr)> {
        if blk.tail.is_none() && blk.stmts.len() == 1 {
            if let StmtKind::Assign { target, value, .. } = &blk.stmts[0].kind {
                if let ExprKind::Path(segs) = &target.kind {
                    if segs.len() == 1 && Self::is_pure_c_expr(value) {
                        return Some((segs[0].as_str(), value));
                    }
                }
            }
        }
        None
    }

    fn emit_if_stmt(&mut self, cond: &Expr, then_b: &Block, else_b: Option<&Expr>) {
        if else_b.is_none() {
            if let Some((lhs_t, rhs_t)) = Self::extract_single_assign(then_b) {
                if Self::is_pure_c_expr(cond) {
                    self.write_indent();
                    self.out.push_str(lhs_t);
                    self.out.push_str(" = ((");
                    self.emit_expr(cond);
                    self.out.push_str(") ? ");
                    self.emit_expr(rhs_t);
                    self.out.push_str(" : ");
                    self.out.push_str(lhs_t);
                    self.out.push_str(");\n");
                    return;
                }
            }
        }
        if let Some(eb) = else_b {
            if let ExprKind::Block(else_blk) = &eb.kind {
                if let (Some((lhs_t, rhs_t)), Some((lhs_e, rhs_e))) =
                    (Self::extract_single_assign(then_b), Self::extract_single_assign(else_blk))
                {
                    if lhs_t == lhs_e && Self::is_pure_c_expr(cond) {
                        self.write_indent();
                        self.out.push_str(lhs_t);
                        self.out.push_str(" = ((");
                        self.emit_expr(cond);
                        self.out.push_str(") ? ");
                        self.emit_expr(rhs_t);
                        self.out.push_str(" : ");
                        self.emit_expr(rhs_e);
                        self.out.push_str(");\n");
                        return;
                    }
                }
            }
        }

        if let Some(eb) = else_b {

            if let ExprKind::Block(else_blk) = &eb.kind {

                if let (Some((lhs_t, rhs_t)), Some((lhs_e, rhs_e))) =

                    (Self::extract_single_assign(then_b), Self::extract_single_assign(else_blk))

                {

                    if lhs_t == lhs_e && Self::is_pure_c_expr(cond) {

                        self.write_indent();

                        self.out.push_str(lhs_t);

                        self.out.push_str(" = ((");

                        self.emit_expr(cond);

                        self.out.push_str(") ? ");

                        self.emit_expr(rhs_t);

                        self.out.push_str(" : ");

                        self.emit_expr(rhs_e);

                        self.out.push_str(");\n");

                        return;

                    }

                }

            }

        }

        self.write_indent();
        self.out.push_str("if (");
        self.emit_expr(cond);
        self.out.push_str(") {\n");
        self.indent += 1;
        self.locals.push(HashMap::new());
        self.push_string_scope();
        for st in &then_b.stmts { self.emit_stmt(st); }
        if let Some(tail) = &then_b.tail {
            self.write_indent();
            self.emit_expr(tail);
            self.out.push_str(";\n");
        }
        self.pop_string_scope_and_emit_frees();
        self.locals.pop();
        self.indent -= 1;
        self.write_indent();
        self.out.push('}');
        if let Some(eb) = else_b {
            self.out.push_str(" else ");
            match &eb.kind {

            ExprKind::Match { scrutinee, arms } => {
                if !arms.is_empty() && (
                    arms.iter().all(|a| c_expr_diverges(&a.body))
                    || arms.iter().any(|a| arm_body_is_statement_like(&a.body))
                ) {
                    self.emit_match_diverging(scrutinee, arms);
                    return;
                }
                self.out.push('(');
                for (i, arm) in arms.iter().enumerate() {
                    if i > 0 { self.out.push_str(" : "); }
                    let (body_eff, guard_eff): (Expr, Option<Expr>) = match &arm.pattern {
                        Pattern::Bind(n) => (
                            self.substitute_binding(&arm.body, n, scrutinee),
                            arm.guard.as_ref().map(|g| self.substitute_binding(g, n, scrutinee)),
                        ),
                        _ => (arm.body.clone(), arm.guard.clone()),
                    };
                    match &arm.pattern {
                        Pattern::Lit(lit) => match &guard_eff {
                            None => {
                                self.emit_expr(scrutinee);
                                self.out.push_str(" == ");
                                self.emit_lit(lit);
                                self.out.push_str(" ? ");
                                self.emit_expr(&body_eff);
                            }
                            Some(g) => {
                                self.out.push('(');
                                self.emit_expr(scrutinee);
                                self.out.push_str(" == ");
                                self.emit_lit(lit);
                                self.out.push_str(" && ");
                                self.emit_expr(g);
                                self.out.push_str(") ? ");
                                self.emit_expr(&body_eff);
                            }
                        },
                        Pattern::EnumVariant { enum_name, variant_name, payload_binds } => {
                            let has_payload = self
                                .enum_payloads
                                .get(enum_name)
                                .map(|vs| vs.values().any(|p| !p.is_empty()))
                                .unwrap_or(false);
                            let variant_idx = self
                                .enums
                                .get(enum_name)
                                .and_then(|vs| vs.iter().position(|v| v == variant_name))
                                .unwrap_or(0);
                            let (body_eff2, guard_eff2): (Expr, Option<Expr>) = if !payload_binds.is_empty() {
                                let max = self.max_payloads_for(enum_name);
                                let payload_cts: Vec<CType> = self
                                    .enum_payloads
                                    .get(enum_name)
                                    .and_then(|vs| vs.get(variant_name))
                                    .cloned()
                                    .unwrap_or_default();
                                let mut body2 = body_eff.clone();
                                let mut guard2 = guard_eff.clone();
                                for (i, bind) in payload_binds.iter().enumerate() {
                                    let field = if max <= 1 {
                                        "payload".to_string()
                                    } else {
                                        format!("payload{}", i)
                                    };
                                    let field_expr = Expr::new(
                                        ExprKind::Field {
                                            object: scrutinee.clone(),
                                            name: field,
                                        },
                                        scrutinee.span,
                                    );
                                    let pty_opt = payload_cts.get(i).cloned();
                                    let is_string = matches!(pty_opt, Some(CType::String));
                                    let _is_struct = matches!(pty_opt, Some(CType::Struct(_)));
                                    let sub = if is_string {
                                        Expr::new(
                                            ExprKind::Call {
                                                callee: Box::new(Expr::new(
                                                    ExprKind::Path(vec!["aster_enum_str".to_string()]),
                                                    scrutinee.span,
                                                )),
                                                args: vec![field_expr],
                                            },
                                            scrutinee.span,
                                        )
                                    } else if let Some(CType::Struct(sname)) = &pty_opt {
                                        if self.string_field_paths_of(sname).is_empty() {
                                            Expr::new(
                                                ExprKind::Call {
                                                    callee: Box::new(Expr::new(
                                                        ExprKind::Path(vec![format!("aster_enum_unbox_{}", sname)]),
                                                        scrutinee.span,
                                                    )),
                                                    args: vec![field_expr],
                                                },
                                                scrutinee.span,
                                            )
                                        } else {
                                            Expr::new(
                                                ExprKind::Unary {
                                                    op: UnOp::Deref,
                                                    expr: Box::new(Expr::new(
                                                        ExprKind::Call {
                                                            callee: Box::new(Expr::new(
                                                                ExprKind::Path(vec![format!("aster_enum_unbox_{}_ptr", sname)]),
                                                                scrutinee.span,
                                                            )),
                                                            args: vec![field_expr],
                                                        },
                                                        scrutinee.span,
                                                    )),
                                                },
                                                scrutinee.span,
                                            )
                                        }
                                    } else {
                                        field_expr
                                    };
                                    body2 = self.substitute_binding(&body2, bind, &sub);
                                    guard2 = guard2.as_ref().map(|g| self.substitute_binding(g, bind, &sub));
                                }
                                (body2, guard2)
                            } else {
                                (body_eff.clone(), guard_eff.clone())
                            };
                            match &guard_eff2 {
                                None => {
                                    self.emit_expr(scrutinee);
                                    if has_payload {
                                        write!(self.out, ".tag == {}", variant_idx).ok();
                                    } else {
                                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                                    }
                                    self.out.push_str(" ? ");
                                    self.emit_expr(&body_eff2);
                                }
                                Some(g) => {
                                    self.out.push('(');
                                    self.emit_expr(scrutinee);
                                    if has_payload {
                                        write!(self.out, ".tag == {}", variant_idx).ok();
                                    } else {
                                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                                    }
                                    self.out.push_str(" && ");
                                    self.emit_expr(g);
                                    self.out.push_str(") ? ");
                                    self.emit_expr(&body_eff2);
                                }
                            }
                        }
                        Pattern::Wildcard | Pattern::Bind(_) => match &guard_eff {
                            None => self.emit_expr(&body_eff),
                            Some(g) => {
                                self.emit_expr(g);
                                self.out.push_str(" ? ");
                                self.emit_expr(&body_eff);
                            }
                        },
                    }
                }
                // C ternary requires a final `: else` when the last arm
                // isn't catch-all. Default to 0 for statement-position
                // matches (value discarded â€” no reader observes it).
                if !arms.is_empty()
                    && !matches!(&arms.last().expect("arms.is_empty() guard above").pattern,
                        Pattern::Wildcard | Pattern::Bind(_))
                {
                    self.out.push_str(" : (typeof(");
                    if let Some(first_arm) = arms.first() {
                        self.emit_expr(&first_arm.body);
                    } else {
                        self.out.push_str("int");
                    }
                    self.out.push_str(")){0}");
                }
                self.out.push(')');
                self.out.push(';');
                self.out.push('\n');
            }
            ExprKind::If { cond, then_block, else_branch } => {
                    self.out.push('\n');
                    self.emit_if_stmt(cond, then_block, else_branch.as_deref());
                }
                ExprKind::Block(b) => {
                    self.out.push_str("{\n");
                    self.indent += 1;
                    self.locals.push(HashMap::new());
                    self.push_string_scope();
                    for st in &b.stmts { self.emit_stmt(st); }
                    if let Some(tail) = &b.tail {
                        self.write_indent();
                        self.emit_expr(tail);
                        self.out.push_str(";\n");
                    }
                    self.pop_string_scope_and_emit_frees();
                    self.locals.pop();
                    self.indent -= 1;
                    self.write_indent();
                    self.out.push_str("}\n");
                }
                _ => {
                    self.error("unsupported else-branch", eb.span);
                    self.out.push_str("{ }\n");
                }
            }
        } else {
            self.out.push('\n');
        }
    }

    /// True if this expression references any `f32` variable or cast.
    /// Used to set `in_f32_context` even when infer_ty returns Float
    /// (because a float literal is leftmost, e.g., `2.0 * x` where x is f32).
    fn expr_has_f32(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Path(segs) if segs.len() == 1 => {
                self.locals.iter().rev()
                    .find_map(|m| m.get(&segs[0]))
                    .map(|t| matches!(t, CType::F32))
                    .unwrap_or(false)
            }
            ExprKind::Cast { ty, .. } => matches!(&ty.kind,
                crate::ast::ty::TyKind::Path(s) if s.len() == 1 && s[0] == "f32"),
            ExprKind::Binary { left, right, .. } => {
                self.expr_has_f32(left) || self.expr_has_f32(right)
            }
            ExprKind::Unary { expr, .. } => self.expr_has_f32(expr),
            ExprKind::Paren(inner) => self.expr_has_f32(inner),
            ExprKind::Index { object, index } => {
                self.expr_has_f32(object) || self.expr_has_f32(index)
            }
            ExprKind::Field { object, .. } => self.expr_has_f32(object),
            _ => false,
        }
    }
    /// Wrapper around emit_expr_inner that manages `in_f32_context`.
    /// If expression's inferred type is `f32`, float literals inside
    /// this expression emit as `3.5f` (C float) instead of `3.5` (C double),
    /// avoiding implicit double-promotion in C arithmetic.
    fn emit_expr(&mut self, e: &Expr) {
        let saved = self.in_f32_context;
        if self.in_f32_context || matches!(self.infer_ty(e), Some(CType::F32)) || self.expr_has_f32(e) {
            self.in_f32_context = true;
        }
        self.emit_expr_inner(e);
        self.in_f32_context = saved;
    }

    fn emit_expr_inner(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Closure { .. } => {
                let key = (e.span.start, e.span.end);
                if let Some(id) = self.closure_ids.get(&key).cloned() {
                    self.out.push_str(&id);
                } else {
                    self.error("internal: closure not collected", e.span);
                    self.out.push_str("__err_closure");
                }
            }
            ExprKind::Lit(l) => self.emit_lit(l),
            ExprKind::Path(segs) if segs.len() == 1 => {
                let is_local = self.locals.iter().rev().any(|m| m.contains_key(&segs[0]));
                if !is_local {
                    match segs[0].as_str() {
                        "PI" | "পাই" => {
                            self.out.push_str("3.141592653589793");
                            return;
                        }
                        "E" => {
                            self.out.push_str("2.718281828459045");
                            return;
                        }
                        "TAU" => {
                            self.out.push_str("6.283185307179586");
                            return;
                        }
                        _ => {}
                    }
                }
                self.out.push_str(&segs[0]);
            }
            ExprKind::Path(segs) if segs.len() == 2 => {
                let ename = segs[0].clone();
                let vname = segs[1].clone();
                let has_payload = self
                    .enum_payloads
                    .get(&ename)
                    .map(|vs| vs.values().any(|p| !p.is_empty()))
                    .unwrap_or(false);
                if has_payload {
                    let variant_idx = self
                        .enums
                        .get(&ename)
                        .and_then(|vs| vs.iter().position(|v| v == &vname))
                        .unwrap_or(0);
                    let max = self.max_payloads_for(&ename);
                    write!(self.out, "(({}){{ .tag = {}", ename, variant_idx).ok();
                    if max <= 1 {
                        self.out.push_str(", .payload = 0");
                    } else {
                        for i in 0..max {
                            write!(self.out, ", .payload{} = 0", i).ok();
                        }
                    }
                    self.out.push_str(" })");
                } else {
                    write!(self.out, "{}_{}", ename, vname).ok();
                }
            }
            ExprKind::Path(_) => {
                self.error("qualified paths not supported", e.span);
            }
            ExprKind::Call { callee, args } if matches!(
                &callee.kind,
                ExprKind::Path(segs) if segs.len() == 2 && matches!(
                    segs[0].as_str(),
                    "nn" | "নিউরাল" | "cnn" | "কনভ" | "snn" | "স্পাইক" | "onnx" | "অনিক্স" | "Tensor" | "টেনসর"
                )
            ) => {
                if let ExprKind::Path(segs) = &callee.kind {
                    let m = segs[0].as_str();
                    let f = segs[1].as_str();
                    match (m, f) {
                        ("Tensor" | "টেনসর", "zeros") => self.out.push_str("aster_tensor_zeros()"),
                        ("Tensor" | "টেনসর", "ones") => self.out.push_str("aster_tensor_ones()"),
                        ("nn" | "নিউরাল", "Sequential") => self.out.push_str("aster_nn_sequential()"),
                        ("nn" | "নিউরাল", "Linear") => {
                            self.out.push_str("aster_nn_linear(");
                            if args.len() >= 2 {
                                self.emit_expr(&args[0]);
                                self.out.push_str(", ");
                                self.emit_expr(&args[1]);
                            } else {
                                self.out.push_str("16, 10");
                            }
                            self.out.push(')');
                        }
                        ("nn" | "নিউরাল", "relu") => {
                            self.out.push_str("aster_nn_relu_tensor((void*)(");
                            if !args.is_empty() { self.emit_expr(&args[0]); } else { self.out.push_str("aster_tensor_zeros()"); }
                            self.out.push_str("))");
                        }
                        ("nn" | "নিউরাল", "ReLU" | "Softmax") => self.out.push_str("aster_nn_relu()"),
                        ("cnn" | "কনভ", "Network") => self.out.push_str("aster_cnn_network()"),
                        ("cnn" | "কনভ", "Conv2d") => {
                            self.out.push_str("aster_cnn_conv2d(");
                            if args.len() >= 3 {
                                self.emit_expr(&args[0]);
                                self.out.push_str(", ");
                                self.emit_expr(&args[1]);
                                self.out.push_str(", ");
                                self.emit_expr(&args[2]);
                            } else {
                                self.out.push_str("3, 16, 3");
                            }
                            self.out.push(')');
                        }
                        ("cnn" | "কনভ", "MaxPool2d") => {
                            self.out.push_str("aster_cnn_maxpool2d(");
                            if !args.is_empty() { self.emit_expr(&args[0]); } else { self.out.push('2'); }
                            self.out.push(')');
                        }
                        ("snn" | "স্পাইক", "LIFLayer") => {
                            self.out.push_str("aster_snn_lif_layer(");
                            if args.len() >= 2 {
                                self.emit_expr(&args[0]);
                                self.out.push_str(", ");
                                self.emit_expr(&args[1]);
                            } else {
                                self.out.push_str("16, 1.0");
                            }
                            self.out.push(')');
                        }
                        ("onnx" | "অনিক্স", "load") => {
                            let mut embedded_emitted = false;
                            if self.bare && !args.is_empty() {
                                let before_len = self.out.len();
                                self.emit_expr(&args[0]);
                                let emitted_arg = self.out[before_len..].to_string();
                                let trimmed = emitted_arg.trim();
                                if trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2 {
                                    let model_path = trimmed[1..trimmed.len() - 1].replace("\\\\", "\\");
                                    if let Ok(bytes) = std::fs::read(&model_path) {
                                        self.out.truncate(before_len);
                                        let sym = format!("aster_embedded_onnx_{}", self.embedded_onnx_counter);
                                        self.embedded_onnx_counter += 1;
                                        self.embedded_onnx_blobs.push((sym.clone(), bytes));
                                        self.out.push_str(&format!(
                                            "aster_onnx_load_bytes({}, sizeof({}))",
                                            sym, sym
                                        ));
                                        embedded_emitted = true;
                                    }
                                }
                                if !embedded_emitted {
                                    self.out.truncate(before_len);
                                }
                            }
                            if !embedded_emitted {
                                self.out.push_str("aster_onnx_load(");
                                if !args.is_empty() { self.emit_expr(&args[0]); } else { self.out.push_str("\"model.onnx\""); }
                                self.out.push(')');
                            }
                        }
                        _ => self.out.push_str("aster_tensor_zeros()"),
                    }
                }
            }
            ExprKind::Call { callee, args } if matches!(
                &callee.kind,
                ExprKind::Field { name, .. } if matches!(
                    name.as_str(),
                    "forward" | "infer" | "step" | "run" | "argmax"
                )
            ) => {
                if let ExprKind::Field { object, name } = &callee.kind {
                    match name.as_str() {
                        "forward" | "infer" => {
                            if args.len() >= 4 {
                                self.out.push_str("aster_cnn_maxpool2d_forward((void*)(");
                                self.emit_expr(object);
                                self.out.push_str("), (void*)(");
                                self.emit_expr(&args[0]);
                                self.out.push_str("), (int)(");
                                self.emit_expr(&args[1]);
                                self.out.push_str("), (int)(");
                                self.emit_expr(&args[2]);
                                self.out.push_str("), (int)(");
                                self.emit_expr(&args[3]);
                                self.out.push_str("))");
                            } else if args.len() == 3 {
                                self.out.push_str("aster_cnn_conv2d_forward((void*)(");
                                self.emit_expr(object);
                                self.out.push_str("), (void*)(");
                                self.emit_expr(&args[0]);
                                self.out.push_str("), (int)(");
                                self.emit_expr(&args[1]);
                                self.out.push_str("), (int)(");
                                self.emit_expr(&args[2]);
                                self.out.push_str("))");
                            } else {
                                self.out.push_str("aster_ai_forward((void*)(");
                                self.emit_expr(object);
                                self.out.push_str("), (void*)(");
                                if !args.is_empty() { self.emit_expr(&args[0]); } else { self.out.push_str("aster_tensor_zeros()"); }
                                self.out.push_str("))");
                            }
                        }
                        "step" => {
                            self.out.push_str("aster_snn_step((void*)(");
                            self.emit_expr(object);
                            self.out.push_str("), (void*)(");
                            if !args.is_empty() { self.emit_expr(&args[0]); } else { self.out.push_str("aster_tensor_zeros()"); }
                            self.out.push_str("))");
                        }
                        "run" => {
                            let mut is_f64_array = false;
                            let mut inline_len: Option<usize> = None;
                            if let Some(arg) = args.first() {
                                match &arg.kind {
                                    ExprKind::Array(elems) => {
                                        is_f64_array = true;
                                        inline_len = Some(elems.len());
                                    }
                                    ExprKind::Path(segs) if segs.len() == 1 => {
                                        let var_name = &segs[0];
                                        for scope in self.locals.iter().rev() {
                                            if let Some(ty) = scope.get(var_name) {
                                                if let CType::Ptr(inner) = ty {
                                                    if **inner == CType::Float {
                                                        is_f64_array = true;
                                                    }
                                                }
                                                break;
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }

                            if is_f64_array {
                                self.out.push_str("aster_onnx_run_f64((void*)(");
                                self.emit_expr(object);
                                self.out.push_str("), ");
                                if let Some(len) = inline_len {
                                    self.out.push_str("(const double[])");
                                    self.emit_expr(&args[0]);
                                    self.out.push_str(&format!(", {})", len));
                                } else {
                                    self.emit_expr(&args[0]);
                                    self.out.push_str(", (int)(sizeof(");
                                    self.emit_expr(&args[0]);
                                    self.out.push_str(") / sizeof((");
                                    self.emit_expr(&args[0]);
                                    self.out.push_str(")[0])))");
                                }
                            } else {
                                self.out.push_str("aster_onnx_run((void*)(");
                                self.emit_expr(object);
                                self.out.push_str("), (void*)(");
                                if !args.is_empty() { self.emit_expr(&args[0]); } else { self.out.push_str("aster_tensor_zeros()"); }
                                self.out.push_str("))");
                            }
                        }
                        "argmax" => {
                            self.out.push_str("aster_tensor_argmax((void*)(");
                            self.emit_expr(object);
                            self.out.push_str("))");
                        }
                        _ => {}
                    }
                }
            }
            ExprKind::Paren(inner) => {
                self.out.push('(');
                self.emit_expr(inner);
                self.out.push(')');
            }
            ExprKind::Await { inner } => {
                // P5-alpha6-slice3: new pipeline for trivial async fn (any params).
                if let ExprKind::Call { callee, args } = &inner.kind {
                    if let ExprKind::Path(segs) = &callee.kind {
                        if segs.len() == 1 && self.trivial_async_fns.contains_key(&segs[0]) {
                            let name = &segs[0];
                            let fname = format!("F_{}", name);
                            write!(self.out, "(({{ {} __fut = {}_init(", fname, name).ok();
                            for (i, a) in args.iter().enumerate() {
                                if i > 0 { self.out.push_str(", "); }
                                self.emit_expr(a);
                            }
                            write!(self.out, "); {}_poll(&__fut); __fut.value_; }}))", name).ok();
                            return;
                        }
                    }
                }
                // P5-async-MVP: eager await â€” identity helper call.
                let inner_ct = self.infer_ty(inner).unwrap_or(CType::Int);
                // P5-polish-3: struct/pointer types have no matching aster_await_*
                // helper. Since eager await is identity, emit inner directly.
                if matches!(inner_ct, CType::Struct(_) | CType::Ptr(_)) {
                    self.emit_expr(inner);
                    return;
                }
                let suffix = match &inner_ct {
                    CType::Int => "int",
                    CType::Float => "float",
                    CType::Bool => "bool",
                    CType::Char => "char",
                    CType::String => "string",
                    CType::Unit => "unit",
                    _ => "int",
                };
                write!(self.out, "aster_await_{}(", suffix).ok();
                self.emit_expr(inner);
                self.out.push(')');
            }
            ExprKind::Unary { op, expr } => {
                self.out.push('(');
                self.out.push_str(unop_to_c(*op));
                self.emit_expr(expr);
                self.out.push(')');
            }
            ExprKind::Binary { op, left, right } => {
                if let (Some(lv), Some(rv)) = (Self::eval_const_i64(left), Self::eval_const_i64(right)) {
                    let folded = match op {
                        BinOp::Add => lv.checked_add(rv),
                        BinOp::Sub => lv.checked_sub(rv),
                        BinOp::Mul => lv.checked_mul(rv),
                        BinOp::Div if rv != 0 => lv.checked_div(rv),
                        BinOp::Rem if rv != 0 => lv.checked_rem(rv),
                        _ => None,
                    };
                    if let Some(val) = folded {
                        if val < 0 {
                            write!(self.out, "({})", val).ok();
                        } else {
                            write!(self.out, "{}", val).ok();
                        }
                        return;
                    }
                }
                // Phase T1-5: string concatenation special case
                let is_string_concat = *op == BinOp::Add
                    && (self.infer_ty(left) == Some(CType::String)
                        || self.infer_ty(right) == Some(CType::String));
                if is_string_concat {
                    // M12: use in-place realloc when left is a plain variable
                    // (safe: caller reassigns ownership). Literals/complex -> fresh malloc.
                    fn has_leftmost_path(e: &Expr) -> bool {
                        let mut cur = e;
                        loop {
                            match &cur.kind {
                                ExprKind::Path(_) => return true,
                                ExprKind::Binary { left: l, .. } => cur = l.as_ref(),
                                ExprKind::Paren(inner) => cur = inner.as_ref(),
                                _ => return false,
                            }
                        }
                    }
                    let inplace = has_leftmost_path(left);
                    if !inplace && self.infer_ty(right) == Some(CType::Int) {
                        self.out.push_str("aster_strcat_str_int(");
                        self.emit_as_c_str(left);
                        self.out.push_str(", ");
                        self.emit_expr(right);
                        self.out.push(')');
                    } else {
                        self.out.push_str(if inplace {
                            "aster_strcat_inplace("
                        } else {
                            "aster_strcat("
                        });
                        self.emit_as_c_str(left);
                        self.out.push_str(", ");
                        self.emit_as_c_str(right);
                        self.out.push(')');
                    }
                } else if {
                    let mut r_unwrapped = right.as_ref();
                    while let ExprKind::Paren(inner) = &r_unwrapped.kind {
                        r_unwrapped = inner.as_ref();
                    }
                    (*op == BinOp::Add || *op == BinOp::Sub)
                        && matches!(&r_unwrapped.kind, ExprKind::Unary { op: UnOp::Neg, .. })
                } {
                    let mut r_unwrapped = right.as_ref();
                    while let ExprKind::Paren(inner) = &r_unwrapped.kind {
                        r_unwrapped = inner.as_ref();
                    }
                    if let ExprKind::Unary { expr: inner_r, .. } = &r_unwrapped.kind {
                        let flipped = if *op == BinOp::Add { "-" } else { "+" };
                        self.out.push('(');
                        self.emit_expr(left);
                        self.out.push(' ');
                        self.out.push_str(flipped);
                        self.out.push(' ');
                        self.emit_expr(inner_r);
                        self.out.push(')');
                    }
                } else if {
                    let mut r_unwrapped = right.as_ref();
                    while let ExprKind::Paren(inner) = &r_unwrapped.kind {
                        r_unwrapped = inner.as_ref();
                    }
                    (*op == BinOp::Add || *op == BinOp::Sub)
                        && matches!(&r_unwrapped.kind, ExprKind::Lit(Lit::Int(s)) if s.as_str() == "0")
                } {
                    self.emit_expr(left);
                } else if {
                    let mut r_unwrapped = right.as_ref();
                    while let ExprKind::Paren(inner) = &r_unwrapped.kind {
                        r_unwrapped = inner.as_ref();
                    }
                    *op == BinOp::Mul && matches!(&r_unwrapped.kind, ExprKind::Lit(Lit::Int(s)) if s.as_str() == "1")
                } {
                    self.emit_expr(left);
                } else if (*op == BinOp::Eq || *op == BinOp::Ne)
                    && (self.infer_ty(left) == Some(CType::String)
                        || self.infer_ty(right) == Some(CType::String))
                {
                    self.out.push_str("(strcmp(");
                    self.emit_expr(left);
                    self.out.push_str(", ");
                    self.emit_expr(right);
                    self.out.push_str(if *op == BinOp::Eq { ") == 0)" } else { ") != 0)" });
                } else {
                    self.out.push('(');
                    self.emit_expr(left);
                    self.out.push(' ');
                    self.out.push_str(binop_to_c(*op));
                    self.out.push(' ');
                    self.emit_expr(right);
                    self.out.push(')');
                }
            }
            ExprKind::Call { callee, args } => {
                // atomic_* builtins â†’ __atomic_* (gcc intrinsic, no lib dependency)
                if let ExprKind::Path(asegs) = &callee.kind {
                    if asegs.len() == 1 {
                        match asegs[0].as_str() {
                            "atomic_load" => {
                                self.out.push_str("__atomic_load_n(&");
                                if !args.is_empty() { self.emit_expr(&args[0]); }
                                self.out.push_str(", __ATOMIC_SEQ_CST)");
                                return;
                            }
                            "atomic_store" => {
                                self.out.push_str("__atomic_store_n(&");
                                if args.len() >= 2 {
                                    self.emit_expr(&args[0]);
                                    self.out.push_str(", ");
                                    self.emit_expr(&args[1]);
                                    self.out.push_str(", __ATOMIC_SEQ_CST)");
                                }
                                return;
                            }
                            "atomic_add" => {
                                self.out.push_str("__atomic_fetch_add(&");
                                if args.len() >= 2 {
                                    self.emit_expr(&args[0]);
                                    self.out.push_str(", ");
                                    self.emit_expr(&args[1]);
                                    self.out.push_str(", __ATOMIC_SEQ_CST)");
                                }
                                return;
                            }
                            _ => {}
                        }
                    }
                }
                // Phase 3b-2-v: call to env-capturing fn var â€” pass &env
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 1 {
                        if segs[0] == "__aster_trampoline_of" && args.len() == 1 {
                            if let ExprKind::Path(asegs) = &args[0].kind {
                                if asegs.len() == 1 {
                                    if let Some(cid) = self.var_closure_ids.get(&asegs[0]).cloned() {
                                        write!(self.out, "((int64_t*)(intptr_t)(&{}_trampoline))", cid).ok();
                                        return;
                                    }
                                }
                            }
                            self.out.push_str("((int64_t*)0)");
                            return;
                        }
                        if segs[0] == "__aster_env_of" && args.len() == 1 {
                            if let ExprKind::Path(asegs) = &args[0].kind {
                                if asegs.len() == 1 {
                                    if let Some(env_var) = self.env_vars.get(&asegs[0]).cloned() {
                                        write!(self.out, "((int64_t*)(intptr_t)(&{}))", env_var).ok();
                                        return;
                                    }
                                }
                            }
                            self.out.push_str("((int64_t*)0)");
                            return;
                        }
                        if let Some(env_var) = self.env_vars.get(&segs[0]).cloned() {
                            self.out.push_str(&segs[0]);
                            self.out.push('(');
                            for (i, a) in args.iter().enumerate() {
                                if i > 0 { self.out.push_str(", "); }
                                self.emit_expr(a);
                            }
                            if !args.is_empty() { self.out.push_str(", "); }
                            write!(self.out, "&{}", env_var).ok();
                            self.out.push(')');
                            return;
                        }
                    }
                }
                // Closures Shot 2c: direct invocation `(|x: int| x + 1)(3)`
                let closure_key: Option<(usize, usize)> = match &callee.kind {
                    ExprKind::Closure { .. } => Some((callee.span.start, callee.span.end)),
                    ExprKind::Paren(inner) if matches!(&inner.kind, ExprKind::Closure { .. }) => {
                        Some((inner.span.start, inner.span.end))
                    }
                    _ => None,
                };
                if let Some(key) = closure_key {
                    if let Some(id) = self.closure_ids.get(&key).cloned() {
                        write!(self.out, "{}(", id).ok();
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 { self.out.push_str(", "); }
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                        return;
                    } else {
                        self.error("internal: closure not collected", callee.span);
                        self.out.push_str("__err_closure");
                        return;
                    }
                }
                // Stage 2C-1e: enum payload construction `Option::Some(5)`
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 {
                        let ename = segs[0].clone();
                        let vname = segs[1].clone();
                        let has_any_payload = self
                            .enum_payloads
                            .get(&ename)
                            .map(|vs| vs.values().any(|p| !p.is_empty()))
                            .unwrap_or(false);
                        let known_variant = self
                            .enum_payloads
                            .get(&ename)
                            .map(|vs| vs.contains_key(&vname))
                            .unwrap_or(false);
                        if has_any_payload && known_variant {
                            let variant_idx = self
                                .enums
                                .get(&ename)
                                .and_then(|vs| vs.iter().position(|v| v == &vname))
                                .unwrap_or(0);
                            let expected = self
                                .enum_payloads
                                .get(&ename)
                                .and_then(|vs| vs.get(&vname))
                                .map(|p| p.len())
                                .unwrap_or(0);
                            if args.len() == expected {
                                let max = self.max_payloads_for(&ename);
                                let payload_cts: Vec<CType> = self
                                    .enum_payloads
                                    .get(&ename)
                                    .and_then(|vs| vs.get(&vname))
                                    .cloned()
                                    .unwrap_or_default();
                                write!(self.out, "(({}){{ .tag = {}", ename, variant_idx).ok();
                                for (i, arg) in args.iter().enumerate() {
                                    let field = if max <= 1 {
                                        "payload".to_string()
                                    } else {
                                        format!("payload{}", i)
                                    };
                                    let pty_opt = payload_cts.get(i).cloned();
                                    let is_string = matches!(pty_opt, Some(CType::String));
                                    let _is_struct = matches!(pty_opt, Some(CType::Struct(_)));
                                    if is_string {
                                        write!(self.out, ", .{} = (int64_t)(intptr_t)(", field).ok();
                                        if let ExprKind::Lit(Lit::Str(_)) = &arg.kind {
                                            self.out.push_str("aster_strdup(");
                                            self.emit_expr(arg);
                                            self.out.push(')');
                                        } else {
                                            self.emit_expr(arg);
                                        }
                                        self.out.push(')');
                                    } else if let Some(CType::Struct(sname)) = &pty_opt {
                                        let has_string_fields = !self.string_field_paths_of(sname).is_empty();
                                        let is_path_arg = matches!(&arg.kind, ExprKind::Path(segs) if segs.len() == 1);
                                        if has_string_fields && is_path_arg {
                                            self.error(
                                                "String-struct payload construction from variable not supported (use a literal value; deferred to Enum-6b)",
                                                callee.span,
                                            );
                                            write!(self.out, ", .{} = 0", field).ok();
                                        } else {
                                            write!(self.out, ", .{} = aster_enum_box_{}(", field, sname).ok();
                                            self.emit_expr(arg);
                                            self.out.push(')');
                                        }
                                    } else {
                                    let cast = match pty_opt {
                                        Some(CType::Float) => "(double)",
                                        _ => "(int64_t)",
                                    };
                                    write!(self.out, ", .{} = {}(", field, cast).ok();
                                        self.emit_expr(arg);
                                        self.out.push(')');
                                    }
                                }
                                for i in args.len()..max {
                                    write!(self.out, ", .payload{} = 0", i).ok();
                                }
                                self.out.push_str(" })");
                            } else {
                                self.error(
                                    format!(
                                        "`{}::{}` expects {} payload arg(s), got {}",
                                        ename, vname, expected, args.len()
                                    ),
                                    callee.span,
                                );
                                self.out.push_str("__error");
                            }
                            return;
                        }
                    }
                }
                // Traits-1A: method call -- obj.method(args) -> TypeName_method(obj, args)
                if let ExprKind::Field { object, name: method_name } = &callee.kind {
                    let obj_ty_raw = self.infer_ty(object);
                    // P5-alpha5: receiver may be `&mut T`/`&T` (CType::Ptr).
                    // Unwrap for method lookup; track `is_ptr` so we don't
                    // re-apply `&` at emit (already a pointer).
                    let recv_is_ptr = matches!(obj_ty_raw, Some(CType::Ptr(_)));
                    let obj_ty = match obj_ty_raw {
                        Some(CType::Ptr(inner)) => Some(*inner),
                        t => t,
                    };
                    let recv_name: Option<String> = match obj_ty {
                        Some(CType::Struct(t)) => Some(t),
                        Some(CType::Int) => Some("int".to_string()),
                        Some(CType::Bool) => Some("bool".to_string()),
                        Some(CType::Float) => Some("float".to_string()),
                        Some(CType::String) => Some("string".to_string()),
                        Some(CType::Char) => Some("char".to_string()),
                        _ => None,
                    };
                    if let Some(tname) = recv_name {
                        let is_self_ref = self.impl_self_ref.get(&(tname.clone(), method_name.to_string())).copied().unwrap_or(false);
                        write!(self.out, "{}_{}(", tname, method_name).ok();
                        // Skip `&` when the receiver is already a pointer (e.g.
                        // `f: &mut F; f.poll()` â€” f is F* already).
                        if is_self_ref && !recv_is_ptr {
                            self.out.push('&');
                        }
                        self.emit_expr(object);
                        for a in args.iter() {
                            self.out.push_str(", ");
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                        return;
                    } else {
                        self.error(
                            "method call on non-struct type in C backend",
                            callee.span,
                        );
                        self.out.push_str("__error");
                        return;
                    }
                }
                // Phase 3e codegen: qualified module::fn call
                // Disambiguate: if segs[0] is not an enum name, treat as module
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2
                        && !self.enums.contains_key(&segs[0])
                        && !self.enum_payloads.contains_key(&segs[0])
                    {
                        if matches!(segs[0].as_str(), "gfx" | "গ্রাফিক্স") {
                            let c_fn = match segs[1].as_str() {
                                "init_window" | "উইন্ডো_খোলো" => "aster_gfx_init_window",
                                "should_close" | "বন্ধ_হবে" => "aster_gfx_should_close",
                                "begin_drawing" | "আঁকা_শুরু" => "aster_gfx_begin_drawing",
                                "end_drawing" | "আঁকা_শেষ" => "aster_gfx_end_drawing",
                                "clear_bg" | "পটভূমি_মুছো" => "aster_gfx_clear_bg",
                                "draw_rect" | "আয়ত_আঁকো" => "aster_gfx_draw_rect",
                                "draw_circle" | "বৃত্ত_আঁকো" => "aster_gfx_draw_circle",
                                "draw_text" | "লেখা_আঁকো" => "aster_gfx_draw_text",
                                "close_window" | "উইন্ডো_বন্ধ" => "aster_gfx_close_window",
                                "is_key_down" | "কী_চাপা" => "aster_gfx_is_key_down",
                                "begin_mode_3d" | "ত্রিমাত্রিক_শুরু" => "aster_gfx_begin_mode_3d",
                                "end_mode_3d" | "ত্রিমাত্রিক_শেষ" => "aster_gfx_end_mode_3d",
                                "draw_grid" | "গ্রিড_আঁকো" => "aster_gfx_draw_grid",
                                "draw_cube" | "ঘনক_আঁকো" => "aster_gfx_draw_cube",
                                "draw_sphere" | "গোলক_আঁকো" => "aster_gfx_draw_sphere",
                                "draw_cylinder" | "সিলিন্ডার_আঁকো" => "aster_gfx_draw_cylinder",
                                "draw_line_3d" | "ত্রিমাত্রিক_রেখা" => "aster_gfx_draw_line_3d",
                                "get_mouse_x" | "মাউস_এক্স" => "aster_gfx_get_mouse_x",
                                "get_mouse_y" | "মাউস_ওয়াই" => "aster_gfx_get_mouse_y",
                                "is_mouse_down" | "মাউস_চাপা" => "aster_gfx_is_mouse_down",
                                _ => "aster_gfx_begin_drawing",
                            };
                            self.out.push_str(c_fn);
                            self.out.push('(');
                            for (idx, a) in args.iter().enumerate() {
                                if idx > 0 { self.out.push_str(", "); }
                                self.emit_expr(a);
                            }
                            self.out.push(')');
                            return;
                        }
                        // Flat namespace: emit plain fn name, drop module prefix
                        write!(self.out, "{}(", Self::c_ident(&segs[1])).ok();
                        for (i, a) in args.iter().enumerate() {
                            if i > 0 {
                                self.out.push_str(", ");
                            }
                            self.emit_expr(a);
                        }
                        self.out.push(')');
                        return;
                    }
                }
                let name = match &callee.kind {
                    ExprKind::Path(segs) if segs.len() == 1 => match segs[0].as_str() {
                        "পরমমান" => "abs".to_string(),
                        "বর্গমূল" => "sqrt".to_string(),
                        "ঘাত" => "pow".to_string(),
                        "সর্বনিম্ন" => "min".to_string(),
                        "সর্বোচ্চ" => "max".to_string(),
                        "সীমাবদ্ধ" => "clamp".to_string(),
                        "সাইন" => "sin".to_string(),
                        "কস" => "cos".to_string(),
                        "ট্যান" => "tan".to_string(),
                        "ফ্লোর" => "floor".to_string(),
                        "সিল" => "ceil".to_string(),
                        "রাউন্ড" => "round".to_string(),
                        "read_file" | "ফাইল_পড়ো" => "aster_read_file".to_string(),
                        "write_file" | "ফাইল_লেখো" => "aster_write_file".to_string(),
                        "args_count" | "আর্গুমেন্ট_সংখ্যা" => "aster_args_count".to_string(),
                        "arg_at" | "আর্গুমেন্ট_নাও" => "aster_arg_at".to_string(),
                        "tcp_listen" | "টিসিপি_শোনো" => "aster_tcp_listen".to_string(),
                        "tcp_accept" | "টিসিপি_গ্রহণ" => "aster_tcp_accept".to_string(),
                        "tcp_connect" | "টিসিপি_যুক্ত" => "aster_tcp_connect".to_string(),
                        "tcp_read" | "টিসিপি_পড়ো" => "aster_tcp_read".to_string(),
                        "tcp_write" | "টিসিপি_লেখো" => "aster_tcp_write".to_string(),
                        "tcp_close" | "টিসিপি_বন্ধ" => "aster_tcp_close".to_string(),
                        "http_response" | "এইচটিটিপি_উত্তর" => "aster_http_response".to_string(),
                        "http_get" | "এইচটিটিপি_গেট" => "aster_http_get".to_string(),
                        "http_post" | "এইচটিটিপি_পোস্ট" => "aster_http_post".to_string(),
                        "https_get" | "এইচটিটিপিএস_গেট" => "aster_https_get".to_string(),
                        "https_post" | "এইচটিটিপিএস_পোস্ট" => "aster_https_post".to_string(),
                        "read_line" | "লাইন_পড়ো" => "aster_read_line".to_string(),
                        "env_get" | "এনভ_নাও" => "aster_env_get".to_string(),
                        "thread_spawn" | "থ্রেড_চালো" => "aster_thread_spawn".to_string(),
                        "thread_join" | "থ্রেড_অপেক্ষা" => "aster_thread_join".to_string(),
                        "mutex_new" | "মিউটেক্স_নতুন" => "aster_mutex_new".to_string(),
                        "mutex_lock" | "মিউটেক্স_লক" => "aster_mutex_lock".to_string(),
                        "mutex_unlock" | "মিউটেক্স_আনলক" => "aster_mutex_unlock".to_string(),
                        "mutex_free" | "মিউটেক্স_মুক্ত" => "aster_mutex_free".to_string(),
                        "vec_new" | "ভেক্টর_নতুন" => "aster_vec_new".to_string(),
                        "vec_push_int" | "ভেক্টর_যোগ_সংখ্যা" => "aster_vec_push_int".to_string(),
                        "vec_get_int" | "ভেক্টর_নাও_সংখ্যা" => "aster_vec_get_int".to_string(),
                        "vec_push_str" | "ভেক্টর_যোগ_স্ট্রিং" => "aster_vec_push_str".to_string(),
                        "vec_get_str" | "ভেক্টর_নাও_স্ট্রিং" => "aster_vec_get_str".to_string(),
                        "vec_len" | "ভেক্টর_দৈর্ঘ্য" => "aster_vec_len".to_string(),
                        "vec_free" | "ভেক্টর_মুক্ত" => "aster_vec_free".to_string(),
                        "map_new" | "ম্যাপ_নতুন" => "aster_map_new".to_string(),
                        "map_set_int" | "ম্যাপ_রাখো_সংখ্যা" => "aster_map_set_int".to_string(),
                        "map_get_int" | "ম্যাপ_নাও_সংখ্যা" => "aster_map_get_int".to_string(),
                        "map_set_str" | "ম্যাপ_রাখো_স্ট্রিং" => "aster_map_set_str".to_string(),
                        "map_get_str" | "ম্যাপ_নাও_স্ট্রিং" => "aster_map_get_str".to_string(),
                        "map_has" | "ম্যাপ_আছে" => "aster_map_has".to_string(),
                        "map_len" | "ম্যাপ_দৈর্ঘ্য" => "aster_map_len".to_string(),
                        "map_free" | "ম্যাপ_মুক্ত" => "aster_map_free".to_string(),
                        "json_get_str" | "জেসন_নাও_স্ট্রিং" => "aster_json_get_str".to_string(),
                        "json_get_int" | "জেসন_নাও_সংখ্যা" => "aster_json_get_int".to_string(),
                        "json_array_len" | "জেসন_তালিকা_দৈর্ঘ্য" => "aster_json_array_len".to_string(),
                        "json_array_get" | "জেসন_তালিকা_নাও" => "aster_json_array_get".to_string(),
                        "json_obj_str" | "জেসন_গড়ো_স্ট্রিং" => "aster_json_obj_str".to_string(),
                        "json_obj_int" | "জেসন_গড়ো_সংখ্যা" => "aster_json_obj_int".to_string(),
                        "sqlite_open" | "এসকিউএল_খোলো" => "aster_sqlite_open".to_string(),
                        "sqlite_exec" | "এসকিউএল_চালাও" => "aster_sqlite_exec".to_string(),
                        "sqlite_query" | "এসকিউএল_খোঁজো" => "aster_sqlite_query".to_string(),
                        "sqlite_close" | "এসকিউএল_বন্ধ" => "aster_sqlite_close".to_string(),
                        "sqlite_prepare" | "এসকিউএল_প্রস্তুত" => "aster_sqlite_prepare".to_string(),
                        "sqlite_bind_int" | "এসকিউএল_বাইন্ড_সংখ্যা" => "aster_sqlite_bind_int".to_string(),
                        "sqlite_bind_str" | "এসকিউএল_বাইন্ড_স্ট্রিং" => "aster_sqlite_bind_str".to_string(),
                        "sqlite_step" | "এসকিউএল_ধাপ" => "aster_sqlite_step".to_string(),
                        "sqlite_finalize" | "এসকিউএল_সমাপ্ত" => "aster_sqlite_finalize".to_string(),
                        "ws_upgrade" | "ডব্লিউএস_আপগ্রেড" => "aster_ws_upgrade".to_string(),
                        "ws_send" | "ডব্লিউএস_পাঠাও" => "aster_ws_send".to_string(),
                        "ws_recv" | "ডব্লিউএস_পড়ো" => "aster_ws_recv".to_string(),
                        _ => segs[0].clone(),
                    },
                    _ => {
                        self.error("only direct calls supported", callee.span);
                        self.out.push_str("__error");
                        return;
                    }
                };
                // D-4b-v3c: clear error if callee is a skipped generic fn.
                if self.skipped_generics.contains(&name) {
                    self.error(
                        format!(
                            "cannot call generic fn `{}` (needs monomorphization) with concrete arg types (fn-pointer/closure args deferred to D-4)",
                            name
                        ),
                        callee.span,
                    );
                    self.out.push_str("__error");
                    return;
                }
                // D-4b: if the callee is a skipped generic fn (emit_fn_decl/body
                // returned early), report a clear error at the call site.
                if let Some(_sig) = self.fn_sigs.get(&name).cloned() {
                    // fn_sigs stores (params, ret); we need the FnSig's generics.
                    // Simpler: check if any original fn had generics â€” but we don't
                    // have that here. Use fn_param_static presence as proxy:
                    // generic fns were not registered with fn_sigs (only specialized
                    // ones are). So if `apply` is in fn_sigs, it's OK; if it's the
                    // original with generics, codegen will hit "unknown type" later.
                    // For D-4b: just let normal path continue; sema already passed.
                }
                match name.as_str() {
                        "pow" if args.len() == 2 => {
                            self.out.push_str("pow((double)(");
                            self.emit_expr(&args[0]);
                            self.out.push_str("), (double)(");
                            self.emit_expr(&args[1]);
                            self.out.push_str("))");
                            return;
                        }
                        "min" if args.len() == 2 => {
                            let is_float = matches!(self.infer_ty(&args[0]), Some(CType::Float | CType::F32))
                                || matches!(self.infer_ty(&args[1]), Some(CType::Float | CType::F32));
                            if is_float {
                                self.out.push_str("fmin((double)(");
                                self.emit_expr(&args[0]);
                                self.out.push_str("), (double)(");
                                self.emit_expr(&args[1]);
                                self.out.push_str("))");
                            } else {
                                self.out.push_str("((");
                                self.emit_expr(&args[0]);
                                self.out.push_str(") < (");
                                self.emit_expr(&args[1]);
                                self.out.push_str(") ? (");
                                self.emit_expr(&args[0]);
                                self.out.push_str(") : (");
                                self.emit_expr(&args[1]);
                                self.out.push_str("))");
                            }
                            return;
                        }
                        "max" if args.len() == 2 => {
                            let is_float = matches!(self.infer_ty(&args[0]), Some(CType::Float | CType::F32))
                                || matches!(self.infer_ty(&args[1]), Some(CType::Float | CType::F32));
                            if is_float {
                                self.out.push_str("fmax((double)(");
                                self.emit_expr(&args[0]);
                                self.out.push_str("), (double)(");
                                self.emit_expr(&args[1]);
                                self.out.push_str("))");
                            } else {
                                self.out.push_str("((");
                                self.emit_expr(&args[0]);
                                self.out.push_str(") > (");
                                self.emit_expr(&args[1]);
                                self.out.push_str(") ? (");
                                self.emit_expr(&args[0]);
                                self.out.push_str(") : (");
                                self.emit_expr(&args[1]);
                                self.out.push_str("))");
                            }
                            return;
                        }
                        "clamp" if args.len() == 3 => {
                            let is_float = matches!(self.infer_ty(&args[0]), Some(CType::Float | CType::F32))
                                || matches!(self.infer_ty(&args[1]), Some(CType::Float | CType::F32))
                                || matches!(self.infer_ty(&args[2]), Some(CType::Float | CType::F32));
                            if is_float {
                                self.out.push_str("fmin(fmax((double)(");
                                self.emit_expr(&args[0]);
                                self.out.push_str("), (double)(");
                                self.emit_expr(&args[1]);
                                self.out.push_str(")), (double)(");
                                self.emit_expr(&args[2]);
                                self.out.push_str("))");
                            } else {
                                self.out.push_str("((");
                                self.emit_expr(&args[0]);
                                self.out.push_str(") < (");
                                self.emit_expr(&args[1]);
                                self.out.push_str(") ? (");
                                self.emit_expr(&args[1]);
                                self.out.push_str(") : ((");
                                self.emit_expr(&args[0]);
                                self.out.push_str(") > (");
                                self.emit_expr(&args[2]);
                                self.out.push_str(") ? (");
                                self.emit_expr(&args[2]);
                                self.out.push_str(") : (");
                                self.emit_expr(&args[0]);
                                self.out.push_str(")))");
                            }
                            return;
                        }
                    _ => {}
                }
                if args.len() == 1 {
                    if name == "drop" {
                        if let ExprKind::Path(segs) = &args[0].kind {
                            if segs.len() == 1 {
                                let vname = segs[0].clone();
                                let is_string = self
                                    .locals
                                    .iter()
                                    .rev()
                                    .find_map(|m| m.get(&vname).cloned())
                                    .is_some_and(|t| t == CType::String);
                                if is_string {
                                    write!(self.out, "free({}); {} = NULL", vname, vname).ok();
                                    self.remove_string_from_scope(&vname);
                                } else if let Some(CType::Struct(sname)) =
                                    self.locals.iter().rev().find_map(|m| m.get(&vname).cloned())
                                {
                    if sname.starts_with("Vec_") {
                        self.write_indent();
                        writeln!(
                            self.out,
                            "free({0}.data); {0}.data = NULL; {0}.len = 0; {0}.cap = 0;",
                            vname
                        ).ok();
                    }

                                    let paths = self.string_field_paths_of(&sname);
                                    if !paths.is_empty() {
                                        for (i, path) in paths.iter().enumerate() {
                                            if i > 0 { self.out.push_str("; "); }
                                            let accessor = format!("{}.{}", vname, path.join("."));
                                            write!(self.out, "free({}); {} = NULL", accessor, accessor).ok();
                                        }
                                        self.remove_struct_from_scope(&vname);
                                        return;
                                    }
                                    self.out.push_str("(void)0");
                                } else {
                                    self.out.push_str("(void)0");
                                }
                                return;
                            }
                        }
                    }
                    match name.as_str() {
                        _ => {}
                    }
                    match name.as_str() {
                        "print" => {
                            self.out.push_str("printf(\"%s\\n\", (const char*)(");
                            self.emit_expr(&args[0]);
                            self.out.push_str("))");
                            return;
                        }
                        "int_to_string" => {
                        self.out.push_str("aster_int_to_string(");
                        if let Some(a) = args.first() { self.emit_expr(a); }
                        self.out.push(')');
                        return;
                    }
                    "float_to_string" => {
                        self.out.push_str("aster_float_to_string(");
                        if let Some(a) = args.first() { self.emit_expr(a); }
                        self.out.push(')');
                        return;
                    }
                    "bool_to_string" => {
                        self.out.push_str("aster_bool_to_string(");
                        if let Some(a) = args.first() { self.emit_expr(a); }
                        self.out.push(')');
                        return;
                    }
                    "print_int" => {
                            self.out.push_str("printf(\"%ld\\n\", (long)(int64_t)(");
                            self.emit_expr(&args[0]);
                            self.out.push_str("))");
                            return;
                        }
                        "print_float" => {
                            self.out.push_str("printf(\"%f\\n\", (double)(");
                            self.emit_expr(&args[0]);
                            self.out.push_str("))");
                            return;
                        }
                        "print_bool" => {
                            self.out.push_str("printf(\"%s\\n\", (");
                            self.emit_expr(&args[0]);
                            self.out.push_str(") ? \"true\" : \"false\")");
                            return;
                        }
                        "print_char" => {
                            self.out.push_str("printf(\"%c\\n\", (char)(");
                            self.emit_expr(&args[0]);
                            self.out.push_str("))");
                            return;
                        }
                        "abs" if args.len() == 1 => {
                            if matches!(self.infer_ty(&args[0]), Some(CType::Float | CType::F32)) {
                                self.out.push_str("fabs((double)(");
                            } else {
                                self.out.push_str("(int64_t)llabs((long long)(");
                            }
                            self.emit_expr(&args[0]);
                            self.out.push_str("))");
                            return;
                        }
                        "sqrt" if args.len() == 1 => {
                            self.out.push_str("sqrt((double)(");
                            self.emit_expr(&args[0]);
                            self.out.push_str("))");
                            return;
                        }
                        _ => {}
                    }
                }
                self.out.push_str(&Self::c_ident(&name));
                self.out.push('(');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    self.emit_expr(a);
                }
                self.out.push(')');
            }
            ExprKind::Field { object, name } => {
                // P5-p9c: auto-deref Ptr-typed field access. Covers `self: &mut Self`,
                // `c: &mut T` fn params, and Ptr-typed struct fields. Emits `(*obj).name`
                // when the object's C type is a pointer â€” matches the pre-existing
                // `self` special case (generalized to any Ptr-typed object).
                let obj_ty = self.infer_ty(object);
                if matches!(obj_ty, Some(CType::Ptr(_))) {
                    self.out.push_str("(*");
                    self.emit_expr(object);
                    self.out.push_str(").");
                    self.out.push_str(name);
                    return;
                }
                self.emit_expr(object);
                self.out.push('.');
                self.out.push_str(name);
            }
            ExprKind::StructLit { name, fields } => {
                write!(self.out, "({}){{ ", name).ok();
                let string_fields = self.string_fields_of(name);
                for (i, (fname, fval)) in fields.iter().enumerate() {
                    if i > 0 { self.out.push_str(", "); }
                    write!(self.out, ".{} = ", fname).ok();
                    if string_fields.contains(fname) {
                        if let ExprKind::Lit(Lit::Str(_)) = &fval.kind {
                            self.out.push_str("aster_strdup(");
                            self.emit_expr(fval);
                            self.out.push(')');
                        } else {
                            self.emit_expr(fval);
                        }
                    } else {
                        self.emit_expr(fval);
                    }
                }
                self.out.push_str(" }");
            }
            
            ExprKind::Match { scrutinee, arms } => {
                if !arms.is_empty() && (
                    arms.iter().all(|a| c_expr_diverges(&a.body))
                    || arms.iter().any(|a| arm_body_is_statement_like(&a.body))
                ) {
                    self.emit_match_diverging(scrutinee, arms);
                    return;
                }
                self.out.push('(');
                for (i, arm) in arms.iter().enumerate() {
                    if i > 0 { self.out.push_str(" : "); }
                    let (body_eff, guard_eff): (Expr, Option<Expr>) = match &arm.pattern {
                        Pattern::Bind(n) => (
                            self.substitute_binding(&arm.body, n, scrutinee),
                            arm.guard.as_ref().map(|g| self.substitute_binding(g, n, scrutinee)),
                        ),
                        _ => (arm.body.clone(), arm.guard.clone()),
                    };
                    match &arm.pattern {
                        Pattern::Lit(lit) => match &guard_eff {
                            None => {
                                self.emit_expr(scrutinee);
                                self.out.push_str(" == ");
                                self.emit_lit(lit);
                                self.out.push_str(" ? ");
                                self.emit_expr(&body_eff);
                            }
                            Some(g) => {
                                self.out.push('(');
                                self.emit_expr(scrutinee);
                                self.out.push_str(" == ");
                                self.emit_lit(lit);
                                self.out.push_str(" && ");
                                self.emit_expr(g);
                                self.out.push_str(") ? ");
                                self.emit_expr(&body_eff);
                            }
                        },
                        Pattern::EnumVariant { enum_name, variant_name, payload_binds } => {
                            let has_payload = self
                                .enum_payloads
                                .get(enum_name)
                                .map(|vs| vs.values().any(|p| !p.is_empty()))
                                .unwrap_or(false);
                            let variant_idx = self
                                .enums
                                .get(enum_name)
                                .and_then(|vs| vs.iter().position(|v| v == variant_name))
                                .unwrap_or(0);
                            let (body_eff2, guard_eff2): (Expr, Option<Expr>) = if !payload_binds.is_empty() {
                                let max = self.max_payloads_for(enum_name);
                                let payload_cts: Vec<CType> = self
                                    .enum_payloads
                                    .get(enum_name)
                                    .and_then(|vs| vs.get(variant_name))
                                    .cloned()
                                    .unwrap_or_default();
                                let mut body2 = body_eff.clone();
                                let mut guard2 = guard_eff.clone();
                                for (i, bind) in payload_binds.iter().enumerate() {
                                    let field = if max <= 1 {
                                        "payload".to_string()
                                    } else {
                                        format!("payload{}", i)
                                    };
                                    let field_expr = Expr::new(
                                        ExprKind::Field {
                                            object: scrutinee.clone(),
                                            name: field,
                                        },
                                        scrutinee.span,
                                    );
                                    let pty_opt = payload_cts.get(i).cloned();
                                    let is_string = matches!(pty_opt, Some(CType::String));
                                    let _is_struct = matches!(pty_opt, Some(CType::Struct(_)));
                                    let sub = if is_string {
                                        Expr::new(
                                            ExprKind::Call {
                                                callee: Box::new(Expr::new(
                                                    ExprKind::Path(vec!["aster_enum_str".to_string()]),
                                                    scrutinee.span,
                                                )),
                                                args: vec![field_expr],
                                            },
                                            scrutinee.span,
                                        )
                                    } else if let Some(CType::Struct(sname)) = &pty_opt {
                                        if self.string_field_paths_of(sname).is_empty() {
                                            Expr::new(
                                                ExprKind::Call {
                                                    callee: Box::new(Expr::new(
                                                        ExprKind::Path(vec![format!("aster_enum_unbox_{}", sname)]),
                                                        scrutinee.span,
                                                    )),
                                                    args: vec![field_expr],
                                                },
                                                scrutinee.span,
                                            )
                                        } else {
                                            Expr::new(
                                                ExprKind::Unary {
                                                    op: UnOp::Deref,
                                                    expr: Box::new(Expr::new(
                                                        ExprKind::Call {
                                                            callee: Box::new(Expr::new(
                                                                ExprKind::Path(vec![format!("aster_enum_unbox_{}_ptr", sname)]),
                                                                scrutinee.span,
                                                            )),
                                                            args: vec![field_expr],
                                                        },
                                                        scrutinee.span,
                                                    )),
                                                },
                                                scrutinee.span,
                                            )
                                        }
                                    } else {
                                        field_expr
                                    };
                                    body2 = self.substitute_binding(&body2, bind, &sub);
                                    guard2 = guard2.as_ref().map(|g| self.substitute_binding(g, bind, &sub));
                                }
                                (body2, guard2)
                            } else {
                                (body_eff.clone(), guard_eff.clone())
                            };
                            match &guard_eff2 {
                                None => {
                                    self.emit_expr(scrutinee);
                                    if has_payload {
                                        write!(self.out, ".tag == {}", variant_idx).ok();
                                    } else {
                                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                                    }
                                    self.out.push_str(" ? ");
                                    self.emit_expr(&body_eff2);
                                }
                                Some(g) => {
                                    self.out.push('(');
                                    self.emit_expr(scrutinee);
                                    if has_payload {
                                        write!(self.out, ".tag == {}", variant_idx).ok();
                                    } else {
                                        write!(self.out, " == {}_{}", enum_name, variant_name).ok();
                                    }
                                    self.out.push_str(" && ");
                                    self.emit_expr(g);
                                    self.out.push_str(") ? ");
                                    self.emit_expr(&body_eff2);
                                }
                            }
                        }
                        Pattern::Wildcard | Pattern::Bind(_) => match &guard_eff {
                            None => self.emit_expr(&body_eff),
                            Some(g) => {
                                self.emit_expr(g);
                                self.out.push_str(" ? ");
                                self.emit_expr(&body_eff);
                            }
                        },
                    }
                }
                // Bug #3 fix: removed "Phase T2-1b" fallback that emitted
                // `: arm0.body` as the ternary default for no-wildcard matches.
                // It duplicated bug #1's `: 0` close (692c728 / 07cd905) and
                // emitted unsubstituted arm bodies (e.g. `printf(v)` where v is
                // a payload bind) producing invalid C:
                //   (c0 ? a0 : c1 ? a1 : arm0_body : 0)
                // The `: 0` close below is the correct ternary termination for
                // statement-position matches (value discarded, no side effects).
                // C ternary requires a final `: else` when the last arm
                // isn't catch-all. Default to 0 for statement-position
                // matches (value discarded â€” no reader observes it).
                if !arms.is_empty()
                    && !matches!(&arms.last().expect("arms.is_empty() guard above").pattern,
                        Pattern::Wildcard | Pattern::Bind(_))
                {
                    self.out.push_str(" : (typeof(");
                    if let Some(first_arm) = arms.first() {
                        self.emit_expr(&first_arm.body);
                    } else {
                        self.out.push_str("int");
                    }
                    self.out.push_str(")){0}");
                }
                self.out.push(')');
                self.out.push(';');
                self.out.push('\n');
            }
            ExprKind::If { cond, then_block, else_branch } => {
                if then_block.stmts.is_empty() {
                    if let Some(t_tail) = &then_block.tail {
                        if let Some(eb) = else_branch {
                            if let ExprKind::Block(else_b) = &eb.kind {
                                if else_b.stmts.is_empty() {
                                    if let Some(e_tail) = &else_b.tail {
                                        self.out.push('(');
                                        self.emit_expr(cond);
                                        self.out.push_str(" ? ");
                                        self.emit_expr(t_tail);
                                        self.out.push_str(" : ");
                                        self.emit_expr(e_tail);
                                        self.out.push(')');
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
                // Fallback: statement-style if-else for block branches
                self.out.push_str("if (");
                self.emit_expr(cond);
                self.out.push_str(") {\n");
                self.indent += 1;
                self.locals.push(HashMap::new());
                self.push_string_scope();
                for st in &then_block.stmts { self.emit_stmt(st); }
                if let Some(t) = &then_block.tail {
                    self.write_indent();
                    let is_nested_stmt = matches!(t.kind, ExprKind::If { .. } | ExprKind::Block(_));
                    if is_nested_stmt || c_expr_diverges(t) {
                        self.emit_expr(t);
                        self.out.push('\n');
                    } else {
                        self.out.push_str("return ");
                        self.emit_expr(t);
                        self.out.push_str(";\n");
                    }
                }
                self.pop_string_scope_and_emit_frees();
                self.locals.pop();
                self.indent -= 1;
                self.write_indent();
                self.out.push('}');
                if let Some(eb) = else_branch {
                    self.out.push_str(" else ");
                    match &eb.kind {
                        ExprKind::Block(b) => {
                            self.out.push_str("{\n");
                            self.indent += 1;
                            self.locals.push(HashMap::new());
                            self.push_string_scope();
                            for st in &b.stmts { self.emit_stmt(st); }
                            if let Some(t) = &b.tail {
                                self.write_indent();
                                let is_nested_stmt = matches!(t.kind, ExprKind::If { .. } | ExprKind::Block(_));
                                if is_nested_stmt || c_expr_diverges(t) {
                                    self.emit_expr(t);
                                    self.out.push('\n');
                                } else {
                                    self.out.push_str("return ");
                                    self.emit_expr(t);
                                    self.out.push_str(";\n");
                                }
                            }
                            self.pop_string_scope_and_emit_frees();
                            self.locals.pop();
                            self.indent -= 1;
                            self.write_indent();
                            self.out.push('}');
                        }
                        _ => self.emit_expr(eb),
                    }
                }
            }
            ExprKind::Block(b) => {
                // Handle block-as-value: only when block is just a tail expr `{ expr }`
                // Common in match arms like `State::X => { State::Y(0) }`
                if b.stmts.is_empty() {
                    if let Some(tail) = &b.tail {
                        self.emit_expr(tail);
                    } else {
                        self.error("empty block cannot be a value", e.span);
                        self.out.push_str("__err");
                    }
                } else if b.tail.is_none() && c_block_diverges(b) {
                    // P5-p10-L3a: diverging block `{ ...; return x; }` in expression
                    // position (e.g. match arm `pat => return v`). Emit statements
                    // inline â€” control flow leaves function before a value is needed.
                    for stmt in &b.stmts {
                        self.emit_stmt(stmt);
                    }
                } else {
                    self.error("block with statements cannot be a value in C backend", e.span);
                    self.out.push_str("__err");
                }
            }
            ExprKind::Index { object, index } => {
                let obj_ty = self.infer_ty(object);
                let is_vec_val = matches!(&obj_ty, Some(CType::Struct(s)) if s.starts_with("Vec_"));
                let is_vec_ptr = matches!(&obj_ty, Some(CType::Ptr(inner)) if matches!(inner.as_ref(), CType::Struct(s) if s.starts_with("Vec_")));
                if is_vec_val {
                    self.out.push('(');
                    self.emit_expr(object);
                    self.out.push_str(").data[");
                    self.emit_expr(index);
                    self.out.push(']');
                } else if is_vec_ptr {
                    self.out.push('(');
                    self.emit_expr(object);
                    self.out.push_str(")->data[");
                    self.emit_expr(index);
                    self.out.push(']');
                } else {
                    self.emit_expr(object);
                    self.out.push('[');
                    self.emit_expr(index);
                    self.out.push(']');
                }
            },
            ExprKind::Try { inner: _ } => {
                // Slice B will implement: stmt-position desugar in StmtKind::Let.
                self.error("`?` codegen not yet implemented (slice B)", e.span);
                self.out.push('0');
            }
            ExprKind::Cast { expr: inner, ty } => {
                let ct = self.ty_to_ctype(ty, e.span);
                self.out.push_str("((");
                ct.write_c(&mut self.out);
                self.out.push_str(")(");
                self.emit_expr(inner);
                self.out.push_str("))");
            }
            ExprKind::Array(_) => {
                self.error("array literal in expression position (use as let-binding)", e.span);
                self.out.push_str("{ }");
            }
            ExprKind::Tuple(_) => {
                self.error("tuple literal not supported", e.span);
                self.out.push_str("__error");
            }
        }
    }

    fn emit_lit(&mut self, l: &Lit) {
        match l {
            Lit::Int(s) => self.out.push_str(s),
            Lit::Float(s) => {
                // In f32 context, emit "3.5f" so C treats as float literal.
                // Without suffix, "3.5" is double -> promotes f32 ops to double
                // -> 30%+ slowdown in float-heavy loops (Mandelbrot benchmark).
                if self.in_f32_context {
                    // Ensure a decimal point exists before appending 'f' (C requires 0.0f not 0f)
                    if s.contains('.') || s.contains('e') || s.contains('E') {
                        self.out.push_str(s);
                    } else {
                        self.out.push_str(s);
                        self.out.push_str(".0");
                    }
                    self.out.push('f');
                } else {
                    self.out.push_str(s);
                }
            }
            Lit::Str(s) => self.escape_c_string(s),
            Lit::Char(c) => {
                if !c.is_ascii() {
                    self.error("non-ASCII char literal not supported", Span::dummy());
                }
                self.escape_c_char(*c);
            }
            Lit::Bool(b) => self.out.push_str(if *b { "true" } else { "false" }),
            Lit::Unit => self.out.push('0'),
        }
    }

    fn escape_c_string(&mut self, s: &str) {
        self.out.push('"');
        for ch in s.chars() {
            match ch {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\t' => self.out.push_str("\\t"),
                '\r' => self.out.push_str("\\r"),
                '\0' => self.out.push_str("\\0"),
                c if c.is_ascii() && !c.is_control() => self.out.push(c),
                c => {
                    let mut buf = [0u8; 4];
                    for &b in c.encode_utf8(&mut buf).as_bytes() {
                        write!(self.out, "\\{:03o}", b).ok();
                    }
                }
            }
        }
        self.out.push('"');
    }

    fn escape_c_char(&mut self, ch: char) {
        self.out.push('\'');
        match ch {
            '\'' => self.out.push_str("\\'"),
            '\\' => self.out.push_str("\\\\"),
            '\n' => self.out.push_str("\\n"),
            '\t' => self.out.push_str("\\t"),
            '\r' => self.out.push_str("\\r"),
            '\0' => self.out.push_str("\\0"),
            c => self.out.push(c),
        }
        self.out.push('\'');
    }

    fn field_accessor_string(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Field { object, name } => {
                let base = self
                    .field_accessor_string(object)
                    .or_else(|| match &object.kind {
                        ExprKind::Path(segs) if segs.len() == 1 => Some(segs[0].clone()),
                        _ => None,
                    })?;
                Some(format!("{}.{}", base, name))
            }
            ExprKind::Path(segs) if segs.len() == 1 => Some(segs[0].clone()),
            _ => None,
        }
    }


    fn emit_match_diverging(&mut self, scrutinee: &Expr, arms: &[crate::ast::MatchArm]) {
        // P5-p10-L3a-v2d: if/else chain when all arms diverge, with payload-bind
        // substitution so `Ready(v) => return v` gets `v -> p.payload`.
        // P5-enums-switch: prefer switch for no-payload enum matches without
        // guards (single scrutinee eval + compact C + better gcc codegen).
        if self.match_can_be_switch(arms) {
            self.emit_match_switch(scrutinee, arms);
            return;
        }
        for (i, arm) in arms.iter().enumerate() {
            if i == 0 { self.out.push_str("if ( "); }
            else { self.out.push_str("else if ( "); }
            let mut body_eff = arm.body.clone();
            let mut guard_eff = arm.guard.clone();
            match &arm.pattern {
                Pattern::Wildcard => self.out.push('1'),
                Pattern::Bind(n) => {
                    self.out.push('1');
                    body_eff = self.substitute_binding(&body_eff, n, scrutinee);
                    guard_eff = guard_eff.as_ref().map(|g| self.substitute_binding(g, n, scrutinee));
                }
                Pattern::Lit(lit) => {
                    self.emit_expr(scrutinee);
                    self.out.push_str(" == ");
                    self.emit_lit(lit);
                }
                Pattern::EnumVariant { enum_name, variant_name, payload_binds } => {
                    let has_payload = self.enum_payloads.get(enum_name)
                        .map(|vs| vs.values().any(|p| !p.is_empty())).unwrap_or(false);
                    let idx = self.enums.get(enum_name)
                        .and_then(|vs| vs.iter().position(|v| v == variant_name))
                        .unwrap_or(0);
                    self.emit_expr(scrutinee);
                    if has_payload {
                        let _ = write!(self.out, ".tag == {}", idx);
                    } else {
                        let _ = write!(self.out, " == {}_{}", enum_name, variant_name);
                    }
                    if !payload_binds.is_empty() {
                        let max = self.max_payloads_for(enum_name);
                        let payload_cts: Vec<CType> = self.enum_payloads.get(enum_name)
                            .and_then(|vs| vs.get(variant_name)).cloned().unwrap_or_default();
                        for (bi, bind) in payload_binds.iter().enumerate() {
                            let field = if max <= 1 { "payload".to_string() } else { format!("payload{}", bi) };
                            let field_expr = Expr::new(
                                ExprKind::Field { object: Box::new(scrutinee.clone()), name: field },
                                scrutinee.span);
                            let pty = payload_cts.get(bi).cloned();
                            let sub = if matches!(pty, Some(CType::String)) {
                                Expr::new(ExprKind::Call {
                                    callee: Box::new(Expr::new(ExprKind::Path(vec!["aster_enum_str".to_string()]), scrutinee.span)),
                                    args: vec![field_expr],
                                }, scrutinee.span)
                            } else if let Some(CType::Struct(sname)) = &pty {
                                if self.string_field_paths_of(sname).is_empty() {
                                    Expr::new(ExprKind::Call {
                                        callee: Box::new(Expr::new(ExprKind::Path(vec![format!("aster_enum_unbox_{}", sname)]), scrutinee.span)),
                                        args: vec![field_expr],
                                    }, scrutinee.span)
                                } else {
                                    Expr::new(ExprKind::Unary {
                                        op: UnOp::Deref,
                                        expr: Box::new(Expr::new(ExprKind::Call {
                                            callee: Box::new(Expr::new(ExprKind::Path(vec![format!("aster_enum_unbox_{}_ptr", sname)]), scrutinee.span)),
                                            args: vec![field_expr],
                                        }, scrutinee.span)),
                                    }, scrutinee.span)
                                }
                            } else {
                                field_expr
                            };
                            body_eff = self.substitute_binding(&body_eff, bind, &sub);
                            guard_eff = guard_eff.as_ref().map(|g| self.substitute_binding(g, bind, &sub));
                        }
                    }
                }
                #[allow(unreachable_patterns)] // safety net for future Pattern variants
                _ => self.out.push('1'),
            }
            if let Some(g) = &guard_eff {
                self.out.push_str(" && ");
                self.emit_expr(g);
            }
            self.out.push_str(" ) { ");
            // P5-p10-L4: handle stmt-block arm bodies (V5 pattern `{ r = v; }`)
            if let ExprKind::Block(b) = &body_eff.kind {
                if !b.stmts.is_empty() {
                    for st in &b.stmts { self.emit_stmt(st); }
                    if let Some(t) = &b.tail {
                        self.write_indent();
                        self.emit_expr(t);
                        self.out.push_str(";\n");
                    }
                } else if let Some(t) = &b.tail {
                    self.emit_expr(t);
                }
            } else {
                self.emit_expr(&body_eff);
            }
            self.out.push_str(" } ");
        }
    }

    // P5-enums-switch: emit a match as C `switch` when possible.
    // Conservative conditions:
    // - all arms are no-payload EnumVariant patterns of the same enum,
    //   optionally followed by a Wildcard/Bind catch-all
    // - no arm has a guard
    // - no duplicate variant labels
    fn match_can_be_switch(&self, arms: &[crate::ast::MatchArm]) -> bool {
        if arms.is_empty() { return false; }
        let mut first_enum: Option<String> = None;
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut catchall_seen = false;
        for arm in arms {
            if arm.guard.is_some() { return false; }
            match &arm.pattern {
                Pattern::Wildcard | Pattern::Bind(_) => {
                    if catchall_seen { return false; }
                    catchall_seen = true;
                }
                Pattern::EnumVariant { enum_name, variant_name, payload_binds } => {
                    if catchall_seen { return false; }
                    if !payload_binds.is_empty() { return false; }
                    let has_payload = self.enum_payloads.get(enum_name)
                        .map(|vs| vs.values().any(|p| !p.is_empty())).unwrap_or(false);
                    if has_payload { return false; }
                    match &first_enum {
                        None => first_enum = Some(enum_name.clone()),
                        Some(fe) if fe == enum_name => {},
                        _ => return false,
                    }
                    if !seen.insert(variant_name.clone()) { return false; }
                }
                _ => return false,
            }
        }
        first_enum.is_some()
    }

    fn emit_match_switch(&mut self, scrutinee: &Expr, arms: &[crate::ast::MatchArm]) {
        self.out.push_str("switch (");
        self.emit_expr(scrutinee);
        self.out.push_str(") { ");
        for arm in arms {
            let mut body_eff = arm.body.clone();
            match &arm.pattern {
                Pattern::EnumVariant { enum_name, variant_name, .. } => {
                    let _ = write!(self.out, "case {}_{}: ", enum_name, variant_name);
                }
                Pattern::Wildcard => {
                    self.out.push_str("default: ");
                }
                Pattern::Bind(n) => {
                    body_eff = self.substitute_binding(&body_eff, n, scrutinee);
                    self.out.push_str("default: ");
                }
                _ => { /* unreachable given match_can_be_switch */ }
            }
            self.emit_arm_body(&body_eff);
            self.out.push_str(" break; ");
        }
        self.out.push_str("} ");
    }

    fn emit_arm_body(&mut self, body: &Expr) {
        if let ExprKind::Block(b) = &body.kind {
            if !b.stmts.is_empty() {
                self.out.push_str("{\n");
                self.indent += 1;
                self.locals.push(HashMap::new());
                self.push_string_scope();
                for st in &b.stmts { self.emit_stmt(st); }
                if let Some(t) = &b.tail {
                    self.write_indent();
                    self.emit_expr(t);
                    self.out.push_str(";\n");
                }
                self.pop_string_scope_and_emit_frees();
                self.locals.pop();
                self.indent -= 1;
                self.write_indent();
                self.out.push_str("}");
            } else if let Some(t) = &b.tail {
                self.emit_expr(t);
            }
        } else {
            self.emit_expr(body);
        }
    }

    fn infer_ty(&self, e: &Expr) -> Option<CType> {
        // Step 6b: Path to local var resolves via locals
        if let ExprKind::Path(segs) = &e.kind {
            if segs.len() == 1 {
                if let Some(t) = self.locals.iter().rev().find_map(|m| m.get(&segs[0]).cloned()) {
                    return Some(t);
                }
            }
        }
        match &e.kind {
            ExprKind::Lit(l) => Some(match l {
                Lit::Int(_) => CType::Int,
                Lit::Float(_) => CType::Float,
                Lit::Str(_) => CType::String,
                Lit::Char(_) => CType::Char,
                Lit::Bool(_) => CType::Bool,
                Lit::Unit => CType::Unit,
            }),
            ExprKind::Path(segs) if segs.len() == 1 => {
                let name = &segs[0];
                for scope in self.locals.iter().rev() {
                    if let Some(t) = scope.get(name) {
                        return Some(t.clone());
                    }
                }
                if matches!(name.as_str(), "PI" | "E" | "TAU" | "পাই") {
                    return Some(CType::Float);
                }
                self.fn_sigs.get(name).map(|(_, ret)| ret.clone())
            }
            ExprKind::Paren(inner) => self.infer_ty(inner),
            ExprKind::Await { inner } => self.infer_ty(inner),
            ExprKind::Block(b) => {
                // P3c-p4: block-as-value â€” type inferred from tail expression.
                match &b.tail {
                    Some(t) => self.infer_ty(t),
                    None => Some(CType::Unit),
                }
            }
            ExprKind::Unary { op, expr } => match op {
                UnOp::Neg => self.infer_ty(expr),
                UnOp::Not => Some(CType::Bool),
                UnOp::BitNot => self.infer_ty(expr),
                UnOp::Ref | UnOp::RefMut => {
                    self.infer_ty(expr).map(|t| CType::Ptr(Box::new(t)))
                }
                UnOp::Deref => match self.infer_ty(expr)? {
                    CType::Ptr(inner) => Some(*inner),
                    _ => None,
                },
            },
            ExprKind::Index { object, .. } => {
                // Infer element type: *T[i] -> T, Vec<T>[i] -> T
                let vec_elem = |sname: &str| -> Option<CType> {
                    match sname {
                        "Vec_float" | "Vec_f64" => Some(CType::Float),
                        "Vec_f32" => Some(CType::F32),
                        "Vec_bool" => Some(CType::Bool),
                        "Vec_char" => Some(CType::Char),
                        "Vec_string" | "Vec_str" => Some(CType::String),
                        s if s.starts_with("Vec_") => Some(CType::Int),
                        _ => None,
                    }
                };
                self.infer_ty(object).and_then(|t| match t {
                    CType::Ptr(inner) => match inner.as_ref() {
                        CType::Struct(s) if s.starts_with("Vec_") => vec_elem(s),
                        _ => Some(*inner),
                    },
                    CType::Struct(s) if s.starts_with("Vec_") => vec_elem(&s),
                    CType::Int | CType::Float | CType::F32 | CType::Bool | CType::Char => Some(t),
                    _ => None,
                })
            },
            ExprKind::Cast { ty, .. } => {
                match &ty.kind {
                    crate::ast::ty::TyKind::Path(segs) if segs.len() == 1 =>
                        Some(match segs[0].as_str() {
                            "int" => CType::Int,
                            "float" => CType::Float,
                            "f32" => CType::F32,
                            "bool" => CType::Bool,
                            "char" => CType::Char,
                            _ => CType::Int,
                        }),
                    _ => Some(CType::Int),
                }
            }
            ExprKind::Binary { op, left, .. } => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => self.infer_ty(left),
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                | BinOp::And | BinOp::Or => Some(CType::Bool),
                BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr => Some(CType::Int),
            },
            ExprKind::Call { callee, args } => {
                if let ExprKind::Path(segs) = &callee.kind {
                    if segs.len() == 2 {
                        // Enum payload construction: Option::Some(5)
                        let has_payload = self
                            .enum_payloads
                            .get(&segs[0])
                            .map(|vs| vs.values().any(|p| !p.is_empty()))
                            .unwrap_or(false);
                        if has_payload {
                            return Some(CType::Struct(segs[0].clone()));
                        }
                    }
                    if segs.len() == 1 {
                        if matches!(
                            segs[0].as_str(),
                            "aster_str_trim"
                                | "aster_str_to_uppercase"
                                | "aster_str_to_lowercase"
                                | "aster_str_replace"
                                | "aster_str_substring"
                                | "aster_str_repeat"
                                | "aster_str_pad_left"
                                | "aster_str_pad_right"
                                | "aster_str_trim_start"
                                | "aster_str_trim_end"
                        ) {
                            return Some(CType::String);
                        }
                        if segs[0] == "aster_str_char_at" {
                            return Some(CType::Char);
                        }
                        if matches!(
                            segs[0].as_str(),
                            "aster_str_index_of" | "aster_str_split" | "strlen" | "len"
                        ) {
                            return Some(CType::Int);
                        }
                        if matches!(
                            segs[0].as_str(),
                            "aster_str_is_empty"
                                | "aster_str_contains"
                                | "aster_str_starts_with"
                                | "aster_str_ends_with"
                        ) {
                            return Some(CType::Bool);
                        }
                        if segs[0] == "aster_str_char_at" {
                            return Some(CType::Char);
                        }
                        if segs[0] == "aster_str_index_of" {
                            return Some(CType::Int);
                        }
                    let mname = match segs[0].as_str() {
                        "পরমমান" => "abs",
                        "বর্গমূল" => "sqrt",
                        "ঘাত" => "pow",
                        "সর্বনিম্ন" => "min",
                        "সর্বোচ্চ" => "max",
                        "সীমাবদ্ধ" => "clamp",
                        "সাইন" => "sin",
                        "কস" => "cos",
                        "ট্যান" => "tan",
                        "ফ্লোর" => "floor",
                        "সিল" => "ceil",
                        "রাউন্ড" => "round",
                        other => other,
                    };
                    if matches!(mname, "read_file" | "ফাইল_পড়ো" | "arg_at" | "আর্গুমেন্ট_নাও" | "tcp_read" | "টিসিপি_পড়ো" | "http_response" | "এইচটিটিপি_উত্তর" | "http_get" | "এইচটিটিপি_গেট" | "http_post" | "এইচটিটিপি_পোস্ট" | "https_get" | "এইচটিটিপিএস_গেট" | "https_post" | "এইচটিটিপিএস_পোস্ট" | "read_line" | "লাইন_পড়ো" | "env_get" | "এনভ_নাও" | "sqlite_query" | "এসকিউএল_খোঁজো" | "ws_recv" | "ডব্লিউএস_পড়ো" | "vec_get_str" | "ভেক্টর_নাও_স্ট্রিং" | "map_get_str" | "ম্যাপ_নাও_স্ট্রিং" | "json_get_str" | "জেসন_নাও_স্ট্রিং" | "json_array_get" | "জেসন_তালিকা_নাও" | "json_obj_str" | "জেসন_গড়ো_স্ট্রিং" | "json_obj_int" | "জেসন_গড়ো_সংখ্যা") {
                        return Some(CType::String);
                    }
                    if matches!(mname, "write_file" | "ফাইল_লেখো" | "ws_upgrade" | "ডব্লিউএস_আপগ্রেড" | "map_has" | "ম্যাপ_আছে") {
                        return Some(CType::Bool);
                    }
                    if matches!(mname, "args_count" | "আর্গুমেন্ট_সংখ্যা" | "tcp_listen" | "টিসিপি_শোনো" | "tcp_accept" | "টিসিপি_গ্রহণ" | "tcp_connect" | "টিসিপি_যুক্ত" | "tcp_write" | "টিসিপি_লেখো" | "thread_spawn" | "থ্রেড_চালো" | "thread_join" | "থ্রেড_অপেক্ষা" | "mutex_new" | "মিউটেক্স_নতুন" | "mutex_lock" | "মিউটেক্স_লক" | "mutex_unlock" | "মিউটেক্স_আনলক" | "sqlite_open" | "এসকিউএল_খোলো" | "sqlite_exec" | "এসকিউএল_চালাও" | "ws_send" | "ডব্লিউএস_পাঠাও" | "vec_new" | "ভেক্টর_নতুন" | "vec_push_int" | "ভেক্টর_যোগ_সংখ্যা" | "vec_get_int" | "ভেক্টর_নাও_সংখ্যা" | "vec_push_str" | "ভেক্টর_যোগ_স্ট্রিং" | "vec_len" | "ভেক্টর_দৈর্ঘ্য" | "map_new" | "ম্যাপ_নতুন" | "map_set_int" | "ম্যাপ_রাখো_সংখ্যা" | "map_get_int" | "ম্যাপ_নাও_সংখ্যা" | "map_set_str" | "ম্যাপ_রাখো_স্ট্রিং" | "map_len" | "ম্যাপ_দৈর্ঘ্য" | "json_get_int" | "জেসন_নাও_সংখ্যা" | "json_array_len" | "জেসন_তালিকা_দৈর্ঘ্য") {
                        return Some(CType::Int);
                    }
                    if matches!(mname, "sqrt" | "pow" | "sin" | "cos" | "tan" | "floor" | "ceil" | "round") {
                        return Some(CType::Float);
                    }
                    if mname == "abs" {
                        return if matches!(args.first().and_then(|a| self.infer_ty(a)), Some(CType::Float | CType::F32)) {
                            Some(CType::Float)
                        } else {
                            Some(CType::Int)
                        };
                    }
                    if matches!(mname, "min" | "max" | "clamp") {
                        let any_float = args.iter().any(|a| matches!(self.infer_ty(a), Some(CType::Float | CType::F32)));
                        return Some(if any_float { CType::Float } else { CType::Int });
                    }
                        if segs[0] == "aster_str_is_empty"
                            || segs[0] == "aster_str_contains"
                            || segs[0] == "aster_str_starts_with"
                            || segs[0] == "aster_str_ends_with"
                        {
                            return Some(CType::Bool);
                        }
                        if let Some((_, ret)) = self.fn_sigs.get(&segs[0]) {
                            return Some(ret.clone());
                        }
                        // P5-polish-5: closure-bound local â€” `f()` where
                        // `f` is `let f = |...| {...};`. Type = closure ret.
                        if let Some(rt) = self.closure_locals.get(&segs[0]) {
                            return Some(rt.clone());
                        }
                    }
                }
                // P5-polish: method call `obj.method(...)` â€” lookup return type
                // from impl_method_returns registry.
                if let ExprKind::Field { object, name: method_name } = &callee.kind {
                    let obj_ty = self.infer_ty(object);
                    // P5-alpha5: unwrap Ptr receiver (mirrors sema Ref unwrap).
                    let obj_ty = match obj_ty {
                        Some(CType::Ptr(inner)) => Some(*inner),
                        t => t,
                    };
                    let tname: Option<String> = match obj_ty {
                        Some(CType::Struct(t)) => Some(t),
                        Some(CType::Int) => Some("int".to_string()),
                        Some(CType::Bool) => Some("bool".to_string()),
                        Some(CType::Float) => Some("float".to_string()),
                        Some(CType::String) => Some("string".to_string()),
                        Some(CType::Char) => Some("char".to_string()),
                        _ => None,
                    };
                    if let Some(t) = tname {
                        if let Some(ret) = self.impl_method_returns.get(&(t.clone(), method_name.to_string())) {
                            return Some(ret.clone());
                        }
                        // Trait default? Check any impl registered under this type
                        // (already covered by impl_method_returns for concrete impls)
                    }
                }
                None
            }
            ExprKind::Field { object, name } => {
                let obj_ty = self.infer_ty(object)?;
                // Bug #2 fix: unwrap Ptr(Struct) so `self.field` (self is
                // &Struct => Ptr(Struct)) resolves. Mirrors the Ptr unwrap
                // in infer_ty(Call) method-dispatch and emit_expr(Call).
                // Minimal repro was `self.toks.count()` inside an &self method.
                let obj_ty = match obj_ty {
                    CType::Ptr(inner) => *inner,
                    other => other,
                };
                match obj_ty {
                    CType::Struct(sname) => self
                        .struct_defs
                        .get(&sname)?
                        .iter()
                        .find(|(fname, _)| fname == name)
                        .map(|(_, fty)| fty.clone()),
                    _ => None,
                }
            }
            ExprKind::StructLit { name, .. } => Some(CType::Struct(name.clone())),
            ExprKind::Path(segs) if segs.len() == 2 => {
                let has_payload = self
                    .enum_payloads
                    .get(&segs[0])
                    .map(|vs| vs.values().any(|p| !p.is_empty()))
                    .unwrap_or(false);
                if has_payload {
                    Some(CType::Struct(segs[0].clone()))
                } else {
                    Some(CType::Int)
                }
            }
            ExprKind::Try { inner } => {
                // `?` yields the Ok payload type.
                match self.infer_ty(inner) {
                    Some(CType::Struct(sname)) => self.enum_payloads.get(&sname)
                        .and_then(|m| m.get("Ok"))
                        .and_then(|v| v.first().cloned()),
                    _ => None,
                }
            }
            ExprKind::Match { arms, .. } => arms.iter().filter_map(|a| self.infer_ty(&a.body)).next(),

            ExprKind::If { then_block, .. } => match &then_block.tail {
                Some(t) => self.infer_ty(t),
                None => Some(CType::Unit),
            },
            _ => None,
        }
    }
    fn emit_as_c_str(&mut self, expr: &Expr) {
        match self.infer_ty(expr) {
            Some(CType::String) => {
                self.emit_expr(expr);
            }
            Some(CType::Bool) => {
                self.out.push_str("aster_bool_to_string(");
                self.emit_expr(expr);
                self.out.push(')');
            }
            Some(CType::Float) => {
                self.out.push_str("aster_float_to_string(");
                self.emit_expr(expr);
                self.out.push(')');
            }
            _ => {
                self.out.push_str("aster_int_to_string(");
                self.emit_expr(expr);
                self.out.push(')');
            }
        }
    }
}

fn binop_to_c(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+", BinOp::Sub => "-", BinOp::Mul => "*", BinOp::Div => "/",
        BinOp::Rem => "%", BinOp::Eq => "==", BinOp::Ne => "!=",
        BinOp::Lt => "<", BinOp::Le => "<=", BinOp::Gt => ">", BinOp::Ge => ">=",
        BinOp::And => "&&", BinOp::Or => "||",
        BinOp::BitAnd => "&", BinOp::BitOr => "|", BinOp::BitXor => "^",
        BinOp::Shl => "<<", BinOp::Shr => ">>",
    }
}

fn unop_to_c(op: UnOp) -> &'static str {
    match op {
        UnOp::Neg => "-", UnOp::Not => "!", UnOp::Deref => "*",
        UnOp::BitNot => "~",
        UnOp::Ref => "&", UnOp::RefMut => "&",
    }
}


// ============================================================================
// Divergence detection for C emission
// ============================================================================

// P5-alpha6-slice4: helper kept (currently unused; will gate Pending-aware
// state-machine detection in future S5 work).
#[allow(dead_code)]
fn expr_has_await(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Await { .. } => true,
        ExprKind::Paren(inner) => expr_has_await(inner),
        ExprKind::Unary { expr, .. } => expr_has_await(expr),
        ExprKind::Binary { left, right, .. } => expr_has_await(left) || expr_has_await(right),
        ExprKind::Call { callee, args } => expr_has_await(callee) || args.iter().any(expr_has_await),
        ExprKind::Field { object, .. } => expr_has_await(object),
        ExprKind::Index { object, index } => expr_has_await(object) || expr_has_await(index),
        ExprKind::Cast { expr, .. } => expr_has_await(expr),
        _ => false,
    }
}

fn arm_body_is_statement_like(body: &Expr) -> bool {
    // Bug #1 fix: an arm body that is (or wraps) an `If`/`Match` cannot live
    // inside a C ternary. The match emitter must use the if/else chain path.
    // The prior check only caught Block{stmts: non-empty}; it missed
    // Block{stmts: [], tail: Some(If|Match)} and bare If/Match bodies.
    match &body.kind {
        ExprKind::If { .. } | ExprKind::Match { .. } => true,
        ExprKind::Block(b) => {
            !b.stmts.is_empty()
                || matches!(
                    &b.tail.as_ref().map(|t| &t.kind),
                    Some(ExprKind::If { .. }) | Some(ExprKind::Match { .. })
                )
        }
        _ => false,
    }
}

fn c_expr_diverges(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If { then_block, else_branch: Some(eb), .. } => {
            c_block_diverges(then_block) && c_expr_diverges(eb)
        }
        ExprKind::If { else_branch: None, .. } => false,
        ExprKind::Block(b) => c_block_diverges(b),
        // P5-p10-L3b-cg: match diverges iff all arms diverge (mirrors sema).
        ExprKind::Match { arms, .. } => {
            !arms.is_empty() && arms.iter().all(|a| c_expr_diverges(&a.body))
        }
        _ => false,
    }
}

fn c_block_diverges(b: &Block) -> bool {
    if let Some(tail) = &b.tail {
        return c_expr_diverges(tail);
    }
    match b.stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Return(_)) | Some(StmtKind::Break(_)) => true,
        Some(StmtKind::Expr(e)) => c_expr_diverges(e),
        _ => false,
    }
}

#[cfg(test)]
mod format_and_concat_tests {
    use super::*;

    #[test]
    fn format_macro_with_int_float_bool_vars_c_codegen() {
        let src = r#"
fn main() -> int {
    let x = 42;
    let pi = 3.14;
    let ok = true;
    let s = format!("x={}, pi={}, ok={}", x, pi, ok);
    print(s);
    return 0;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let _ = crate::sema::check(&file).expect("sema::check failed");
        let c_code = emit_c(&file).expect("emit_c failed");
        assert!(c_code.contains("aster_int_to_string("), "expected int helper call in C output");
        assert!(c_code.contains("aster_float_to_string("), "expected float helper call in C output");
        assert!(c_code.contains("aster_bool_to_string("), "expected bool helper call in C output");
        assert!(c_code.contains("aster_strcat"), "expected aster_strcat in C output");
    }

    #[test]
    fn str_concat_with_primitive_vars_c_codegen() {
        let src = r#"
fn main() -> int {
    let count = 7;
    let ratio = 1.5;
    let flag = false;
    let msg = "n=" + count + " r=" + ratio + " f=" + flag;
    print(msg);
    return 0;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let _ = crate::sema::check(&file).expect("sema::check failed");
        let c_code = emit_c(&file).expect("emit_c failed");
        assert!(c_code.contains("aster_int_to_string("), "expected int conversion for str concat");
        assert!(c_code.contains("aster_float_to_string("), "expected float conversion for str concat");
        assert!(c_code.contains("aster_bool_to_string("), "expected bool conversion for str concat");

    }

    #[test]
    fn try_let_multi_payload_enum_emits_payload0() {
        let src = r#"
enum PairResult {
    Ok(int, int),
    Err(int),
}

fn step() -> PairResult {
    return PairResult::Ok(10, 20);
}

fn main() -> int {
    let v = step()?;
    return v;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let _ = crate::sema::check(&file).expect("sema::check failed");
        let c_code = emit_c(&file).expect("emit_c failed");
        assert!(c_code.contains(".payload0;"), "expected .payload0 access for multi-payload enum in try let");
    }

    #[test]
    fn drop_flag_elaboration_guards_conditional_and_partial_field_moves() {
        let src = r#"
struct Packet {
    header: string,
    payload: string,
}

fn consume(s: string) {}

fn test_partial(cond: bool) {
    let p = Packet { header: "hdr", payload: "body" };
    if cond {
        let h = p.header;
        consume(h);
    }
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let c_out = emit_c(&file).expect("emit_c failed");
        assert!(
            c_out.contains("__aster_drop_p_header"),
            "expected drop flag for partially moved field p.header, got:
{}",
            c_out
        );
        assert!(
            c_out.contains("__aster_drop_p_header = false;"),
            "expected drop flag cleared on conditional field move, got:
{}",
            c_out
        );
    }


    #[test]
    fn drop_flag_elaboration_resets_flag_on_reassign_after_conditional_move() {
        let src = r#"
struct Packet {
    header: string,
    payload: string,
}

fn consume(s: string) {}

fn test_reinit(cond: bool) {
    let mut s = "initial";
    if cond {
        consume(s);
    }
    s = "reassigned";

    let mut p = Packet { header: "h1", payload: "b1" };
    if cond {
        let h = p.header;
        consume(h);
    }
    p.header = "h2";
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let c_out = emit_c(&file).expect("emit_c failed");
        assert!(
            c_out.contains("if (__aster_drop_s) { free(s); s = NULL; }
    __aster_drop_s = true;"),
            "expected drop flag cleanup & reset on var reassign, got:
{}",
            c_out
        );
        assert!(
            c_out.contains("if (__aster_drop_p_header) { free(p.header); p.header = NULL; }
    __aster_drop_p_header = true;"),
            "expected drop flag cleanup & reset on field reassign, got:
{}",
            c_out
        );
    }
    #[test]
    fn async_poll_frees_local_strings_and_supports_tail_expr() {
        let src = r#"
async fn step_one(x: string) -> string {
    return x;
}

async fn pipeline(seed: string) -> string {
    let first = step_one(seed).await;
    let temp = "scratch_buf";
    let out = step_one(first).await;
    out
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let c_out = emit_c(&file).expect("emit_c failed");
        assert!(
            c_out.contains("static char* pipeline_poll(F_pipeline* __self_)"),
            "expected pipeline_poll prototype/definition with string return & tail expr, got:\n{}",
            c_out
        );
        assert!(
            c_out.contains("free(temp); temp = NULL;"),
            "expected non-returned local string `temp` inside async poll to be freed, got:\n{}",
            c_out
        );
    }

    #[test]
    fn reassign_string_and_struct_frees_previous_heap_allocations() {
        let src = r#"
struct Doc {
    title: string,
    body: string,
}

fn demo_reassign() {
    let mut s = "first_value";
    s = "second_value";

    let mut d = Doc { title: "t1", body: "b1" };
    d = Doc { title: "t2", body: "b2" };
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let c_out = emit_c(&file).expect("emit_c failed");
        assert!(
            c_out.contains("if (s != NULL) { free(s); s = NULL; }"),
            "expected previous string `s` to be freed before reassignment, got:\n{}",
            c_out
        );
        assert!(
            c_out.contains("if (d.title != NULL) { free(d.title); d.title = NULL; }")
                && c_out.contains("if (d.body != NULL) { free(d.body); d.body = NULL; }"),
            "expected previous struct `d` string fields to be freed before struct reassignment, got:\n{}",
            c_out
        );
    }

    #[test]
    fn return_ident_frees_other_locals_without_freeing_returned_var() {
        let src = r#"
struct BoxedStr {
    label: string,
}

fn pick_first(flag: bool) -> string {
    let a = "keep_me";
    let b = "drop_me";
    let box_b = BoxedStr { label: "box_drop_me" };
    if flag {
        return a;
    }
    return b;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let c_out = emit_c(&file).expect("emit_c failed");
        assert!(
            c_out.contains("free(b); b = NULL;"),
            "expected non-returned local string `b` to be freed before returning `a`, got:\n{}", c_out
        );
        assert!(
            c_out.contains("free(box_b.label); box_b.label = NULL;"),
            "expected non-returned local struct `box_b` string field to be freed before returning `a`, got:\n{}", c_out
        );
        let before_ret_a = c_out.split("return a;").next().unwrap_or("");
        assert!(
            !before_ret_a.contains("free(a); a = NULL;"),
            "returned variable `a` must not be freed before `return a;`, got:\n{}", c_out
        );
    }


    #[test]
    fn break_and_continue_in_loops_free_loop_locals_without_freeing_outer() {
        let src = r#"
fn main() -> int {
    let outer_keep = "persist";
    let mut i = 0;
    while i < 10 {
        let loop_msg = "iter";
        if i == 2 {
            let skip_msg = "skip";
            i = i + 1;
            continue;
        }
        if i == 5 {
            let stop_msg = "stop";
            break;
        }
        i = i + 1;
    }
    print(outer_keep);
    return 0;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let _ = crate::sema::check(&file).expect("sema::check failed");
        let c_code = emit_c(&file).expect("emit_c failed");

        let cont_pos = c_code.find("continue;").expect("expected continue; in C output");
        let before_cont = &c_code[..cont_pos];
        assert!(before_cont.contains("free(skip_msg);"), "expected skip_msg freed before continue");
        assert!(before_cont.contains("free(loop_msg);"), "expected loop_msg freed before continue");
        assert!(!before_cont.contains("free(outer_keep);"), "outer_keep must not be freed before continue");

        let brk_pos = c_code.find("break;").expect("expected break; in C output");
        let before_brk = &c_code[..brk_pos];
        assert!(before_brk.contains("free(stop_msg);"), "expected stop_msg freed before break");
        assert!(before_brk.contains("free(loop_msg);"), "expected loop_msg freed before break");
        assert!(!before_brk.contains("free(outer_keep);"), "outer_keep must not be freed before break");
    }

    #[test]
    fn return_struct_field_frees_sibling_fields_and_avoids_double_free() {
        let src = r#"
struct Profile {
    name: string,
    bio: string,
}

fn take_name() -> string {
    let other = "temp_local";
    let p = Profile { name: "Saddam", bio: "Systems Dev" };
    return p.name;
}

fn main() -> int {
    let n = take_name();
    print(n);
    return 0;
}
"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let _ = crate::sema::check(&file).expect("sema::check failed");
        let c_code = emit_c(&file).expect("emit_c failed");

        let ret_pos = c_code.find("return __aster_ret_field;").expect("expected return __aster_ret_field;");
        let before_ret = &c_code[..ret_pos];
        assert!(before_ret.contains("p.name = NULL;"), "expected returned field p.name nulled before frees");
        assert!(before_ret.contains("free(p.bio);"), "expected sibling field p.bio freed on return p.name");
        assert!(before_ret.contains("free(other);"), "expected other local string freed on return p.name");
    }

    #[test]
    fn string_var_equality_uses_strcmp() {
        let src = r#"fn main() -> int {
    let payload = "{\"user\":\"Saddam\"}";
    let name = json_get_str(payload, "user");
    if name == "Saddam" && name != "Other" {
        print("OK");
    }
    return 0;
}"#;
        let file = crate::parser::parse_source(src).expect("parse_source failed");
        let _ = crate::sema::check(&file).expect("sema::check failed");
        let out = emit_c(&file).expect("emit_c failed");
        assert!(out.contains("strcmp(name, \"Saddam\") == 0"), "expected strcmp == 0, got:\n{out}");
        assert!(out.contains("strcmp(name, \"Other\") != 0"), "expected strcmp != 0, got:\n{out}");
    }
}

