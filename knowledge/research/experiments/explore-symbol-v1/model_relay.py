"""Run the pinned Qwen deployment from the machine holding its credential."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys
from threading import Lock
import time
from urllib.error import HTTPError
from urllib.request import Request, urlopen

PINNED_ENDPOINT = "https://ws-ggy7lndhuw032knv.cn-beijing.maas.aliyuncs.com/compatible-mode/v1"
MODEL = "qwen4-max"


def load_credential(path):
    credential = json.loads(Path(path).read_text())
    if credential["base_url"].rstrip("/") != PINNED_ENDPOINT or not credential["api_key"]:
        raise ValueError("Expected the pinned Qwen deployment credential.")
    return credential


def complete(credential, payload):
    if payload.get("model") != MODEL:
        raise ValueError("Unexpected model.")
    request = Request(PINNED_ENDPOINT + "/chat/completions", json.dumps(payload).encode(), headers={
        "Authorization": f"Bearer {credential['api_key']}", "Content-Type": "application/json",
    })
    for attempt in range(3):
        try:
            with urlopen(request, timeout=120) as response:
                return json.load(response)
        except HTTPError as error:
            if attempt == 2 or error.code not in {429, 500, 502, 503, 504}:
                raise
            time.sleep(2 ** attempt)


def main():
    credential = load_credential(sys.argv[1])
    writer = Lock()

    def emit(row):
        line = json.dumps(row, ensure_ascii=False)
        if credential["api_key"] in line:
            raise RuntimeError("Credential echoed by upstream.")
        with writer:
            print(line, flush=True)

    def handle(row):
        try:
            result = complete(credential, row["payload"])
        except HTTPError as error:
            emit({"id": row["id"], "error": f"HTTP {error.code}"})
        except Exception as error:
            emit({"id": row["id"], "error": type(error).__name__})
        else:
            emit({"id": row["id"], "result": result})

    emit({"ready": True})
    with ThreadPoolExecutor(max_workers=3) as pool:
        for line in sys.stdin:
            pool.submit(handle, json.loads(line))


if __name__ == "__main__":
    main()
