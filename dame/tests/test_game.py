import json
import unittest

from dame.game import is_game_request, parse_game, run_game


def sample_game() -> str:
    return json.dumps(
        {
            "title": "The Brass Moon",
            "opening": "A clockwork moon rises.",
            "start": "gate",
            "scenes": {
                "gate": {
                    "text": "Two doors wait.",
                    "choices": [
                        {"label": "Take the gold door", "next": "gold"},
                        {"label": "Take the black door", "next": "black"},
                    ],
                },
                "gold": {"text": "You find the dawn.", "choices": []},
                "black": {"text": "You befriend the night.", "choices": []},
            },
        }
    )


class GameRequestTests(unittest.TestCase):
    def test_requested_phrases_start_games(self):
        for phrase in (
            "game",
            "play game",
            "Dame play game!",
            "Dame lets play",
            "Dame let's play",
            "Dame do you want to play a game?",
        ):
            with self.subTest(phrase=phrase):
                self.assertTrue(is_game_request(phrase))

    def test_unrelated_game_discussion_does_not_start_game(self):
        self.assertFalse(is_game_request("explain how the game works"))


class GameValidationTests(unittest.TestCase):
    def test_parses_valid_game_and_markdown_json_fence(self):
        game = parse_game(f"```json\n{sample_game()}\n```")
        self.assertEqual(game.title, "The Brass Moon")
        self.assertEqual(len(game.scenes), 3)

    def test_rejects_missing_choice_target(self):
        raw = json.loads(sample_game())
        raw["scenes"]["gate"]["choices"][0]["next"] = "nowhere"
        with self.assertRaisesRegex(ValueError, "missing scene"):
            parse_game(json.dumps(raw))

    def test_runs_choices_without_executing_generated_code(self):
        output = []
        answers = iter(["0", "nope", "2"])
        game = parse_game(sample_game())
        run_game(game, read=lambda _prompt: next(answers), write=output.append)
        self.assertEqual(
            sum("numbered paths" in line for line in output),
            2,
        )
        self.assertTrue(any("befriend the night" in line for line in output))
        self.assertEqual(output[-1], "\n— The End —")


if __name__ == "__main__":
    unittest.main()
