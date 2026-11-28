"""Trusted packaged synchronous function bridge. This is not a security sandbox."""
import importlib
import importlib.metadata
import json
import platform
import sys

root, module, function, version, lock = sys.argv[1:]
if platform.python_version() != version:
    raise RuntimeError("configured Python runtime version differs")
for line in lock.splitlines():
    line = line.strip()
    if not line or line.startswith("#"):
        continue
    name, pinned = line.split("==")
    if importlib.metadata.version(name.strip()) != pinned.strip():
        raise RuntimeError("installed dependency differs from pinned lock")
sys.path.insert(0, root)
target = getattr(importlib.import_module(module), function)
result = target(json.load(sys.stdin))
json.dump(result, sys.stdout, allow_nan=False)
