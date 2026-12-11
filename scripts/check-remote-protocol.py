#!/usr/bin/env python3
"""Compare checked-in prost fields with the portable protobuf schema.

Both Rust copies (server and client `wire.rs`) must match `logger.proto`:
every field's number, name, wire type and modifier, the message type a
nested field names, and the shared wire codes (frame kinds, marker modes,
end reasons) listed in the schema as `// wire-code NAME = N` (REV-095
RV-381). `--root DIR` checks another tree (the self-test's copies).
"""
from pathlib import Path
import argparse
import re
import shutil
import subprocess
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--root', type=Path, default=Path(__file__).resolve().parents[1])
ROOT = parser.parse_args().root.resolve()
proto = (ROOT / 'proto/logger.proto').read_text(encoding="utf-8")
paths = ['crates/dot-logger/src/adapters/remote/wire.rs', 'crates/dot-logger-client/src/wire.rs']
scalars = {'uint32', 'uint64', 'sint64', 'bool', 'bytes'}
GROUPS = ('KIND_', 'MARKERS_', 'END_')


def codes_of(pairs, where):
    """Name → value, refusing repeated names and repeated values per group."""
    codes = {}
    for name, value in pairs:
        assert name not in codes, f'{name} listed twice: {where}'
        codes[name] = int(value)
    assert codes, f'no wire codes: {where}'
    for group in GROUPS:
        values = [v for k, v in codes.items() if k.startswith(group)]
        assert values, f'no {group} codes: {where}'
        assert len(values) == len(set(values)), f'duplicate {group} code: {where}'
    return codes


expected = {}
for name, body in re.findall(r'message\s+(\w+)\s*\{(.*?)\}', proto, re.S):
    fields = {}
    for modifier, kind, field, tag in re.findall(r'(?m)^\s*(?:(optional|repeated)\s+)?(\w+)\s+(\w+)\s*=\s*(\d+)\s*;', body):
        # A nested field keeps the message type it names, not just "message".
        wire_kind = kind if kind in scalars else f'message {kind}'
        modifier = modifier or ('optional' if kind not in scalars else '')
        assert int(tag) not in fields, (name, tag)
        fields[int(tag)] = (field, wire_kind, modifier)
    expected[name] = fields
for fields in expected.values():
    for field, kind, _ in fields.values():
        if kind.startswith('message '):
            assert kind[8:] in expected, f'{field} names unknown message {kind[8:]}'
schema_codes = codes_of(re.findall(r'(?m)^\s*//\s*wire-code\s+((?:KIND|MARKERS|END)_\w+)\s*=\s*(\d+)\s*$', proto),
                        'proto/logger.proto')
for path in paths:
    rust = (ROOT / path).read_text(encoding="utf-8")
    # Frame kinds, marker modes and end reasons: the schema's numbering.
    codes = codes_of(re.findall(r'(?m)^pub\(crate\) const ((?:KIND|MARKERS|END)_\w+): u32 = (\d+);', rust), path)
    assert codes == schema_codes, f'wire codes differ from logger.proto: {path}'
    actual = {}
    for name, body in re.findall(r'pub\(crate\) struct\s+(\w+)\s*\{(.*?)\n\}', rust, re.S):
        fields = {}
        for attributes, field, rust_type in re.findall(r'#\[prost\((.*?)\)\]\s*pub\s+(\w+)\s*:\s*([^,]+),', body, re.S):
            tag = re.search(r'tag\s*=\s*"(\d+)"', attributes)
            assert tag, (name, field)
            kind = attributes.split(',')[0].strip().split('=')[0].strip()
            if kind == 'message':
                inner = re.fullmatch(r'\s*(?:Option|Vec)<\s*(\w+)\s*>\s*', rust_type)
                assert inner, (name, field, rust_type)
                kind = f'message {inner.group(1)}'
            modifier = 'repeated' if 'repeated' in attributes else 'optional' if 'optional' in attributes else ''
            fields[int(tag.group(1))] = (field, kind, modifier)
        actual[name] = fields
    assert expected == actual, f'protobuf/prost field, wire-type or message drift: {path}'
compiler = shutil.which('protoc')
if compiler:
    with tempfile.TemporaryDirectory() as directory:
        subprocess.run([compiler, '--proto_path=' + str(ROOT / 'proto'),
                        '--descriptor_set_out=' + str(Path(directory) / 'schema.pb'),
                        str(ROOT / 'proto/logger.proto')], check=True)
print(f'Protocol: {len(expected)} messages / {sum(map(len, expected.values()))} fields and '
      f'{len(schema_codes)} wire codes match in the schema, server and client; '
      f'protoc {"Pass" if compiler else "unavailable (field comparison Pass)"}')
