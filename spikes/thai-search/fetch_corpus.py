"""Download a Thai Wikipedia sample (CC BY-SA) for the search benchmark. Not committed to git.

usage: python spikes/thai-search/fetch_corpus.py [N=10000]  -> spikes/thai-search/corpus.jsonl
"""

import json
import sys
import time
import urllib.request
from pathlib import Path

N = int(sys.argv[1]) if len(sys.argv) > 1 else 10_000
URL = "https://datasets-server.huggingface.co/rows?dataset=wikimedia%2Fwikipedia&config=20231101.th&split=train&offset={o}&length=100"
out = Path(__file__).with_name("corpus.jsonl")

with out.open("w", encoding="utf-8") as f:
    got, offset = 0, 0
    while got < N:
        for attempt in range(5):
            try:
                req = urllib.request.Request(URL.format(o=offset), headers={"User-Agent": "acs-search-bench/0.1"})
                rows = json.load(urllib.request.urlopen(req, timeout=60))["rows"]
                break
            except Exception as e:  # rate limit / transient
                time.sleep(2 ** attempt)
        else:
            sys.exit(f"failed at offset {offset}: {e}")
        for r in rows:
            text = r["row"]["text"].strip()
            if len(text) < 200:
                continue
            f.write(json.dumps({"id": got, "title": r["row"]["title"], "text": text[:3000]}, ensure_ascii=False) + "\n")
            got += 1
            if got >= N:
                break
        offset += 100
print(f"wrote {got} docs to {out}")
