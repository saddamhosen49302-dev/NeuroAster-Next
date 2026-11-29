#ifdef _WIN32
#include <windows.h>
#endif
#define ORT_API_MANUAL_INIT
#if defined(__GNUC__) && !defined(_MSC_VER)
#undef _Check_return_
#undef _In_reads_
#undef _In_reads_opt_
#undef _Inout_updates_
#undef _Out_writes_
#undef _Out_writes_opt_
#undef _Inout_updates_all_
#undef _Out_writes_bytes_all_
#undef _Out_writes_all_
#undef _Success_
#undef _Outptr_result_buffer_maybenull_
#endif
#include <onnxruntime_c_api.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct AsterOrtSession {
    const OrtApi* api;
    OrtEnv* env;
    OrtSessionOptions* opts;
    OrtSession* session;
    OrtMemoryInfo* mem_info;
} AsterOrtSession;

static void aster_ort_release_status(const OrtApi* api, OrtStatus* st) {
    if (api && st) {
        api->ReleaseStatus(st);
    }
}

long long aster_ort_create_session(const char* model_path, long long intra_threads) {
    if (!model_path) {
        return 0;
    }

    const OrtApiBase* api_base = OrtGetApiBase();
    if (!api_base) {
        return 0;
    }
    const OrtApi* api = api_base->GetApi(ORT_API_VERSION);
    if (!api) {
        return 0;
    }

    AsterOrtSession* s = (AsterOrtSession*)calloc(1, sizeof(AsterOrtSession));
    if (!s) {
        return 0;
    }
    s->api = api;

    OrtStatus* st = api->CreateEnv(ORT_LOGGING_LEVEL_WARNING, "NeuroAsterOrt", &s->env);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        free(s);
        return 0;
    }

    st = api->CreateSessionOptions(&s->opts);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        api->ReleaseEnv(s->env);
        free(s);
        return 0;
    }

    int threads = (intra_threads > 0) ? (int)intra_threads : 1;
    st = api->SetIntraOpNumThreads(s->opts, threads);
    if (st != NULL) {
        aster_ort_release_status(api, st);
    }

    st = api->SetSessionGraphOptimizationLevel(s->opts, ORT_ENABLE_BASIC);
    if (st != NULL) {
        aster_ort_release_status(api, st);
    }

#ifdef _WIN32
    size_t wide_len = MultiByteToWideChar(CP_UTF8, 0, model_path, -1, NULL, 0);
    if (wide_len == 0) {
        api->ReleaseSessionOptions(s->opts);
        api->ReleaseEnv(s->env);
        free(s);
        return 0;
    }
    wchar_t* wpath = (wchar_t*)malloc(wide_len * sizeof(wchar_t));
    if (!wpath) {
        api->ReleaseSessionOptions(s->opts);
        api->ReleaseEnv(s->env);
        free(s);
        return 0;
    }
    MultiByteToWideChar(CP_UTF8, 0, model_path, -1, wpath, (int)wide_len);
    st = api->CreateSession(s->env, wpath, s->opts, &s->session);
    free(wpath);
#else
    st = api->CreateSession(s->env, model_path, s->opts, &s->session);
#endif

    if (st != NULL) {
        aster_ort_release_status(api, st);
        api->ReleaseSessionOptions(s->opts);
        api->ReleaseEnv(s->env);
        free(s);
        return 0;
    }

    st = api->CreateCpuMemoryInfo(OrtArenaAllocator, OrtMemTypeDefault, &s->mem_info);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        api->ReleaseSession(s->session);
        api->ReleaseSessionOptions(s->opts);
        api->ReleaseEnv(s->env);
        free(s);
        return 0;
    }

    return (long long)(uintptr_t)s;
}

int aster_ort_run_f32(
    long long handle,
    const char* input_name,
    const double* input_data,
    const long long* input_shape,
    long long input_ndim,
    long long input_elem_count,
    const char* output_name,
    double* output_data,
    long long output_elem_count
) {
    AsterOrtSession* s = (AsterOrtSession*)(uintptr_t)handle;
    if (!s || !s->session || !input_name || !input_data || !input_shape || !output_name || !output_data) {
        return -1;
    }
    if (input_ndim <= 0 || input_elem_count <= 0 || output_elem_count <= 0) {
        return -1;
    }

    float* in_f32 = (float*)malloc((size_t)input_elem_count * sizeof(float));
    if (!in_f32) {
        return -5;
    }
    for (long long i = 0; i < input_elem_count; i++) {
        in_f32[i] = (float)input_data[i];
    }

    const OrtApi* api = s->api;
    OrtValue* in_tensor = NULL;
    OrtStatus* st = api->CreateTensorWithDataAsOrtValue(
        s->mem_info,
        (void*)in_f32,
        (size_t)input_elem_count * sizeof(float),
        input_shape,
        (size_t)input_ndim,
        ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
        &in_tensor
    );
    if (st != NULL) {
        aster_ort_release_status(api, st);
        free(in_f32);
        return -2;
    }

    OrtValue* out_tensor = NULL;
    const char* in_names[1] = { input_name };
    const OrtValue* in_vals[1] = { in_tensor };
    const char* out_names[1] = { output_name };
    OrtValue* out_vals[1] = { NULL };

    st = api->Run(s->session, NULL, in_names, in_vals, 1, out_names, 1, out_vals);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        api->ReleaseValue(in_tensor);
        free(in_f32);
        return -3;
    }
    out_tensor = out_vals[0];

    float* raw_out = NULL;
    st = api->GetTensorMutableData(out_tensor, (void**)&raw_out);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        api->ReleaseValue(out_tensor);
        api->ReleaseValue(in_tensor);
        free(in_f32);
        return -4;
    }

    for (long long j = 0; j < output_elem_count; j++) {
        output_data[j] = (double)raw_out[j];
    }

    api->ReleaseValue(out_tensor);
    api->ReleaseValue(in_tensor);
    free(in_f32);
    return 0;
}

