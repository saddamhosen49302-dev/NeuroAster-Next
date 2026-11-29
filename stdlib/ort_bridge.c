#include <stdio.h>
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

static void aster_ort_cleanup_many(
    const OrtApi* api,
    OrtValue** in_tensors,
    float** in_f32_bufs,
    size_t num_inputs,
    OrtValue** out_tensors,
    size_t num_outputs
) {
    if (out_tensors && api) {
        for (size_t j = 0; j < num_outputs; j++) {
            if (out_tensors[j]) {
                api->ReleaseValue(out_tensors[j]);
                out_tensors[j] = NULL;
            }
        }
    }
    if (in_tensors && api) {
        for (size_t i = 0; i < num_inputs; i++) {
            if (in_tensors[i]) {
                api->ReleaseValue(in_tensors[i]);
                in_tensors[i] = NULL;
            }
        }
    }
    if (in_f32_bufs) {
        for (size_t i = 0; i < num_inputs; i++) {
            free(in_f32_bufs[i]);
            in_f32_bufs[i] = NULL;
        }
    }
    free(out_tensors);
    free(in_tensors);
    free(in_f32_bufs);
}

int aster_ort_run_many_f32(
    long long handle,
    long long num_inputs,
    const char* const* input_names,
    const double* const* input_data_ptrs,
    const long long* input_shapes_flat,
    const long long* input_ndims,
    const long long* input_elem_counts,
    long long num_outputs,
    const char* const* output_names,
    double* const* output_data_ptrs,
    const long long* output_elem_counts
) {
    AsterOrtSession* s = (AsterOrtSession*)(uintptr_t)handle;
    if (!s || !s->session || num_inputs <= 0 || num_outputs <= 0) {
        return -1;
    }
    if (!input_names || !input_data_ptrs || !input_shapes_flat || !input_ndims || !input_elem_counts ||
        !output_names || !output_data_ptrs || !output_elem_counts) {
        return -1;
    }

    size_t n_in = (size_t)num_inputs;
    size_t n_out = (size_t)num_outputs;
    const OrtApi* api = s->api;

    float** in_f32_bufs = (float**)calloc(n_in, sizeof(float*));
    OrtValue** in_tensors = (OrtValue**)calloc(n_in, sizeof(OrtValue*));
    OrtValue** out_tensors = (OrtValue**)calloc(n_out, sizeof(OrtValue*));
    if (!in_f32_bufs || !in_tensors || !out_tensors) {
        aster_ort_cleanup_many(api, in_tensors, in_f32_bufs, n_in, out_tensors, n_out);
        return -5;
    }

    size_t shape_offset = 0;
    for (size_t i = 0; i < n_in; i++) {
        long long ndim = input_ndims[i];
        long long elem_cnt = input_elem_counts[i];
        const double* src_d = input_data_ptrs[i];
        if (!input_names[i] || !src_d || ndim <= 0 || elem_cnt <= 0) {
            aster_ort_cleanup_many(api, in_tensors, in_f32_bufs, n_in, out_tensors, n_out);
            return -1;
        }

        float* dst_f = (float*)malloc((size_t)elem_cnt * sizeof(float));
        if (!dst_f) {
            aster_ort_cleanup_many(api, in_tensors, in_f32_bufs, n_in, out_tensors, n_out);
            return -5;
        }
        in_f32_bufs[i] = dst_f;
        for (long long k = 0; k < elem_cnt; k++) {
            dst_f[k] = (float)src_d[k];
        }

        const int64_t* dims_ptr = (const int64_t*)(input_shapes_flat + shape_offset);
        shape_offset += (size_t)ndim;

        OrtStatus* st = api->CreateTensorWithDataAsOrtValue(
            s->mem_info,
            (void*)dst_f,
            (size_t)elem_cnt * sizeof(float),
            dims_ptr,
            (size_t)ndim,
            ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
            &in_tensors[i]
        );
        if (st != NULL) {
            aster_ort_release_status(api, st);
            aster_ort_cleanup_many(api, in_tensors, in_f32_bufs, n_in, out_tensors, n_out);
            return -2;
        }
    }

    for (size_t j = 0; j < n_out; j++) {
        if (!output_names[j] || !output_data_ptrs[j] || output_elem_counts[j] <= 0) {
            aster_ort_cleanup_many(api, in_tensors, in_f32_bufs, n_in, out_tensors, n_out);
            return -1;
        }
    }

    OrtStatus* st = api->Run(
        s->session,
        NULL,
        input_names,
        (const OrtValue* const*)in_tensors,
        n_in,
        output_names,
        n_out,
        out_tensors
    );
    if (st != NULL) {
        aster_ort_release_status(api, st);
        aster_ort_cleanup_many(api, in_tensors, in_f32_bufs, n_in, out_tensors, n_out);
        return -3;
    }

    for (size_t j = 0; j < n_out; j++) {
        float* raw_out = NULL;
        st = api->GetTensorMutableData(out_tensors[j], (void**)&raw_out);
        if (st != NULL || !raw_out) {
            if (st != NULL) aster_ort_release_status(api, st);
            aster_ort_cleanup_many(api, in_tensors, in_f32_bufs, n_in, out_tensors, n_out);
            return -4;
        }

        size_t copy_cnt = (size_t)output_elem_counts[j];
        OrtTensorTypeAndShapeInfo* info = NULL;
        if (api->GetTensorTypeAndShape(out_tensors[j], &info) == NULL && info) {
            size_t actual_cnt = 0;
            if (api->GetTensorShapeElementCount(info, &actual_cnt) == NULL && actual_cnt < copy_cnt) {
                copy_cnt = actual_cnt;
            }
            api->ReleaseTensorTypeAndShapeInfo(info);
        }

        double* dst_out = output_data_ptrs[j];
        for (size_t k = 0; k < copy_cnt; k++) {
            dst_out[k] = (double)raw_out[k];
        }
    }

    aster_ort_cleanup_many(api, in_tensors, in_f32_bufs, n_in, out_tensors, n_out);
    return 0;
}

