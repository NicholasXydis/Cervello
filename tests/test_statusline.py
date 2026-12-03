import unittest

from cervello import statusline

FULL = {
    "context_window": {"used_percentage": 40.0, "context_window_size": 1000000},
    "rate_limits": {"five_hour": {"used_percentage": 12.4}, "seven_day": {"used_percentage": 55.0}},
}


class StatuslineTest(unittest.TestCase):
    def test_reading_keeps_context_and_both_usage_windows(self):
        found = statusline.reading(FULL, 5.0)
        self.assertEqual((found["context_tokens"], found["five_hour_percent"], found["seven_day_percent"]), (400000, 12.4, 55.0))

    def test_missing_fields_write_nothing(self):
        self.assertEqual(statusline.reading({"model": {"id": "x"}}, 5.0), {})

    def test_line_shows_sizes_and_the_guard_mark(self):
        self.assertEqual(statusline.line(statusline.reading(FULL, 5.0), True), "ctx 40% | 5h 12% | 7d 55% | guard on")


if __name__ == "__main__":
    unittest.main()
