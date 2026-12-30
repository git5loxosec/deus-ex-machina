import onnxruntime as ort
ort.disable_telemetry_events()
from onnxruntime.quantization import quantize_dynamic,QuantType
from pathlib import Path
import sys
p=Path(sys.argv[1])
quantize_dynamic(str(p/'pair.onnx'),str(p/'pair-int8.onnx'),weight_type=QuantType.QInt8,op_types_to_quantize=['MatMul','Gather'],extra_options={'MatMulConstBOnly':True})