static void aster_ort_release_tensor_arrays(
    const OrtApi* api,
    OrtValue** in_tensors,
    size_t num_inputs,
    OrtValue** out_tensors,
    size_t num_outputs
) {
    if (out_tensors && api) {
        for (size_t j = 0; j < num_outputs; j++) {
            if (out_tensors[j]) {
                api->ReleaseValue(out_tensors[j]);
                out_tensors[j] = NULL;
            }
        }
    }
    if (in_tensors && api) {
        for (size_t i = 0; i < num_inputs; i++) {
            if (in_tensors[i]) {
                api->ReleaseValue(in_tensors[i]);
                in_tensors[i] = NULL;
            }
        }
    }
    free(out_tensors);
    free(in_tensors);
}

int aster_ort_run_many_i64(
    long long handle,
    long long num_inputs,
    const char* const* input_names,
    const long long* const* input_data_ptrs,
    const long long* input_shapes_flat,
    const long long* input_ndims,
    const long long* input_elem_counts,
    long long num_outputs,
    const char* const* output_names,
    long long* const* output_data_ptrs,
    const long long* output_elem_counts
) {
    AsterOrtSession* s = (AsterOrtSession*)(uintptr_t)handle;
    if (!s || !s->session || num_inputs <= 0 || num_outputs <= 0) return -1;
    if (!input_names || !input_data_ptrs || !input_shapes_flat || !input_ndims || !input_elem_counts ||
        !output_names || !output_data_ptrs || !output_elem_counts) return -1;

    size_t n_in = (size_t)num_inputs;
    size_t n_out = (size_t)num_outputs;
    const OrtApi* api = s->api;

    OrtValue** in_tensors = (OrtValue**)calloc(n_in, sizeof(OrtValue*));
    OrtValue** out_tensors = (OrtValue**)calloc(n_out, sizeof(OrtValue*));
    if (!in_tensors || !out_tensors) {
        aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
        return -5;
    }

    size_t shape_offset = 0;
    for (size_t i = 0; i < n_in; i++) {
        long long ndim = input_ndims[i];
        long long elem_cnt = input_elem_counts[i];
        const long long* src_i64 = input_data_ptrs[i];
        if (!input_names[i] || !src_i64 || ndim <= 0 || elem_cnt <= 0) {
            aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
            return -1;
        }

        const int64_t* dims_ptr = (const int64_t*)(input_shapes_flat + shape_offset);
        shape_offset += (size_t)ndim;

        OrtStatus* st = api->CreateTensorWithDataAsOrtValue(
            s->mem_info,
            (void*)src_i64,
            (size_t)elem_cnt * sizeof(int64_t),
            dims_ptr,
            (size_t)ndim,
            ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64,
            &in_tensors[i]
        );
        if (st != NULL) {
            aster_ort_release_status(api, st);
            aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
            return -2;
        }
    }

    for (size_t j = 0; j < n_out; j++) {
        if (!output_names[j] || !output_data_ptrs[j] || output_elem_counts[j] <= 0) {
            aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
            return -1;
        }
    }

    OrtStatus* st = api->Run(
        s->session, NULL,
        input_names, (const OrtValue* const*)in_tensors, n_in,
        output_names, n_out, out_tensors
    );
    if (st != NULL) {
        aster_ort_release_status(api, st);
        aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
        return -3;
    }

    for (size_t j = 0; j < n_out; j++) {
        int64_t* raw_out = NULL;
        st = api->GetTensorMutableData(out_tensors[j], (void**)&raw_out);
        if (st != NULL || !raw_out) {
            if (st != NULL) aster_ort_release_status(api, st);
            aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
            return -4;
        }

        size_t copy_cnt = (size_t)output_elem_counts[j];
        OrtTensorTypeAndShapeInfo* info = NULL;
        if (api->GetTensorTypeAndShape(out_tensors[j], &info) == NULL && info) {
            size_t actual_cnt = 0;
            if (api->GetTensorShapeElementCount(info, &actual_cnt) == NULL && actual_cnt < copy_cnt) {
                copy_cnt = actual_cnt;
            }
            api->ReleaseTensorTypeAndShapeInfo(info);
        }

        memcpy(output_data_ptrs[j], raw_out, copy_cnt * sizeof(int64_t));
    }

    aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
    return 0;
}

