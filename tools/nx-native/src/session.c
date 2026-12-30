/* Persistent CPU-only ORT session. Model/tokenizer digests are checked by Rust.
 * A CPU session can serve two independent translation calls; no shell/network, no action dispatch. */
#include <onnxruntime_c_api.h>
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <math.h>
typedef struct {
    const OrtApi *api;
    OrtEnv *env;
    OrtSessionOptions *options;
    OrtSession *session;
    OrtMemoryInfo *memory;
} NxSession;
static int failed(const OrtApi *api, OrtStatus *error) {
    if (!error) return 0;
    fprintf(stderr, "ORT: %s\n", api->GetErrorMessage(error));
    api->ReleaseStatus(error);
    return 1;
}
void nx_close(NxSession *s) {
    if (!s) return;
    if (s->memory) s->api->ReleaseMemoryInfo(s->memory);
    if (s->session) s->api->ReleaseSession(s->session);
    if (s->options) s->api->ReleaseSessionOptions(s->options);
    if (s->env) s->api->ReleaseEnv(s->env);
    free(s);
}
static NxSession *open_cpu(const char *model, int threads, const unsigned char *bytes, size_t size, int flat) {
    if (!model || threads < 1 || threads > 4) return NULL;
    NxSession *s = calloc(1, sizeof(*s));
    if (!s) return NULL;
    s->api = OrtGetApiBase()->GetApi(ORT_API_VERSION);
    if (!s->api) { free(s); return NULL; }
    const OrtApi *api = s->api;
    if (failed(api,api->CreateEnv(ORT_LOGGING_LEVEL_WARNING,"dem-nx",&s->env)) ||
        failed(api,api->DisableTelemetryEvents(s->env)) ||
        failed(api,api->CreateSessionOptions(&s->options)) ||
        failed(api,api->SetIntraOpNumThreads(s->options,threads)) ||
        failed(api,api->SetInterOpNumThreads(s->options,1)) ||
        failed(api,api->SetSessionExecutionMode(s->options,ORT_SEQUENTIAL)) ||
        /* FlatBuffers are backed by aligned Rust storage until nx_close. */
        (flat && (failed(api,api->AddSessionConfigEntry(s->options,"session.load_model_format","ORT")) ||
                  failed(api,api->AddSessionConfigEntry(s->options,"session.use_ort_model_bytes_directly","1")) ||
                  failed(api,api->AddSessionConfigEntry(s->options,"session.use_ort_model_bytes_for_initializers","1")) ||
                  failed(api,api->SetSessionGraphOptimizationLevel(s->options,ORT_DISABLE_ALL)))) ||
        /* Reuse transient decoder buffers instead of allocating them for every token.
           The other graphs keep their original memory policy. */
        (!strstr(model,"decoder_model_merged_quantized.onnx") &&
          failed(api,api->DisableCpuMemArena(s->options))) ||
        failed(api,bytes ? api->CreateSessionFromArray(s->env,bytes,size,s->options,&s->session)
                         : api->CreateSession(s->env,model,s->options,&s->session)) ||
        failed(api,api->CreateCpuMemoryInfo(OrtArenaAllocator,OrtMemTypeDefault,&s->memory))) {
        nx_close(s); return NULL;
    }
    return s;
}
NxSession *nx_open(const char *model, int threads) {
    return open_cpu(model,threads,NULL,0,0);
}
NxSession *nx_open_buffer(const unsigned char *bytes,size_t size) {
    if (!bytes || !size) return NULL;
    return open_cpu("decoder_model_merged_quantized.onnx",1,bytes,size,0);
}
NxSession *nx_open_ort39(const unsigned char *bytes, size_t size, int decoder) {
    if (!bytes || size < 8 || memcmp(bytes+4,"ORTM",4)) return NULL;
    return open_cpu(decoder ? "decoder_model_merged_quantized.onnx" : "cpu.ort",1,bytes,size,1);
}
int nx_embed(NxSession *s, const uint32_t *tokens, size_t length, float *embedding) {
    if (!s || !tokens || !embedding || !length || length > 128) return 0;
    int64_t ids[128], mask[128], types[128]={0}, dims[2]={1,(int64_t)length};
    for (size_t i=0;i<length;i++) {
        if(tokens[i]>250001) return 0;
        ids[i]=tokens[i]; mask[i]=1;
    }
    const OrtApi *api=s->api;
    OrtValue *in[3]={NULL,NULL,NULL}, *out=NULL;
    OrtTensorTypeAndShapeInfo *shape=NULL;
    int ok=0; size_t rank=0; int64_t result[3]; float *data=NULL;
    ONNXTensorElementDataType type;
    const char *names[3]={"input_ids","attention_mask","token_type_ids"}, *name="last_hidden_state";
    int64_t *arrays[3]={ids,mask,types};
    for(int i=0;i<3;i++) if(failed(api,api->CreateTensorWithDataAsOrtValue(s->memory,arrays[i],length*sizeof(int64_t),dims,2,ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64,&in[i]))) goto done;
    if(failed(api,api->Run(s->session,NULL,names,(const OrtValue *const *)in,3,&name,1,&out)) ||
       failed(api,api->GetTensorTypeAndShape(out,&shape)) ||
       failed(api,api->GetDimensionsCount(shape,&rank)) || rank!=3 ||
       failed(api,api->GetDimensions(shape,result,3)) ||
       failed(api,api->GetTensorElementType(shape,&type)) || type!=ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT ||
       result[0]!=1 || result[1]!=(int64_t)length || result[2]!=384 ||
       failed(api,api->GetTensorMutableData(out,(void **)&data))) goto done;
    double vec[384]={0}, norm=0;
    for(int i=0;i<384;i++) {
        for(size_t j=0;j<length;j++) vec[i]+=(double)data[j*384+i];
        vec[i]/=(double)length;
        if(!isfinite(vec[i])) goto done;
        norm+=vec[i]*vec[i];
    }
    norm=sqrt(norm);
    if(!isfinite(norm)||norm<1e-12) goto done;
    for(int i=0;i<384;i++) embedding[i]=(float)(vec[i]/norm);
    ok=1;
done:
    if(shape) api->ReleaseTensorTypeAndShapeInfo(shape);
    if(out) api->ReleaseValue(out);
    for(int i=0;i<3;i++) if(in[i]) api->ReleaseValue(in[i]);
    return ok;
}

