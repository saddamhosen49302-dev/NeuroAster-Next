#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <onnxruntime_c_api.h>

typedef struct {
    const OrtApi* api;
    OrtEnv* env;
    OrtSessionOptions* opts;
    OrtSession* session;
    OrtMemoryInfo* mem_info;
} AsterOrtSession;

static void aster_ort_release_status(const OrtApi* api, OrtStatus* st) {
    if (st != NULL) {
        const char* msg = api->GetErrorMessage(st);
        if (msg != NULL) {
            fprintf(stderr, "[ORT Error] %s\n", msg);
        }
        api->ReleaseStatus(st);
    }
}

long long aster_ort_create_session(const char* model_path, int intra_threads) {
    if (model_path == NULL) return 0;

    FILE* fp = fopen(model_path, "rb");
    if (!fp) {
        fprintf(stderr, "[ORT Error] Cannot open model file: %s\n", model_path);
        return 0;
    }
    if (fseek(fp, 0, SEEK_END) != 0) {
        fclose(fp);
        return 0;
    }
    long sz = ftell(fp);
    if (sz <= 0) {
        fclose(fp);
        fprintf(stderr, "[ORT Error] Empty model file\n");
        return 0;
    }
    rewind(fp);

    unsigned char* buf = (unsigned char*)malloc((size_t)sz);
    if (!buf) {
        fclose(fp);
        return 0;
    }
    size_t read_n = fread(buf, 1, (size_t)sz, fp);
    fclose(fp);
    if (read_n != (size_t)sz) {
        free(buf);
        return 0;
    }

    const OrtApiBase* base = OrtGetApiBase();
    if (!base) {
        free(buf);
        return 0;
    }
    const OrtApi* api = base->GetApi(ORT_API_VERSION);
    if (!api) {
        free(buf);
        return 0;
    }

    AsterOrtSession* s = (AsterOrtSession*)calloc(1, sizeof(AsterOrtSession));
    if (!s) {
        free(buf);
        return 0;
    }
    s->api = api;

    OrtStatus* st = api->CreateEnv(ORT_LOGGING_LEVEL_WARNING, "neuroaster_ort", &s->env);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        free(buf);
        free(s);
        return 0;
    }

    st = api->CreateSessionOptions(&s->opts);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        api->ReleaseEnv(s->env);
        free(buf);
        free(s);
        return 0;
    }

    if (intra_threads > 0) {
        st = api->SetIntraOpNumThreads(s->opts, intra_threads);
        if (st != NULL) {
            aster_ort_release_status(api, st);
        }
    }

    st = api->CreateSessionFromArray(s->env, buf, (size_t)sz, s->opts, &s->session);
    free(buf);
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
    const float* input_data,
    const long long* input_shape,
    long long input_ndim,
    long long input_elem_count,
    const char* output_name,
    float* output_data,
    long long output_elem_count
) {
    AsterOrtSession* s = (AsterOrtSession*)(uintptr_t)handle;
    if (!s || !s->session || !input_name || !input_data || !input_shape || !output_name || !output_data) {
        return -1;
    }

    const OrtApi* api = s->api;
    OrtValue* in_tensor = NULL;
    OrtStatus* st = api->CreateTensorWithDataAsOrtValue(
        s->mem_info,
        (void*)input_data,
        (size_t)input_elem_count * sizeof(float),
        input_shape,
        (size_t)input_ndim,
        ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
        &in_tensor
    );
    if (st != NULL) {
        aster_ort_release_status(api, st);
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
        return -3;
    }
    out_tensor = out_vals[0];

    float* raw_out = NULL;
    st = api->GetTensorMutableData(out_tensor, (void**)&raw_out);
    if (st != NULL) {
        aster_ort_release_status(api, st);
        api->ReleaseValue(out_tensor);
        api->ReleaseValue(in_tensor);
        return -4;
    }

    memcpy(output_data, raw_out, (size_t)output_elem_count * sizeof(float));
    api->ReleaseValue(out_tensor);
    api->ReleaseValue(in_tensor);
    return 0;
}

void aster_ort_destroy_session(long long handle) {
    AsterOrtSession* s = (AsterOrtSession*)(uintptr_t)handle;
    if (!s) return;
    const OrtApi* api = s->api;
    if (api) {
        if (s->mem_info) api->ReleaseMemoryInfo(s->mem_info);
        if (s->session) api->ReleaseSession(s->session);
        if (s->opts) api->ReleaseSessionOptions(s->opts);
        if (s->env) api->ReleaseEnv(s->env);
    }
    free(s);
}
double* aster_vec_alloc_f64(long long cap, long long elem_size) {
if (cap <= 0) cap = 1;
size_t sz = (size_t)cap * sizeof(double);
double* ptr = (double*)calloc(1, sz);
(void)elem_size;
return ptr;
}

void aster_vec_free_f64(double* ptr) {
if (ptr != NULL) {
    free(ptr);
}
}