int aster_ort_run_i64_to_f32(
    long long handle,
    long long num_inputs,
    const char* const* input_names,
    const long long* const* input_data_ptrs,
    const long long* input_shapes_flat,
    const long long* input_ndims,
    const long long* input_elem_counts,
    long long num_outputs,
    const char* const* output_names,
    double* const* output_data_ptrs,
    const long long* output_elem_counts
) {
    AsterOrtSession* s = (AsterOrtSession*)(uintptr_t)handle;
    if (!s || !s->session || num_inputs <= 0 || num_outputs <= 0) return -1;
    if (!input_names || !input_data_ptrs || !input_shapes_flat || !input_ndims || !input_elem_counts ||
        !output_names || !output_data_ptrs || !output_elem_counts) return -1;

    size_t n_in = (size_t)num_inputs;
    size_t n_out = (size_t)num_outputs;
    const OrtApi* api = s->api;

    OrtValue** in_tensors = (OrtValue**)calloc(n_in, sizeof(OrtValue*));
    OrtValue** out_tensors = (OrtValue**)calloc(n_out, sizeof(OrtValue*));
    if (!in_tensors || !out_tensors) {
        aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
        return -5;
    }

    size_t shape_offset = 0;
    for (size_t i = 0; i < n_in; i++) {
        long long ndim = input_ndims[i];
        long long elem_cnt = input_elem_counts[i];
        const long long* src_i64 = input_data_ptrs[i];
        if (!input_names[i] || !src_i64 || ndim <= 0 || elem_cnt <= 0) {
            aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
            return -1;
        }

        const int64_t* dims_ptr = (const int64_t*)(input_shapes_flat + shape_offset);
        shape_offset += (size_t)ndim;

        OrtStatus* st = api->CreateTensorWithDataAsOrtValue(
            s->mem_info,
            (void*)src_i64,
            (size_t)elem_cnt * sizeof(int64_t),
            dims_ptr,
            (size_t)ndim,
            ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64,
            &in_tensors[i]
        );
        if (st != NULL) {
            aster_ort_release_status(api, st);
            aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
            return -2;
        }
    }

    for (size_t j = 0; j < n_out; j++) {
        if (!output_names[j] || !output_data_ptrs[j] || output_elem_counts[j] <= 0) {
            aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
            return -1;
        }
    }

    OrtStatus* st = api->Run(
        s->session, NULL,
        input_names, (const OrtValue* const*)in_tensors, n_in,
        output_names, n_out, out_tensors
    );
    if (st != NULL) {
        aster_ort_release_status(api, st);
        aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
        return -3;
    }

    for (size_t j = 0; j < n_out; j++) {
        float* raw_out = NULL;
        st = api->GetTensorMutableData(out_tensors[j], (void**)&raw_out);
        if (st != NULL || !raw_out) {
            if (st != NULL) aster_ort_release_status(api, st);
            aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
            return -4;
        }

        size_t copy_cnt = (size_t)output_elem_counts[j];
        OrtTensorTypeAndShapeInfo* info = NULL;
        if (api->GetTensorTypeAndShape(out_tensors[j], &info) == NULL && info) {
            size_t actual_cnt = 0;
            if (api->GetTensorShapeElementCount(info, &actual_cnt) == NULL && actual_cnt < copy_cnt) {
                copy_cnt = actual_cnt;
            }
            api->ReleaseTensorTypeAndShapeInfo(info);
        }

        double* dst_out = output_data_ptrs[j];
        for (size_t k = 0; k < copy_cnt; k++) {
            dst_out[k] = (double)raw_out[k];
        }
    }

    aster_ort_release_tensor_arrays(api, in_tensors, n_in, out_tensors, n_out);
    return 0;
}


typedef struct {
    int64_t f32_in_count;
    const char* f32_in_names[16];
    const double* f32_in_ptrs[16];
    int64_t f32_in_shapes[128];
    int64_t f32_in_shape_cursor;
    int64_t f32_in_ndims[16];
    int64_t f32_in_counts[16];

    int64_t f32_out_count;
    const char* f32_out_names[16];
    double* f32_out_ptrs[16];
    int64_t f32_out_counts[16];

    int64_t i64_in_count;
    const char* i64_in_names[16];
    const int64_t* i64_in_ptrs[16];
    int64_t i64_in_shapes[128];
    int64_t i64_in_shape_cursor;
    int64_t i64_in_ndims[16];
    int64_t i64_in_counts[16];

    int64_t i64_out_count;
    const char* i64_out_names[16];
    int64_t* i64_out_ptrs[16];
    int64_t i64_out_counts[16];
} AsterOrtRunnerState;

