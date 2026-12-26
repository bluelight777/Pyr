// What runs a plugin made in the Studio: a small JavaScript engine (QuickJS) built to WebAssembly, which asks for nothing from
// outside. Pyr talks to it as to any add-on: `pyr_alloc`, `pyr_free` and `pyr_call`, JSON in and JSON out. All it says and
// does is in prelude.js; this only gets the words in and out.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "quickjs.h"

extern const char prelude_js[];
extern const unsigned prelude_js_len;

static JSRuntime *rt;
static JSContext *ctx;
static JSValue call;

// The time, as the last call said it (nanoseconds since 1970): there's no clock in here.
int64_t runner_now;
// And how far ahead of UTC the PC is, from when on (nothing.c).
#define ZONES 8
int64_t runner_zones[ZONES][2];
int32_t runner_zones_n;

#define OUT(name) __attribute__((export_name(name)))

OUT("pyr_alloc") void *runner_alloc(int32_t len) { return malloc(len > 0 ? len : 1); }
OUT("pyr_free") void runner_free(void *p, int32_t len) { (void)len; free(p); }

static uint64_t answer(const char *s, size_t n) {
    char *out = malloc(n ? n : 1);
    if (!out) __builtin_trap();
    memcpy(out, s, n);
    return ((uint64_t)(uintptr_t)out << 32) | (uint32_t)n;
}

// {"error": "..."}: what went wrong, in the engine's words.
static uint64_t failed(const char *why) {
    size_t n = strlen(why), at = 0;
    if (n > 600) n = 600;
    char *b = malloc(n * 6 + 16);
    if (!b) __builtin_trap();
    memcpy(b, "{\"error\":\"", 10); at = 10;
    for (size_t i = 0; i < n; i++) {
        unsigned char c = why[i];
        if (c == '"' || c == '\\') { b[at++] = '\\'; b[at++] = c; }
        else if (c == '\n') { b[at++] = '\\'; b[at++] = 'n'; }
        else if (c < 32) b[at++] = ' ';
        else b[at++] = c;
    }
    memcpy(b + at, "\"}", 2); at += 2;
    uint64_t r = answer(b, at);
    free(b);
    return r;
}

static uint64_t exception(void) {
    JSValue e = JS_GetException(ctx);
    const char *s = JS_ToCString(ctx, e);
    uint64_t r = failed(s ? s : "something went wrong");
    if (s) JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, e);
    return r;
}

static JSValue set_now(JSContext *c, JSValueConst self, int argc, JSValueConst *argv) {
    double ms = 0;
    (void)self;
    if (argc > 0) JS_ToFloat64(c, &ms, argv[0]);
    runner_now = (int64_t)(ms * 1e6);
    if (argc > 1 && JS_IsArray(argv[1])) {
        int32_t n = 0;
        for (; n < ZONES; n++) {
            JSValue one = JS_GetPropertyUint32(c, argv[1], n);
            if (!JS_IsArray(one)) { JS_FreeValue(c, one); break; }
            for (int k = 0; k < 2; k++) {
                JSValue v = JS_GetPropertyUint32(c, one, k);
                double d = 0;
                JS_ToFloat64(c, &d, v);
                JS_FreeValue(c, v);
                runner_zones[n][k] = (int64_t)d;
            }
            JS_FreeValue(c, one);
        }
        runner_zones_n = n;
    }
    return JS_UNDEFINED;
}

// A piece of the plugin's own code, with its file's name (for what went wrong in it).
static JSValue run(JSContext *c, JSValueConst self, int argc, JSValueConst *argv) {
    size_t n = 0;
    (void)self;
    const char *code = argc > 0 ? JS_ToCStringLen(c, &n, argv[0]) : NULL;
    const char *name = argc > 1 ? JS_ToCString(c, argv[1]) : NULL;
    JSValue r = code && name ? JS_Eval(c, code, n, name, JS_EVAL_TYPE_GLOBAL | JS_EVAL_FLAG_STRICT) : JS_EXCEPTION;
    if (code) JS_FreeCString(c, code);
    if (name) JS_FreeCString(c, name);
    return r;
}

// (What the C library does before anything else.)
extern void _initialize(void);

OUT("pyr_call") uint64_t runner_call(char *in, int32_t len) {
    if (!rt) {
        _initialize();
        rt = JS_NewRuntime();
        if (!rt) return failed("there's no room to start in");
        JS_SetMemoryLimit(rt, 48u << 20);
        JS_SetMaxStackSize(rt, 400 << 10);
        ctx = JS_NewContext(rt);
        if (!ctx) return failed("there's no room to start in");
        // prelude.js is one function: given the two things only this can do, it gives back the one that answers.
        JSValue f = JS_Eval(ctx, prelude_js, prelude_js_len, "pyr", JS_EVAL_TYPE_GLOBAL);
        if (JS_IsException(f)) return exception();
        JSValue with[2] = { JS_NewCFunction(ctx, set_now, "now", 2), JS_NewCFunction(ctx, run, "run", 2) };
        call = JS_Call(ctx, f, JS_UNDEFINED, 2, with);
        JS_FreeValue(ctx, with[0]);
        JS_FreeValue(ctx, with[1]);
        JS_FreeValue(ctx, f);
        if (JS_IsException(call)) return exception();
    }
    JSValue arg = JS_NewStringLen(ctx, in, len);
    free(in);
    JSValue r = JS_Call(ctx, call, JS_UNDEFINED, 1, &arg);
    JS_FreeValue(ctx, arg);
    if (JS_IsException(r)) return exception();
    JSContext *c;
    while (JS_ExecutePendingJob(rt, &c) > 0) {}
    size_t n = 0;
    // (What it answers may be put together by something it waited for: it's a function then, asked once that's done.)
    if (JS_IsFunction(ctx, r)) {
        JSValue later = JS_Call(ctx, r, JS_UNDEFINED, 0, NULL);
        JS_FreeValue(ctx, r);
        if (JS_IsException(later)) return exception();
        r = later;
    }
    const char *s = JS_ToCStringLen(ctx, &n, r);
    uint64_t out = s ? answer(s, n) : failed("it gave no answer");
    if (s) JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, r);
    return out;
}
