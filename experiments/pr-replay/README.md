# PR replay

Can an old patch still fix its original bug and quietly break something else when moved onto a newer base? Compare five runs of the **same external checks**. This experiment takes JSON results as input. It never checks out branches or runs code from a PR.

## A real case from [Transformers #47712](https://github.com/huggingface/transformers/pull/47712)

| Check on both BertConfig and PreTrainedConfig | Original base | Original PR | New base | Original change on new base | Revised PR |
|---|---|---|---|---|---|
| Reject a missing local config | Fail | Pass | Fail | Pass | Pass |
| Accept an explicit empty JSON object | Pass | Pass | Pass | **Fail** | Pass |
| Keep optional config probes working | Pass | Pass | Pass | Pass | Pass |
| Load an explicit hidden size | Pass | Pass | Pass | Pass | Pass |

A simple port still fixes the missing file. The original loader inserted a `_commit_hash` key into the loaded dictionary. The new loader can return an empty dictionary for a valid file. Testing dictionary truthiness now rejects that file. Checking for a missing result before converting it to an empty dictionary preserves both behaviors.

## Run the comparison

From this directory with Python 3.10+ and no extra packages:

```sh
python replay.py example/base.json example/previous.json example/upstream.json example/port.json example/candidate.json
python -m unittest -v
```

Exit status 0 means the candidate passed every supplied check, 1 means at least one failed, and 2 means invalid input. A pass cannot establish the absence of other bugs. Each file must contain the same nonempty set of named Boolean checks. Duplicate names are rejected so a later result cannot hide an earlier failure. Keep probe errors separate from observed failures.

## Reproduce the inputs

Use separate trusted Transformers checkouts. The original base is `b3a36037d3fe`, the original PR is `10492249bf89`, the new base is `810061e9e7a4` and the revised PR is `76c9b971264f`. For the port, apply only the source diff of the original PR to another clean checkout of the new base. The following commands assume all four commits are available locally.

```sh
git diff b3a36037d3fe 10492249bf89 -- src/transformers/configuration_utils.py | git apply
```

Run the following in each checkout with its compatible dependencies installed. Replace the probe path and output name for each run. The example used Python 3.11 without PyTorch, with one environment for the old pair and one for the new three. The comparison between the new base, port, and candidate uses identical dependencies. Only run the probe against code you trust. It imports the checkout and does not sandbox it.

```sh
HF_HUB_OFFLINE=1 PYTHONPATH="$PWD/src" python /path/to/probe_47712.py > /tmp/port.json
```
