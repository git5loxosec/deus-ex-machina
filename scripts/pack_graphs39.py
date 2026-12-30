"""Tool for maintainers only. Build ORT recipes, omitting large raw tensors.
Requires onnx==1.19.1 and onnxruntime==1.23.2. ONNX Runtime may order
metadata differently across exports, so pin the recipes on each release.
"""

import ast, hashlib, json, struct, sys, tempfile
from pathlib import Path

import onnx
import onnxruntime as ort

sys.path.insert(0, str(Path(ort.__file__).parent / "tools/ort_format_model"))
from ort_flatbuffers_py.fbs.InferenceSession import InferenceSession

root = Path(__file__).resolve().parents[1] / "tools/nx-native"
catalog = json.loads((root / "src/bilingual.json").read_text())
assets = Path(sys.argv[1])
dest = Path(sys.argv[2])
dest.mkdir(exist_ok=True)


def sha(b):
    return hashlib.sha256(b).hexdigest()


def u(n):
    return struct.pack("<I", n)


def compact(data):
    program = (root / "src/graph35.rs").read_text()
    edits = ast.literal_eval(
        "[" + program.split("= [")[-1].split("= &[")[-1].split("];")[0].replace("&[", "[") + "]"
    )
    old = 0
    out = bytearray()
    for i, j, b in edits:
        out.extend(data[old:i])
        out.extend(b)
        old = j
    out.extend(data[old:])
    assert sha(out) in program
    return bytes(out)


def export(src, folder):
    so = ort.SessionOptions()
    so.intra_op_num_threads = so.inter_op_num_threads = 1
    so.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_EXTENDED
    so.add_session_config_entry("session.qdqisint8allowed", "1")
    path = Path(folder) / "graph.ort"
    so.optimized_model_filepath = str(path)
    session = ort.InferenceSession(src, so, providers=["CPUExecutionProvider"])
    return path.read_bytes()


def recipe(src, flat):
    # Match the exact tensor bytes, including order and data type, once.
    data = {}
    cursor = 0
    for tensor in onnx.load_model_from_string(src).graph.initializer:
        raw = tensor.raw_data
        if len(raw) < 256:
            continue
        i = src.find(raw, cursor)
        if i < 0:
            i = src.index(raw)
        data.setdefault(sha(raw), []).append((i, len(raw)))
        cursor = i + len(raw)
    graph = InferenceSession.GetRootAs(flat).Model().Graph()
    pieces = []
    for j in range(graph.InitializersLength()):
        elem = graph.Initializers(j)
        if elem.RawDataLength() < 256:
            continue
        t = elem._tab
        pos = t.Vector(t.Offset(12))
        raw = flat[pos : pos + elem.RawDataLength()]
        choices = data.get(sha(raw))
        if choices:
            a, n = choices.pop()
            assert src[a : a + n] == raw
            pieces.append((a, pos, n))
    # The loader can read the original file in one pass in original byte order.
    assert all(i[0] + i[2] <= j[0] for i, j in zip(sorted(pieces), sorted(pieces)[1:]))
    rem = []
    last = 0
    for a, b, n in sorted(pieces, key=lambda x: x[1]):
        assert b >= last
        if b > last:
            rem.append((last, flat[last:b]))
        last = b + n
    if last < len(flat):
        rem.append((last, flat[last:]))
    out = b"NX39" + u(len(src)) + u(len(flat)) + hashlib.sha256(flat).digest()
    out += u(len(pieces)) + b"".join(struct.pack("<III", *x) for x in sorted(pieces))
    out += u(len(rem)) + b"".join(u(i) + u(len(s)) + s for i, s in rem)
    return out


for name in [
    "encoder_model_quantized",
    "decoder_model_merged_quantized",
    "albert-v22-int8",
    "beto-v22-int8",
    "pair-int8",
    "e5-model_quantized",
]:
    if len(sys.argv) > 3 and name not in sys.argv[3:]:
        continue
    file = name + ".onnx"
    b = (assets / file).read_bytes()
    assert sha(b) == catalog[file] and ort.__version__ == "1.23.2"
    original = b
    if name.startswith("decoder"):
        b = compact(b)
    with tempfile.TemporaryDirectory() as temp:
        flat = export(b, temp)
        code = recipe(original, flat)
        del b
        print(name, len(code), len(flat), sha(flat), flush=True)
        if len(code) > 3 * 1024**2:
            raise ValueError("unmapped initializer")
        (dest / (name + ".plan")).write_bytes(code)
        del flat
