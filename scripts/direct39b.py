"""Map the original V39 decoder plan back to its verified original ONNX.
Arguments: path to V39 compact plan, original decoder ONNX, output plan.
No model conversion or quantization. Require equality of both ORT images.
"""
from pathlib import Path
import ast, hashlib, struct, sys

def digest(b):
    return hashlib.sha256(b).digest()

def rebuild(source, plan):
    magic, size, length, expected, count = struct.unpack_from("<4sII32sI", plan)
    assert magic == b"NX39" and size == len(source)
    graph = bytearray(length)
    at = 48
    for _ in range(count):
        i, j, n = struct.unpack_from("<III", plan, at)
        at += 12
        assert i+n <= size and j+n <= length
        graph[j:j+n] = source[i:i+n]
    n, = struct.unpack_from("<I", plan, at)
    at += 4
    for _ in range(n):
        j, size = struct.unpack_from("<II", plan, at)
        at += 8
        graph[j:j+size] = plan[at:at+size]
        at += size
    assert at == len(plan) and digest(graph) == expected
    return graph

def main():
    recipe, model, dest = map(Path, sys.argv[1:])
    program = (Path(__file__).resolve().parents[1]/"tools/nx-native/src/graph35.rs").read_text()
    edits = ast.literal_eval("[" + program.split("= &[")[-1].split("];")[0].replace("&[", "[") + "]")
    source = model.read_bytes()
    assert digest(source).hex() in program
    pos, ranges = 0, []
    compact = bytearray()
    for start, end, new in edits + [(len(source), len(source), [])]:
        ranges.append((len(compact), len(compact)+start-pos, pos))
        compact.extend(source[pos:start])
        compact.extend(new)
        pos = end
    assert digest(compact).hex() in program
    plan = bytearray(recipe.read_bytes())
    original = rebuild(compact, plan)
    count, = struct.unpack_from("<I", plan, 44)
    struct.pack_into("<I", plan, 4, len(source))
    for i in range(count):
        at = 48+12*i
        offset, _, size = struct.unpack_from("<III", plan, at)
        (direct,) = [p+offset-a for a,b,p in ranges if a <= offset and offset+size <= b]
        assert source[direct:direct+size] == compact[offset:offset+size]
        struct.pack_into("<I", plan, at, direct)
    assert rebuild(source, plan) == original
    print("Graph identical", count, len(original), digest(original).hex())
    dest.write_bytes(plan)
if __name__ == "__main__":
    main()
