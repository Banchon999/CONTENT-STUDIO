from ai_worker.services.tts.normalize_th import normalize, number_to_thai


def test_numbers_are_read_in_thai_in_place():
    assert normalize("มี 60 คน", {}) == "มี หกสิบ คน"


def test_thai_number_reading_rules():
    assert normalize("21 101 1,000", {}) == "ยี่สิบเอ็ด หนึ่งร้อยเอ็ด หนึ่งพัน"
    assert number_to_thai(0) == "ศูนย์"
    assert number_to_thai(1) == "หนึ่ง"
    assert number_to_thai(11) == "สิบเอ็ด"
    assert number_to_thai(20) == "ยี่สิบ"
    assert number_to_thai(1_250) == "หนึ่งพันสองร้อยห้าสิบ"
    assert number_to_thai(1_000_001) == "หนึ่งล้านเอ็ด"
    assert number_to_thai(21_000_000) == "ยี่สิบเอ็ดล้าน"


def test_decimals_and_percent():
    assert normalize("ลด 2.5%", {}) == "ลด สองจุดห้าเปอร์เซ็นต์"


def test_lexicon_replaces_whole_words():
    assert normalize("ใช้ TikTok", {"TikTok": "ติ๊กต็อก"}) == "ใช้ ติ๊กต็อก"
    assert normalize("TikTokers", {"TikTok": "ติ๊กต็อก"}) == "TikTokers"


def test_numbers_glued_to_thai_letters_are_read_whole():
    assert normalize("ราคา1,250บาท", {}) == "ราคาหนึ่งพันสองร้อยห้าสิบบาท"
    assert normalize("ลด50%", {}) == "ลดห้าสิบเปอร์เซ็นต์"


def test_thai_lexicon_keys_do_not_match_inside_longer_words():
    assert normalize("กรุงเทพ", {"กร": "กอน"}) == "กรุงเทพ"
    assert normalize("ไป กร ด้วย", {"กร": "กอน"}) == "ไป กอน ด้วย"
