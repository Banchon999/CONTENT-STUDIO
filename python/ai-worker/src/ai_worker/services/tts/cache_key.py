import hashlib
import json


def params_hash(text_norm: str, provider: str, voice: str, rate: str, pitch: str) -> str:
    """Identity of a synthesized clip: same inputs → reuse the existing audio asset."""
    blob = json.dumps([text_norm, provider, voice, rate, pitch], ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256(blob.encode("utf-8")).hexdigest()
