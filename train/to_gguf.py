"""to_gguf.py <model-dir> <out.gguf> [converter options]: a fine-tune as an F16 GGUF file.

    MAKASE_LLAMA=~/llama.cpp python3 train/to_gguf.py runs/soup/hf gguf/makase-f16.gguf

Runs llama.cpp's convert_hf_to_gguf.py, and does two things it does not.

It names the pre-tokenizer of a model with a cut vocabulary. The converter
recognises a tokenizer by how it splits one test string, and a cut tokenizer
splits it into different ids. cut_vocab.py records the name the full tokenizer
goes by, such as `smollm`, and the name is used when the converter finds none.

It writes `makase.wire_version` and `makase.prompt_version` into the file, from
the model directory's makase.json. The binary reads them to pick the grammar,
the prompt and the reply parser. A file without them is read as version 1, the
JSON form every model up to 0.3.2 writes.
"""

import json
import os
import sys
from pathlib import Path


def made_for(model_dir):
    """What makase.json says about a model directory. Nothing for a model of the JSON form."""
    note = Path(model_dir) / "makase.json"
    return json.loads(note.read_text()) if note.exists() else {}


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__.split("\n")[0])
    src, out, extra = sys.argv[1], sys.argv[2], sys.argv[3:]
    made = made_for(src)
    llama = Path(os.environ.get("MAKASE_LLAMA", Path.home() / "llama.cpp"))
    sys.path.insert(0, str(llama))
    sys.path.insert(1, str(llama / "gguf-py"))
    import convert_hf_to_gguf as converter

    try:
        from conversion import base
    except ImportError:
        base = converter
    text = base.TextModel

    recognise = text.get_vocab_base_pre

    def pre(self, tokenizer):
        try:
            return recognise(self, tokenizer)
        except NotImplementedError:
            if not made.get("pre"):
                raise
            print(f"to_gguf.py: the pre-tokenizer is {made['pre']}, as makase.json says", flush=True)
            return made["pre"]

    text.get_vocab_base_pre = pre

    prepare = text.prepare_metadata

    def metadata(self, vocab_only):
        prepare(self, vocab_only)
        for key in ("wire_version", "prompt_version"):
            if made.get(key, 1) != 1:
                self.gguf_writer.add_uint32(f"makase.{key}", made[key])

    text.prepare_metadata = metadata

    sys.argv = [str(llama / "convert_hf_to_gguf.py"), src, "--outtype", "f16", "--outfile", out, *extra]
    converter.main()


if __name__ == "__main__":
    main()