void aster_ort_destroy_session(long long handle) {
    AsterOrtSession* s = (AsterOrtSession*)(uintptr_t)handle;
    if (!s) {
        return;
    }
    const OrtApi* api = s->api;
    if (api) {
        if (s->mem_info) {
            api->ReleaseMemoryInfo(s->mem_info);
        }
        if (s->session) {
            api->ReleaseSession(s->session);
        }
        if (s->opts) {
            api->ReleaseSessionOptions(s->opts);
        }
        if (s->env) {
            api->ReleaseEnv(s->env);
        }
    }
    free(s);
}

double* aster_vec_alloc_f64(long long cap, long long elem_size) {
    long long count = (cap > 0) ? cap : 1;
    size_t unit = (elem_size > 0) ? (size_t)elem_size : sizeof(double);
    size_t total_bytes = (size_t)count * (unit > sizeof(double) ? unit : sizeof(double));
    return (double*)calloc(1, total_bytes);
}

void aster_vec_free_f64(double* ptr) {
    free(ptr);
}



int aster_ort_run_multi_f32(
    long long handle,
    const char* input_name,
    const double* input_data,
    const long long* input_shape,
    long long input_ndim,
    long long input_elem_count,
    const char* out_name_0,
    double* out_data_0,
    long long out_count_0,
    const char* out_name_1,
    double* out_data_1,
    long long out_count_1
) {
    AsterOrtSession* s = (AsterOrtSession*)(uintptr_t)handle;
    if (!s || !s->session || !input_name || !input_data || !input_shape ||
        !out_name_0 || !out_data_0 || !out_name_1 || !out_data_1) {
        return -1;
    }
    if (input_ndim <= 0 || input_elem_count <= 0 || out_count_0 <= 0 || out_count_1 <= 0) {
        return -1;
    }

    float* in_f32 = (float*)malloc((size_t)input_elem_count * sizeof(float));
    if (!in_f32) {
        return -5;
    }
    for (long long i = 0; i < input_elem_count; i++) {
        in_f32[i] = (float)input_data[i];
    }

    const OrtApi* api = s->api;
    OrtValue* in_tensor = NULL;
    OrtStatus* st = api->CreateTensorWithDataAsOrtValue(
        s->mem_info,
        (void*)in_f32,
        (size_t)input_elem_count * sizeof(float),
        input_shape,
        (size_t)input_ndim,
        ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
        &in_tensor
    );
    if (st != NULL) {
        aster_ort_release_status(api, st);
        free(in_f32);
        return -2;
    }

    const char* in_names[1] = { input_name };
    const OrtValue* in_vals[1] = { in_tensor };
    const char* out_names[2] = { out_name_0, out_name_1 };
    OrtValue* out_vals[2] = { NULL, NULL };

    st = api->Run(s->session, NULL, in_names, in_vals, 1, out_names, 2, out_vals);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        api->ReleaseValue(in_tensor);
        free(in_f32);
        return -3;
    }

    float* raw_0 = NULL;
    float* raw_1 = NULL;
    st = api->GetTensorMutableData(out_vals[0], (void**)&raw_0);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        if (out_vals[0]) api->ReleaseValue(out_vals[0]);
        if (out_vals[1]) api->ReleaseValue(out_vals[1]);
        api->ReleaseValue(in_tensor);
        free(in_f32);
        return -4;
    }
    st = api->GetTensorMutableData(out_vals[1], (void**)&raw_1);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        if (out_vals[0]) api->ReleaseValue(out_vals[0]);
        if (out_vals[1]) api->ReleaseValue(out_vals[1]);
        api->ReleaseValue(in_tensor);
        free(in_f32);
        return -4;
    }

    for (long long j = 0; j < out_count_0; j++) {
        out_data_0[j] = (double)raw_0[j];
    }
    for (long long k = 0; k < out_count_1; k++) {
        out_data_1[k] = (double)raw_1[k];
    }

    if (out_vals[0]) api->ReleaseValue(out_vals[0]);
    if (out_vals[1]) api->ReleaseValue(out_vals[1]);
    api->ReleaseValue(in_tensor);
    free(in_f32);
    return 0;
}
