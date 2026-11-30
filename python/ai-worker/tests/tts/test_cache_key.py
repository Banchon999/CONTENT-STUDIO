from ai_worker.services.tts.cache_key import params_hash


def test_same_inputs_same_key():
    a = params_hash("ก", "edge", "th-TH-PremwadeeNeural", "+0%", "+0Hz")
    assert a == params_hash("ก", "edge", "th-TH-PremwadeeNeural", "+0%", "+0Hz")
    assert len(a) == 64


def test_any_input_change_changes_key():
    base = ("ก", "edge", "v1", "+0%", "+0Hz")
    for i, changed in enumerate(["ข", "azure", "v2", "+10%", "+5Hz"]):
        args = list(base)
        args[i] = changed
        assert params_hash(*args) != params_hash(*base)


def test_volume_is_part_of_the_key():
    assert params_hash("ก", "edge", "v", "+0%", "+0Hz", "+0%") != params_hash("ก", "edge", "v", "+0%", "+0Hz", "+20%")