int64_t aster_ort_runner_new(void) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)calloc(1, sizeof(AsterOrtRunnerState));
    return (int64_t)(uintptr_t)st;
}

void aster_ort_runner_reset(int64_t handle) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)handle;
    if (!st) return;
    st->f32_in_count = 0;
    st->f32_in_shape_cursor = 0;
    st->f32_out_count = 0;
    st->i64_in_count = 0;
    st->i64_in_shape_cursor = 0;
    st->i64_out_count = 0;
}

void aster_ort_runner_add_in_f32(
    int64_t handle, const char* name, const double* ptr,
    int64_t ndim, int64_t d0, int64_t d1, int64_t d2, int64_t d3, int64_t elem_count
) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)handle;
    if (!st || st->f32_in_count >= 16) return;
    int64_t i = st->f32_in_count;
    st->f32_in_names[i] = name;
    st->f32_in_ptrs[i] = ptr;
    st->f32_in_ndims[i] = ndim;
    st->f32_in_counts[i] = elem_count;
    int64_t dims[4] = { d0, d1, d2, d3 };
    for (int64_t d = 0; d < ndim && d < 4; ++d) {
        st->f32_in_shapes[st->f32_in_shape_cursor++] = dims[d];
    }
    st->f32_in_count++;
}

void aster_ort_runner_add_out_f32(int64_t handle, const char* name, double* ptr, int64_t elem_count) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)handle;
    if (!st || st->f32_out_count >= 16) return;
    int64_t i = st->f32_out_count++;
    st->f32_out_names[i] = name;
    st->f32_out_ptrs[i] = ptr;
    st->f32_out_counts[i] = elem_count;
}

void aster_ort_runner_add_in_i64(
    int64_t handle, const char* name, const int64_t* ptr,
    int64_t ndim, int64_t d0, int64_t d1, int64_t d2, int64_t d3, int64_t elem_count
) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)handle;
    if (!st || st->i64_in_count >= 16) return;
    int64_t i = st->i64_in_count;
    st->i64_in_names[i] = name;
    st->i64_in_ptrs[i] = ptr;
    st->i64_in_ndims[i] = ndim;
    st->i64_in_counts[i] = elem_count;
    int64_t dims[4] = { d0, d1, d2, d3 };
    for (int64_t d = 0; d < ndim && d < 4; ++d) {
        st->i64_in_shapes[st->i64_in_shape_cursor++] = dims[d];
    }
    st->i64_in_count++;
}

void aster_ort_runner_add_out_i64(int64_t handle, const char* name, int64_t* ptr, int64_t elem_count) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)handle;
    if (!st || st->i64_out_count >= 16) return;
    int64_t i = st->i64_out_count++;
    st->i64_out_names[i] = name;
    st->i64_out_ptrs[i] = ptr;
    st->i64_out_counts[i] = elem_count;
}

int64_t aster_ort_runner_exec_f32(int64_t sess_handle, int64_t runner_handle) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)runner_handle;
    if (!st) return -1;
    return aster_ort_run_many_f32(
        sess_handle,
        st->f32_in_count, st->f32_in_names, st->f32_in_ptrs,
        st->f32_in_shapes, st->f32_in_ndims, st->f32_in_counts,
        st->f32_out_count, st->f32_out_names, st->f32_out_ptrs, st->f32_out_counts
    );
}

int64_t aster_ort_runner_exec_i64_to_f32(int64_t sess_handle, int64_t runner_handle) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)runner_handle;
    if (!st) return -1;
    return aster_ort_run_i64_to_f32(
        sess_handle,
        st->i64_in_count, st->i64_in_names, st->i64_in_ptrs,
        st->i64_in_shapes, st->i64_in_ndims, st->i64_in_counts,
        st->f32_out_count, st->f32_out_names, st->f32_out_ptrs, st->f32_out_counts
    );
}

int64_t aster_ort_runner_exec_i64(int64_t sess_handle, int64_t runner_handle) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)runner_handle;
    if (!st) return -1;
    return aster_ort_run_many_i64(
        sess_handle,
        st->i64_in_count, st->i64_in_names, st->i64_in_ptrs,
        st->i64_in_shapes, st->i64_in_ndims, st->i64_in_counts,
        st->i64_out_count, st->i64_out_names, st->i64_out_ptrs, st->i64_out_counts
    );
}

void aster_ort_runner_free(int64_t handle) {
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)handle;
    if (st) free(st);
}


char* aster_ort_dup_str(const char* s) {
    if (!s) return NULL;
    size_t len = strlen(s) + 1;
    char* copy = (char*)malloc(len);
    if (copy) memcpy(copy, s, len);
    return copy;
}


