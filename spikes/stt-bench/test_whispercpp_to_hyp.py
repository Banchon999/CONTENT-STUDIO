from whispercpp_to_hyp import convert

SAMPLE = {
    "transcription": [
        {
            "offsets": {"from": 0, "to": 1500},
            "text": "ปู่ที่",
            "tokens": [
                {"text": "[_BEG_]", "offsets": {"from": 0, "to": 0}},
                {"text": "ปู่", "offsets": {"from": 120, "to": 640}},
                {"text": "ที่", "offsets": {"from": 640, "to": 1010}},
                {"text": "[_TT_75]", "offsets": {"from": 1500, "to": 1500}},
            ],
        }
    ]
}


def test_tokens_become_words_in_seconds_and_specials_are_dropped():
    assert convert(SAMPLE) == [
        {"text": "ปู่", "start": 0.12, "end": 0.64},
        {"text": "ที่", "start": 0.64, "end": 1.01},
    ]
