"""Create indexes only. Words must still be read from the pinned vocabulary."""

from pathlib import Path
import sys, struct, hashlib, json

assets, dest = map(Path, sys.argv[1:])
catalog = json.loads(
    (Path(__file__).resolve().parents[1] / "tools/nx-native/src/bilingual.json").read_bytes()
)


def checked(name):
    raw = (assets / name).read_bytes()
    assert hashlib.sha256(raw).hexdigest() == catalog[name]
    return raw


raw = checked("vocab.json")
vocab = json.loads(raw)
source = json.loads(checked("source.json"))["model"]["vocab"]
assert len(source) == 32000 and len(vocab) == 65001 and list(vocab.values()) == list(range(65001))
index = bytearray()
pos = 0
for i, line in enumerate(raw.splitlines(keepends=True)):
    if 1 <= i <= 65001:
        start = pos + line.index(b'"')
        end = pos + line.rindex(b'"') + 1
        assert vocab[json.loads(raw[start:end])] == i - 1 and end - start < 256 and start < 2**24
        index.extend(struct.pack("<I", start | ((end - start) << 24)))
    pos += len(line)
order = sorted(vocab, key=lambda w: w.encode())
for word in order:
    index.extend(struct.pack("<H", vocab[word]))
for word, _ in source:
    index.extend(struct.pack("<H", vocab.get(word, 65535)))
assert len(index) == 65001 * 6 + 32000 * 2
(dest / "vocab.idx").write_bytes(index)