#ifdef _WIN32
#include <windows.h>
int64_t aster_ort_now_us(void) {
    static LARGE_INTEGER freq = {0};
    LARGE_INTEGER counter;
    if (freq.QuadPart == 0) QueryPerformanceFrequency(&freq);
    QueryPerformanceCounter(&counter);
    return (int64_t)((counter.QuadPart * 1000000LL) / freq.QuadPart);
}
#else
#include <time.h>
int64_t aster_ort_now_us(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000000LL + (int64_t)(ts.tv_nsec / 1000LL);
}
#endif


void aster_ort_flush_stdout(void) {
    fflush(stdout);
}



int64_t* aster_ort_alloc_i64(int64_t count) {
    if (count <= 0) count = 1;
    return (int64_t*)calloc((size_t)count, sizeof(int64_t));
}

void aster_ort_free_i64(int64_t* ptr) {
    if (ptr) free(ptr);
}


typedef struct {
    char** tokens;
    size_t* lens;
    int64_t count;
    int64_t bos_id;
    int64_t eos_id;
    int64_t unk_id;
} AsterTokState;

int64_t aster_tok_load(const char* vocab_path) {
    if (!vocab_path) return 0;
    FILE* f = fopen(vocab_path, "rb");
    if (!f) return 0;

    AsterTokState* st = (AsterTokState*)calloc(1, sizeof(AsterTokState));
    if (!st) { fclose(f); return 0; }
    st->bos_id = 1;
    st->eos_id = 2;
    st->unk_id = 3;

    int64_t cap = 512;
    st->tokens = (char**)calloc((size_t)cap, sizeof(char*));
    st->lens   = (size_t*)calloc((size_t)cap, sizeof(size_t));

    char line[2048];
    while (fgets(line, sizeof(line), f)) {
        size_t n = strlen(line);
        while (n > 0 && (line[n - 1] == '\n' || line[n - 1] == '\r')) {
            line[--n] = '\0';
        }
        if (st->count >= cap) {
            cap *= 2;
            st->tokens = (char**)realloc(st->tokens, (size_t)cap * sizeof(char*));
            st->lens   = (size_t*)realloc(st->lens, (size_t)cap * sizeof(size_t));
        }
        // Unescape \n and \s (leading space marker)
        char* buf = (char*)malloc(n + 1);
        size_t out_i = 0;
        for (size_t i = 0; i < n; i++) {
            if (line[i] == '\\' && i + 1 < n) {
                if (line[i + 1] == 'n') { buf[out_i++] = '\n'; i++; continue; }
                if (line[i + 1] == 's') { buf[out_i++] = ' ';  i++; continue; }
            }
            buf[out_i++] = line[i];
        }
        buf[out_i] = '\0';

        if (strcmp(buf, "<bos>") == 0) st->bos_id = st->count;
        else if (strcmp(buf, "<eos>") == 0) st->eos_id = st->count;
        else if (strcmp(buf, "<unk>") == 0) st->unk_id = st->count;

        st->tokens[st->count] = buf;
        st->lens[st->count] = out_i;
        st->count++;
    }
    fclose(f);
    return (int64_t)(uintptr_t)st;
}

int64_t aster_tok_vocab_size(int64_t handle) {
    AsterTokState* st = (AsterTokState*)(uintptr_t)handle;
    return st ? st->count : 0;
}

int64_t aster_tok_bos_id(int64_t handle) {
    AsterTokState* st = (AsterTokState*)(uintptr_t)handle;
    return st ? st->bos_id : 1;
}

int64_t aster_tok_eos_id(int64_t handle) {
    AsterTokState* st = (AsterTokState*)(uintptr_t)handle;
    return st ? st->eos_id : 2;
}

int64_t aster_tok_encode(int64_t handle, const char* text, int64_t* out_ids, int64_t max_len, bool add_bos) {
    AsterTokState* st = (AsterTokState*)(uintptr_t)handle;
    if (!st || !text || !out_ids || max_len <= 0) return 0;

    int64_t out_n = 0;
    if (add_bos && out_n < max_len) {
        out_ids[out_n++] = st->bos_id;
    }

    size_t text_len = strlen(text);
    size_t pos = 0;
    while (pos < text_len && out_n < max_len) {
        int64_t best_id = -1;
        size_t best_len = 0;
        for (int64_t id = 0; id < st->count; id++) {
            size_t tlen = st->lens[id];
            if (tlen == 0 || pos + tlen > text_len) continue;
            if (st->tokens[id][0] == '<' && st->tokens[id][tlen - 1] == '>') continue;
            if (tlen > best_len && memcmp(text + pos, st->tokens[id], tlen) == 0) {
                best_len = tlen;
                best_id = id;
            }
        }
        if (best_id >= 0) {
            out_ids[out_n++] = best_id;
            pos += best_len;
        } else {
            out_ids[out_n++] = st->unk_id;
            pos += 1;
        }
    }
    return out_n;
}

void aster_tok_print_id(int64_t handle, int64_t id) {
    AsterTokState* st = (AsterTokState*)(uintptr_t)handle;
    if (!st || id < 0 || id >= st->count) return;
    if (id == st->bos_id || id == st->eos_id) return;
    fputs(st->tokens[id], stdout);
    fflush(stdout);
}

