"""The smallest app: a title, two lines of text, Esc held to leave. The
same page as the Rust Hello in docs/sdk.md.

    printf 'down esc\nwait 800\nup esc\n' | python3 hello.py --sim frames
"""

import gh0st_app as g


class Hello(g.Page):
    def title(self) -> str:
        return "Hello"

    def draw(self, ui: g.Ui) -> None:
        ui.heading("Hello, CardputerZero")
        ui.text("This page has the OS bars. Hold Esc to leave.")


if __name__ == "__main__":
    raise SystemExit(g.run(Hello(), app_id="hello"))
