#include <stdint.h>
#include <stdlib.h>

#if defined(__has_include)
  #if __has_include(<onnxruntime_c_api.h>)
    #define HAS_ORT_SDK 1
    #if defined(_WIN32)
      #include <windows.h>
    #endif
    #include <onnxruntime_c_api.h>
  #else
    #define HAS_ORT_SDK 0
  #endif
#else
  #define HAS_ORT_SDK 0
#endif

void aster_ort_destroy_session(int64_t handle);

#if HAS_ORT_SDK
typedef struct {
    const OrtApi* api;
    OrtEnv* env;
    OrtSessionOptions* opts;
    OrtSession* session;
    OrtMemoryInfo* mem_info;
} OrtCtx;

int64_t aster_ort_create_session(const char* model_path, int64_t intra_threads) {
    const OrtApiBase* base = OrtGetApiBase();
    if (!base) return 0;
    const OrtApi* api = base->GetApi(ORT_API_VERSION);
    if (!api) return 0;

    OrtCtx* ctx = (OrtCtx*)calloc(1, sizeof(OrtCtx));
    if (!ctx) return 0;
    ctx->api = api;

    OrtStatus* st = api->CreateEnv(ORT_LOGGING_LEVEL_WARNING, "NeuroAsterORT", &ctx->env);
    if (st != NULL) { api->ReleaseStatus(st); free(ctx); return 0; }

    st = api->CreateSessionOptions(&ctx->opts);
    if (st != NULL) { api->ReleaseStatus(st); aster_ort_destroy_session((int64_t)(uintptr_t)ctx); return 0; }

    if (intra_threads > 0) {
        st = api->SetIntraOpNumThreads(ctx->opts, (int)intra_threads);
        if (st != NULL) { api->ReleaseStatus(st); }
    }
    st = api->SetSessionGraphOptimizationLevel(ctx->opts, ORT_ENABLE_BASIC);
    if (st != NULL) { api->ReleaseStatus(st); }

#if defined(_WIN32)
    int wlen = MultiByteToWideChar(CP_UTF8, 0, model_path, -1, NULL, 0);
    wchar_t* wpath = (wchar_t*)malloc((size_t)wlen * sizeof(wchar_t));
    MultiByteToWideChar(CP_UTF8, 0, model_path, -1, wpath, wlen);
    st = api->CreateSession(ctx->env, wpath, ctx->opts, &ctx->session);
    free(wpath);
#else
    st = api->CreateSession(ctx->env, model_path, ctx->opts, &ctx->session);
#endif
    if (st != NULL) { api->ReleaseStatus(st); aster_ort_destroy_session((int64_t)(uintptr_t)ctx); return 0; }

    st = api->CreateCpuMemoryInfo(OrtArenaAllocator, OrtMemTypeDefault, &ctx->mem_info);
    if (st != NULL) { api->ReleaseStatus(st); aster_ort_destroy_session((int64_t)(uintptr_t)ctx); return 0; }

    return (int64_t)(uintptr_t)ctx;
}

int64_t aster_ort_run_f32(
    int64_t handle,
    const char* input_name,
    float* input_data,
    const int64_t* input_shape,
    int64_t input_ndim,
    int64_t input_elem_count,
    const char* output_name,
    float* output_data,
    int64_t output_elem_count
) {
    OrtCtx* ctx = (OrtCtx*)(uintptr_t)handle;
    if (!ctx || !ctx->api || !ctx->session) return -1;

    OrtValue* in_tensor = NULL;
    OrtStatus* st = ctx->api->CreateTensorWithDataAsOrtValue(
        ctx->mem_info,
        (void*)input_data,
        (size_t)(input_elem_count * (int64_t)sizeof(float)),
        input_shape,
        (size_t)input_ndim,
        ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
        &in_tensor
    );
    if (st != NULL || !in_tensor) {
        if (st) ctx->api->ReleaseStatus(st);
        return -2;
    }

    OrtValue* out_tensor = NULL;
    const char* in_names[1] = { input_name };
    const char* out_names[1] = { output_name };
    const OrtValue* inputs[1] = { in_tensor };
    OrtValue* outputs[1] = { NULL };

    st = ctx->api->Run(ctx->session, NULL, in_names, inputs, 1, out_names, 1, outputs);
    ctx->api->ReleaseValue(in_tensor);
    if (st != NULL) {
        ctx->api->ReleaseStatus(st);
        if (outputs[0]) ctx->api->ReleaseValue(outputs[0]);
        return -3;
    }

    out_tensor = outputs[0];
    float* ort_out_ptr = NULL;
    st = ctx->api->GetTensorMutableData(out_tensor, (void**)&ort_out_ptr);
    if (st != NULL || !ort_out_ptr) {
        if (st) ctx->api->ReleaseStatus(st);
        if (out_tensor) ctx->api->ReleaseValue(out_tensor);
        return -4;
    }

    for (int64_t i = 0; i < output_elem_count; i++) {
        output_data[i] = ort_out_ptr[i];
    }

    ctx->api->ReleaseValue(out_tensor);
    return 0;
}

void aster_ort_destroy_session(int64_t handle) {
    OrtCtx* ctx = (OrtCtx*)(uintptr_t)handle;
    if (!ctx) return;
    if (ctx->api) {
        if (ctx->mem_info) ctx->api->ReleaseMemoryInfo(ctx->mem_info);
        if (ctx->session) ctx->api->ReleaseSession(ctx->session);
        if (ctx->opts) ctx->api->ReleaseSessionOptions(ctx->opts);
        if (ctx->env) ctx->api->ReleaseEnv(ctx->env);
    }
    free(ctx);
}

#else
int64_t aster_ort_create_session(const char* model_path, int64_t intra_threads) {
    (void)model_path;
    (void)intra_threads;
    return 0;
}

int64_t aster_ort_run_f32(
    int64_t handle,
    const char* input_name,
    float* input_data,
    const int64_t* input_shape,
    int64_t input_ndim,
    int64_t input_elem_count,
    const char* output_name,
    float* output_data,
    int64_t output_elem_count
) {
    (void)handle;
    (void)input_name;
    (void)input_data;
    (void)input_shape;
    (void)input_ndim;
    (void)input_elem_count;
    (void)output_name;
    (void)output_data;
    (void)output_elem_count;
    return -100;
}

void aster_ort_destroy_session(int64_t handle) {
    (void)handle;
}
#endif

void aster_vec_free_f64(double* ptr) {
    free(ptr);
}