void aster_tok_print_str(const char* s) {
    if (!s) return;
    fputs(s, stdout);
    fflush(stdout);
}

void aster_tok_free(int64_t handle) {
    AsterTokState* st = (AsterTokState*)(uintptr_t)handle;
    if (!st) return;
    for (int64_t i = 0; i < st->count; i++) {
        free(st->tokens[i]);
    }
    free(st->tokens);
    free(st->lens);
    free(st);
}

typedef struct {
    int initialized;
    int64_t num_layers;
    int64_t num_heads;
    int64_t head_dim;
    int64_t past_seq_len;
    int64_t max_seq_len;
    float** k_bufs;
    float** v_bufs;
} AsterHfKvCache;

static AsterHfKvCache g_hf_kv = {0, 0, 0, 0, 0, 0, NULL, NULL};

static void aster_hf_kv_reset(void) {
    if (g_hf_kv.k_bufs) {
        for (int64_t l = 0; l < g_hf_kv.num_layers; l++) {
            free(g_hf_kv.k_bufs[l]);
        }
        free(g_hf_kv.k_bufs);
        g_hf_kv.k_bufs = NULL;
    }
    if (g_hf_kv.v_bufs) {
        for (int64_t l = 0; l < g_hf_kv.num_layers; l++) {
            free(g_hf_kv.v_bufs[l]);
        }
        free(g_hf_kv.v_bufs);
        g_hf_kv.v_bufs = NULL;
    }
    g_hf_kv.initialized = 0;
    g_hf_kv.past_seq_len = 0;
    g_hf_kv.num_layers = 0;
}

static int aster_hf_kv_ensure(int64_t num_layers, int64_t num_heads, int64_t head_dim, int64_t max_seq) {
    if (max_seq < 256) max_seq = 256;
    if (g_hf_kv.initialized &&
        g_hf_kv.num_layers == num_layers &&
        g_hf_kv.num_heads == num_heads &&
        g_hf_kv.head_dim == head_dim &&
        g_hf_kv.max_seq_len >= max_seq) {
        return 0;
    }
    aster_hf_kv_reset();
    size_t per_layer_elems = (size_t)num_heads * (size_t)max_seq * (size_t)head_dim;
    g_hf_kv.k_bufs = (float**)calloc((size_t)num_layers, sizeof(float*));
    g_hf_kv.v_bufs = (float**)calloc((size_t)num_layers, sizeof(float*));
    if (!g_hf_kv.k_bufs || !g_hf_kv.v_bufs) {
        aster_hf_kv_reset();
        return -1;
    }
    for (int64_t l = 0; l < num_layers; l++) {
        g_hf_kv.k_bufs[l] = (float*)calloc(per_layer_elems, sizeof(float));
        g_hf_kv.v_bufs[l] = (float*)calloc(per_layer_elems, sizeof(float));
        if (!g_hf_kv.k_bufs[l] || !g_hf_kv.v_bufs[l]) {
            aster_hf_kv_reset();
            return -1;
        }
    }
    g_hf_kv.initialized = 1;
    g_hf_kv.num_layers = num_layers;
    g_hf_kv.num_heads = num_heads;
    g_hf_kv.head_dim = head_dim;
    g_hf_kv.past_seq_len = 0;
    g_hf_kv.max_seq_len = max_seq;
    return 0;
}

