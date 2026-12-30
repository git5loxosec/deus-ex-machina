/* Native E5 CPU smoke probe; receives already-tokenized, unpadded IDs.
 * Model/tokenizer SHA must be validated by caller. Does not route or act. */
#include <onnxruntime_c_api.h>
#include <errno.h>
#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#define CHECK(call) do { error = (call); if (error) { \
    fprintf(stderr, "%s\n", api->GetErrorMessage(error)); \
    api->ReleaseStatus(error); goto done; } } while (0)

int main(int argc, char **argv) {
    if (argc < 3 || argc > 130) return 2;
    int64_t ids[128], mask[128], types[128]={0}, n=argc-2, dims[2]={1,n};
    for(int i=0;i<n;i++) {
        char *end=NULL; errno=0; long long token=strtoll(argv[i+2],&end,10);
        if(errno || end==argv[i+2] || *end || token<0 || token>250001) return 2;
        ids[i]=token; mask[i]=1;
    }
    const OrtApi *api=OrtGetApiBase()->GetApi(ORT_API_VERSION);
    if(!api) return 3;
    OrtEnv *env=NULL; OrtSessionOptions *options=NULL; OrtSession *session=NULL;
    OrtMemoryInfo *memory=NULL; OrtValue *input[3]={NULL,NULL,NULL}, *out=NULL;
    OrtTensorTypeAndShapeInfo *shape=NULL; OrtStatus *error=NULL;
    int status=3; size_t rank=0; int64_t result_dims[3];
    const char *names[3]={"input_ids","attention_mask","token_type_ids"}, *output="last_hidden_state";
    int64_t *data[3]={ids,mask,types}; float *hidden=NULL;
    CHECK(api->CreateEnv(ORT_LOGGING_LEVEL_WARNING,"nx-probe",&env));
    CHECK(api->CreateSessionOptions(&options));
    CHECK(api->SetIntraOpNumThreads(options,2));
    CHECK(api->SetInterOpNumThreads(options,1));
    CHECK(api->DisableCpuMemArena(options));
    CHECK(api->CreateSession(env,argv[1],options,&session));
    CHECK(api->CreateCpuMemoryInfo(OrtArenaAllocator,OrtMemTypeDefault,&memory));
    for(int i=0;i<3;i++) CHECK(api->CreateTensorWithDataAsOrtValue(memory,data[i],n*sizeof(int64_t),dims,2,ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64,&input[i]));
    CHECK(api->Run(session,NULL,names,(const OrtValue *const *)input,3,&output,1,&out));
    CHECK(api->GetTensorTypeAndShape(out,&shape));
    CHECK(api->GetDimensionsCount(shape,&rank));
    if(rank!=3) goto done;
    CHECK(api->GetDimensions(shape,result_dims,3));
    ONNXTensorElementDataType dtype;
    CHECK(api->GetTensorElementType(shape,&dtype));
    if(result_dims[0]!=1 || result_dims[1]!=n || result_dims[2]!=384 || dtype!=ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT) goto done;
    CHECK(api->GetTensorMutableData(out,(void **)&hidden));
    double values[384]={0},norm=0;
    for(int i=0;i<384;i++) {
        for(int64_t j=0;j<n;j++) values[i]+=(double)hidden[j*384+i]/n;
        if(!isfinite(values[i])) goto done;
        norm+=values[i]*values[i];
    }
    norm=sqrt(norm); if(!isfinite(norm)||norm<1e-12) goto done;
    putchar('[');
    for(int i=0;i<384;i++) printf("%s%.9g",i?",":"",values[i]/norm);
    puts("]"); status=0;
done:
    if(shape)api->ReleaseTensorTypeAndShapeInfo(shape);
    if(out)api->ReleaseValue(out);
    for(int i=0;i<3;i++)if(input[i])api->ReleaseValue(input[i]);
    if(memory)api->ReleaseMemoryInfo(memory);
    if(session)api->ReleaseSession(session);
    if(options)api->ReleaseSessionOptions(options);
    if(env)api->ReleaseEnv(env);
    return status;
}
