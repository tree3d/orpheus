"""Runs YuE2 for Orpheus. The Rust server starts this when it is needed and stops it when it isn't.

`python worker.py download` fetches the model files. Started without a word, it reads one JSON request per line and
answers each with one line: {"ok": ...} or {"error": "why"}.
"""

import base64
import dataclasses
import functools
import io
import json
import os
import queue
import signal
import sys
import threading
import traceback
from pathlib import Path

MODELS = Path(os.environ.get("ORPHEUS_YUE2_MODELS") or Path(__file__).parent / "models")
# The versions Orpheus was tested with.
FILES = {
    "YuE2-3B": "29b3558dd46954a0cd9021dc76d5c91864a0f1c7",
    "YuE2-Vae": "9a94e1d0ea9f8087e98f77fa88df4a4068104d2a",
}
GIB = 2**30
# How YuE2 counts time.
TOKENS_PER_SECOND = 25
SAMPLE_RATE = 48000


def download():
    from huggingface_hub import snapshot_download

    for name, revision in FILES.items():
        snapshot_download(
            f"m-a-p/{name}",
            revision=revision,
            local_dir=MODELS / name,
            ignore_patterns=["assets/*", "examples/*", "*.whl"],
        )
    print(f"YuE2's model files are in {MODELS}")


def load():
    import torch
    from yue2 import YuE2Pipeline, cuda_graph, nar

    if not torch.cuda.is_available():
        raise RuntimeError("PyTorch can't use the GPU. Updating the NVIDIA driver usually fixes that.")

    if os.name == "nt":
        # PyTorch for Windows is always built without FlashAttention, but lists it, so YuE2 picks it and fails.
        start = cuda_graph.GraphAR.__init__

        def start_with_cudnn(self, *args, attention_backend="auto", **options):
            start(self, *args, attention_backend="cudnn" if attention_backend == "auto" else attention_backend, **options)

        cuda_graph.GraphAR.__init__ = start_with_cudnn
        # For the same reason, making the sound of a four-minute tune took 19 GB. In blocks it takes 9, just as fast.
        nar.synthesize = functools.partial(nar.synthesize, query_chunk_size=512)

    # What other programs have taken is not ours to plan with.
    free = torch.cuda.mem_get_info(0)[0] / GIB
    budget = min(float(os.environ.get("ORPHEUS_YUE2_MEMORY") or 24), free)
    return YuE2Pipeline.from_pretrained(
        str(MODELS / "YuE2-3B"),
        vae=str(MODELS / "YuE2-Vae"),
        device="cuda",
        memory_budget_gib=budget,
        # Below the 24 GB YuE2 is made for, the half of the model not in use waits in ordinary memory.
        offload_ar=budget < 23,
        local_files_only=True,
        progress=False,
    )


def draft(pipe, ask):
    plan = pipe.plan(ask["style"], ask["lyrics"], cot="full", seed=ask["seed"])
    return {"abc": plan.abc}


def record(pipe, ask):
    import numpy
    import soundfile
    from yue2.pipeline import SemanticResult
    from yue2.protocol import CODEC_OFFSET

    usual = pipe.generation_config.semantic
    # Room for a slightly slow performance and the last note's ring.
    longest = min(int((ask["seconds"] * 1.02 + 2) * TOKENS_PER_SECOND), usual.max_tokens)
    kept = ask["kept"][: longest - 1]
    left = longest - len(kept)
    sampling = dataclasses.replace(usual, min_tokens=min(left, max(0, usual.min_tokens - len(kept))), max_tokens=left)
    plan = pipe.plan(ask["style"], ask["lyrics"], abc=ask["abc"], cot="full", seed=ask["seed"])
    # `generate_semantic` can only start from the beginning. This is what it does, but going on from what was kept.
    before = plan.prefix + [token + CODEC_OFFSET for token in kept]
    composed, timing, unfinished = pipe._generate(before, sampling, ask["seed"], "semantic")
    tokens = kept + [int(token) - CODEC_OFFSET for token in composed]
    sound = pipe.decode(pipe.synthesize(SemanticResult(plan, tokens, timing, unfinished)))
    if unfinished:
        # It was still playing, so fade out instead of breaking off.
        fade = min(2 * SAMPLE_RATE, len(sound))
        sound[-fade:] *= numpy.linspace(1, 0, fade, dtype=sound.dtype)[:, None]
    flac = io.BytesIO()
    soundfile.write(flac, sound, SAMPLE_RATE, format="FLAC", subtype="PCM_24")
    return {"flac": base64.b64encode(flac.getvalue()).decode(), "tokens": tokens}


def listen(jobs, requests):
    for line in jobs:
        requests.put(json.loads(line))
    # The server has gone, so nobody wants the answer. Leave at once, even in the middle of a recording.
    os._exit(0)


def serve():
    # Ctrl+C reaches this process too, but the server decides when it ends.
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    # Jobs and answers get the pipes to themselves. Whatever libraries print joins the error output, and they find
    # nothing on standard input: on Windows, loading PyTorch hangs if it looks at a pipe another thread is reading.
    jobs = os.fdopen(os.dup(0), encoding="utf-8")
    answers = os.fdopen(os.dup(1), "w", encoding="utf-8")
    os.dup2(os.open(os.devnull, os.O_RDONLY), 0)
    os.dup2(2, 1)
    requests = queue.Queue()
    threading.Thread(target=listen, args=(jobs, requests), daemon=True).start()

    pipe = None
    while True:
        ask = requests.get()
        try:
            pipe = pipe or load()
            answer = {"ok": {"draft": draft, "record": record}[ask["do"]](pipe, ask)}
        except Exception as e:
            traceback.print_exc()
            full = type(e).__name__ == "OutOfMemoryError"
            answer = {"error": "the GPU ran out of memory. Close other programs that use it, or try a shorter tune" if full else str(e)}
        answers.write(json.dumps(answer) + "\n")
        answers.flush()


if __name__ == "__main__":
    download() if sys.argv[1:] == ["download"] else serve()