int64_t aster_ort_runner_exec_hf_lm(int64_t sess_handle, int64_t runner_handle, int64_t num_layers, int64_t num_heads, int64_t head_dim) {
    AsterOrtSession* s_wrap = (AsterOrtSession*)(uintptr_t)sess_handle;
    AsterOrtRunnerState* st = (AsterOrtRunnerState*)(uintptr_t)runner_handle;
    if (!s_wrap || !s_wrap->session || !s_wrap->api || !s_wrap->mem_info || !st) return -1;
    if (st->i64_in_count < 2 || st->f32_out_count < 1) return -2;
    if (num_layers <= 0 || num_layers > 128 || num_heads <= 0 || head_dim <= 0) return -2;

    const OrtApi* api = s_wrap->api;
    OrtSession* session = s_wrap->session;
    OrtMemoryInfo* mem_info = s_wrap->mem_info;

    const int64_t* ids_ptr  = st->i64_in_ptrs[0];
    const int64_t* mask_ptr = st->i64_in_ptrs[1];
    double* out_dst         = st->f32_out_ptrs[0];
    if (!ids_ptr || !mask_ptr || !out_dst) return -4;

    int64_t full_len = st->i64_in_counts[0];
    if (full_len <= 0 || full_len > 2048) full_len = 1;

    if (aster_hf_kv_ensure(num_layers, num_heads, head_dim, full_len + 64) != 0) return -5;

    /* Detect new prompt sequence (full_len <= past_seq_len or first prefill) */
    if (full_len <= g_hf_kv.past_seq_len) {
        g_hf_kv.past_seq_len = 0;
    }

    int64_t past_len = g_hf_kv.past_seq_len;
    int64_t step_len = (past_len == 0) ? full_len : 1;
    if (past_len > 0 && full_len != past_len + 1) {
        /* Fallback to full prefill if caller changed prefix mid-way */
        g_hf_kv.past_seq_len = 0;
        past_len = 0;
        step_len = full_len;
    }

    const int64_t* step_ids = (past_len == 0) ? ids_ptr : (ids_ptr + (full_len - 1));
    int64_t mask_len = past_len + step_len;

    size_t total_ins = (size_t)(3 + 2 * num_layers);
    size_t total_outs = (size_t)(1 + 2 * num_layers);

    const char** in_names  = (const char**)calloc(total_ins, sizeof(const char*));
    OrtValue** in_vals     = (OrtValue**)calloc(total_ins, sizeof(OrtValue*));
    char** kv_in_names     = (char**)calloc((size_t)(2 * num_layers), sizeof(char*));

    const char** out_names = (const char**)calloc(total_outs, sizeof(const char*));
    OrtValue** out_vals    = (OrtValue**)calloc(total_outs, sizeof(OrtValue*));
    char** kv_out_names    = (char**)calloc((size_t)(2 * num_layers), sizeof(char*));

    int64_t* pos_buf       = (int64_t*)malloc((size_t)step_len * sizeof(int64_t));
    int64_t* eff_mask      = (int64_t*)malloc((size_t)mask_len * sizeof(int64_t));

    if (!in_names || !in_vals || !kv_in_names || !out_names || !out_vals || !kv_out_names || !pos_buf || !eff_mask) {
        free(eff_mask); free(pos_buf);
        free(kv_out_names); free(out_vals); free(out_names);
        free(kv_in_names); free(in_vals); free(in_names);
        return -5;
    }

    for (int64_t i = 0; i < step_len; i++) {
        pos_buf[i] = past_len + i;
    }
    for (int64_t i = 0; i < mask_len; i++) {
        eff_mask[i] = (i < full_len) ? mask_ptr[i] : 1;
    }

    int64_t ids_shape[2]  = {1, step_len};
    int64_t mask_shape[2] = {1, mask_len};
    int64_t pos_shape[2]  = {1, step_len};

    in_names[0] = "input_ids";
    OrtStatus* st_ort = api->CreateTensorWithDataAsOrtValue(
        mem_info, (void*)step_ids, (size_t)step_len * sizeof(int64_t),
        ids_shape, 2, ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64, &in_vals[0]
    );
    if (st_ort) { aster_ort_release_status(api, st_ort); goto cleanup_fail; }

    in_names[1] = "attention_mask";
    st_ort = api->CreateTensorWithDataAsOrtValue(
        mem_info, (void*)eff_mask, (size_t)mask_len * sizeof(int64_t),
        mask_shape, 2, ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64, &in_vals[1]
    );
    if (st_ort) { aster_ort_release_status(api, st_ort); goto cleanup_fail; }

    in_names[2] = "position_ids";
    st_ort = api->CreateTensorWithDataAsOrtValue(
        mem_info, (void*)pos_buf, (size_t)step_len * sizeof(int64_t),
        pos_shape, 2, ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64, &in_vals[2]
    );
    if (st_ort) { aster_ort_release_status(api, st_ort); goto cleanup_fail; }

    int64_t kv_in_shape[4] = {1, num_heads, past_len, head_dim};
    size_t kv_in_bytes = (size_t)num_heads * (size_t)past_len * (size_t)head_dim * sizeof(float);
    float dummy_kv[16] = {0.0f};

    out_names[0] = "logits";

    for (int64_t l = 0; l < num_layers; l++) {
        size_t idx_k = (size_t)(2 * l);
        size_t idx_v = (size_t)(2 * l + 1);

        kv_in_names[idx_k]  = (char*)calloc(64, 1);
        kv_in_names[idx_v]  = (char*)calloc(64, 1);
        kv_out_names[idx_k] = (char*)calloc(64, 1);
        kv_out_names[idx_v] = (char*)calloc(64, 1);
        if (!kv_in_names[idx_k] || !kv_in_names[idx_v] || !kv_out_names[idx_k] || !kv_out_names[idx_v]) {
            goto cleanup_fail;
        }

        snprintf(kv_in_names[idx_k], 64, "past_key_values.%lld.key", (long long)l);
        snprintf(kv_in_names[idx_v], 64, "past_key_values.%lld.value", (long long)l);
        snprintf(kv_out_names[idx_k], 64, "present.%lld.key", (long long)l);
        snprintf(kv_out_names[idx_v], 64, "present.%lld.value", (long long)l);

        in_names[3 + idx_k]  = kv_in_names[idx_k];
        in_names[3 + idx_v]  = kv_in_names[idx_v];
        out_names[1 + idx_k] = kv_out_names[idx_k];
        out_names[1 + idx_v] = kv_out_names[idx_v];

        void* k_ptr = (past_len == 0) ? (void*)dummy_kv : (void*)g_hf_kv.k_bufs[l];
        void* v_ptr = (past_len == 0) ? (void*)dummy_kv : (void*)g_hf_kv.v_bufs[l];

        st_ort = api->CreateTensorWithDataAsOrtValue(
            mem_info, k_ptr, kv_in_bytes, kv_in_shape, 4,
            ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT, &in_vals[3 + idx_k]
        );
        if (st_ort) { aster_ort_release_status(api, st_ort); goto cleanup_fail; }

        st_ort = api->CreateTensorWithDataAsOrtValue(
            mem_info, v_ptr, kv_in_bytes, kv_in_shape, 4,
            ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT, &in_vals[3 + idx_v]
        );
        if (st_ort) { aster_ort_release_status(api, st_ort); goto cleanup_fail; }
    }

    st_ort = api->Run(
        session, NULL,
        in_names, (const OrtValue* const*)in_vals, total_ins,
        out_names, total_outs, out_vals
    );

    int64_t rc = 0;
    if (st_ort != NULL) {
        fprintf(stderr, "ORT_HF_ERR: %s\n", api->GetErrorMessage(st_ort));
        aster_ort_release_status(api, st_ort);
        rc = -10;
    } else {
        /* Copy last token logits */
        if (out_vals[0] != NULL) {
            float* raw_logits = NULL;
            st_ort = api->GetTensorMutableData(out_vals[0], (void**)&raw_logits);
            if (st_ort == NULL && raw_logits != NULL) {
                size_t vocab_sz = (size_t)st->f32_out_counts[0];
                size_t actual_total = 0;
                OrtTensorTypeAndShapeInfo* info = NULL;
                if (api->GetTensorTypeAndShape(out_vals[0], &info) == NULL && info) {
                    if (api->GetTensorShapeElementCount(info, &actual_total) == NULL && actual_total > 0 && vocab_sz > 0) {
                        size_t eff_seq = actual_total / vocab_sz;
                        size_t last_idx = (eff_seq > 0) ? (eff_seq - 1) : 0;
                        const float* last_slice = raw_logits + last_idx * vocab_sz;
                        for (size_t v = 0; v < vocab_sz; v++) {
                            out_dst[v] = (double)last_slice[v];
                        }
                    }
                    api->ReleaseTensorTypeAndShapeInfo(info);
                }
            } else if (st_ort != NULL) {
                aster_ort_release_status(api, st_ort);
                rc = -11;
            }
        }

        /* Persist present.{l}.{key,value} into KV cache */
        int64_t new_past_len = past_len + step_len;
        if (rc == 0 && new_past_len <= g_hf_kv.max_seq_len) {
            size_t copy_elems = (size_t)num_heads * (size_t)new_past_len * (size_t)head_dim;
            size_t copy_bytes = copy_elems * sizeof(float);
            for (int64_t l = 0; l < num_layers; l++) {
                size_t idx_k = (size_t)(2 * l);
                size_t idx_v = (size_t)(2 * l + 1);
                float* pres_k = NULL;
                float* pres_v = NULL;
                if (out_vals[1 + idx_k] && api->GetTensorMutableData(out_vals[1 + idx_k], (void**)&pres_k) == NULL && pres_k) {
                    memcpy(g_hf_kv.k_bufs[l], pres_k, copy_bytes);
                }
                if (out_vals[1 + idx_v] && api->GetTensorMutableData(out_vals[1 + idx_v], (void**)&pres_v) == NULL && pres_v) {
                    memcpy(g_hf_kv.v_bufs[l], pres_v, copy_bytes);
                }
            }
            g_hf_kv.past_seq_len = new_past_len;
        }
    }

    for (size_t j = 0; j < total_outs; j++) {
        if (out_vals[j]) api->ReleaseValue(out_vals[j]);
    }
    for (size_t i = 0; i < total_ins; i++) {
        if (in_vals[i]) api->ReleaseValue(in_vals[i]);
    }
    for (int64_t i = 0; i < 2 * num_layers; i++) {
        free(kv_in_names[i]);
        free(kv_out_names[i]);
    }
    free(eff_mask); free(pos_buf);
    free(kv_out_names); free(out_vals); free(out_names);
    free(kv_in_names); free(in_vals); free(in_names);
    return rc;

cleanup_fail:
    for (size_t j = 0; j < total_outs; j++) {
        if (out_vals[j]) api->ReleaseValue(out_vals[j]);
    }
    for (size_t i = 0; i < total_ins; i++) {
        if (in_vals[i]) api->ReleaseValue(in_vals[i]);
    }
    for (int64_t i = 0; i < 2 * num_layers; i++) {
        free(kv_in_names[i]);
        free(kv_out_names[i]);
    }
    free(eff_mask); free(pos_buf);
    free(kv_out_names); free(out_vals); free(out_names);
    free(kv_in_names); free(in_vals); free(in_names);
    return -9;
}