/* Fixed, digest-pinned model signatures only. No network or tool interface. */
static int nx_floats(const OrtApi *api,OrtValue *v,size_t n,float **p) {
    OrtTensorTypeAndShapeInfo *shape=NULL;
    ONNXTensorElementDataType type;
    size_t count=0;
    if(failed(api,api->GetTensorTypeAndShape(v,&shape)))return 0;
    int ok=!failed(api,api->GetTensorElementType(shape,&type)) &&
        type==ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT &&
        !failed(api,api->GetTensorShapeElementCount(shape,&count)) && count==n &&
        !failed(api,api->GetTensorMutableData(v,(void**)p));
    api->ReleaseTensorTypeAndShapeInfo(shape);
    return ok;
}
static int longs(NxSession *s,int64_t *p,int64_t n,OrtValue **v) {
    int64_t dims[]={1,n};
    return !failed(s->api,s->api->CreateTensorWithDataAsOrtValue(s->memory,p,n*sizeof(int64_t),dims,2,ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64,v));
}
int nx_pair(NxSession *s,int64_t *ids,int64_t *types,int64_t n,float *margin) {
    if(n<1||n>510)return 0;
    const OrtApi *api=s->api;
    OrtValue *in[2]={NULL,NULL},*out=NULL;
    const char *names[]={"ids","types"},*logits="logits";
    float *p=NULL;
    int ok=longs(s,ids,n,in)&&longs(s,types,n,in+1)&&
        !failed(api,api->Run(s->session,NULL,names,(const OrtValue *const*)in,2,&logits,1,&out))&&
        nx_floats(api,out,2,&p)&&isfinite(*margin=p[1]-p[0]);
    for(int j=0;j<2;j++)if(in[j])api->ReleaseValue(in[j]);
    if(out)api->ReleaseValue(out);
    return ok;
}
extern int32_t dem_nx_token(const float *logits);
typedef int32_t (*Project)(const void *,const float *);
int nx_marian(NxSession *enc,NxSession *dec,int64_t *ids,int64_t n,int32_t *seq,int cap,const void *head,Project project) {
    if(n<1||n>480||cap<1||cap>500)return -1;
    const OrtApi *api=enc->api;
    int64_t mask[480],y=65000,zero[]={1,8,0,64},one=1;
    float dummy=0;
    unsigned char cache=0;
    int ret=-1;
    OrtValue *src=NULL,*in[28]={0},*out[25]={0};
    const char *sn[]={"input_ids","attention_mask"},*hidden="last_hidden_state";
    const char *dn[28]={"encoder_attention_mask","input_ids","encoder_hidden_states"},*on[25]={"logits"};
    char past[24][56],present[24][56];
    for(int k=0;k<n;k++)mask[k]=1;
    if(!longs(enc,ids,n,&src)||!longs(enc,mask,n,in)||!longs(dec,&y,1,in+1))goto done;
    const OrtValue *si[]={src,in[0]};
    if(failed(api,api->Run(enc->session,NULL,sn,si,2,&hidden,1,in+2)))goto done;
    for(int i=0;i<24;i++){
        const char *part=(i%4<2)?"decoder":"encoder",*kv=i%2?"value":"key";
        snprintf(past[i],sizeof past[i],"past_key_values.%d.%s.%s",i/4,part,kv);
        snprintf(present[i],sizeof present[i],"present.%d.%s.%s",i/4,part,kv);
        dn[3+i]=past[i];on[1+i]=present[i];
        if(failed(api,api->CreateTensorWithDataAsOrtValue(dec->memory,&dummy,0,zero,4,ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,in+3+i)))goto done;
    }
    dn[27]="use_cache_branch";
    if(failed(api,api->CreateTensorWithDataAsOrtValue(dec->memory,&cache,1,&one,1,ONNX_TENSOR_ELEMENT_DATA_TYPE_BOOL,in+27)))goto done;
    for(int j=0;j<cap;j++){
        float *p=NULL;
        if(failed(api,api->Run(dec->session,NULL,dn,(const OrtValue *const*)in,28,on,25,out))||!nx_floats(api,out[0],head?512:65001,&p))goto done;
        y=head ? project(head,p) : dem_nx_token(p);
        if(y==-2){ret=-2;goto done;}
        if(y<0)goto done;
        if(y==0){ret=j;goto done;}
        if(y==1)goto done;
        seq[j]=(int32_t)y;
        api->ReleaseValue(out[0]);out[0]=NULL;
        for(int i=0;i<24;i++){
            if(!cache||i%4<2){
                api->ReleaseValue(in[i+3]);in[i+3]=out[i+1];
            }else api->ReleaseValue(out[i+1]);
            out[i+1]=NULL;
        }
        cache=1;
    }
done:
    if(src)api->ReleaseValue(src);
    for(int i=0;i<28;i++)if(in[i])api->ReleaseValue(in[i]);
    for(int i=0;i<25;i++)if(out[i])api->ReleaseValue(out[i]);
    return ret;
}
