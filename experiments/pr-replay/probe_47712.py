"""Check the local Transformers source selected via PYTHONPATH."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory

import transformers
from transformers import BertConfig, PreTrainedConfig

if not Path(transformers.__file__).resolve().is_relative_to(Path.cwd() / "src"):
    raise RuntimeError("Run from the checkout with PYTHONPATH set to its src directory")


def check(cls, directory, expected):
    try:
        config = cls.from_pretrained(directory)
    except OSError as exc:
        return expected is None and "config" in str(exc).lower()
    if expected is None:
        return False
    if expected == "defaults":
        return config.to_dict() == cls().to_dict()
    return getattr(config, "hidden_size", None) == expected


results = {}
for cls in (BertConfig, PreTrainedConfig):
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "config.json"
        results[f"{cls.__name__}: missing file rejected"] = check(cls, tmp, None)
        results[f"{cls.__name__}: optional probe"] = cls.get_config_dict(tmp)[0] == {}
        path.write_text("{}", encoding="utf-8")
        results[f"{cls.__name__}: empty object loads defaults"] = check(cls, tmp, "defaults")
        path.write_text('{"hidden_size":128}', encoding="utf-8")
        results[f"{cls.__name__}: explicit value"] = check(cls, tmp, 128)
print(json.dumps(results, indent=2))
