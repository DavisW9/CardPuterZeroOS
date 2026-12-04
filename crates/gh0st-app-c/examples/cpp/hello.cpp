// The smallest app: a title, two lines of text, Esc held to leave. The
// same page as the Rust Hello in docs/sdk.md.
//
//   c++ -std=c++17 hello.cpp -I../../include -L<lib dir> -lgh0st_app -o hello
//   printf 'down esc\nwait 800\nup esc\n' | ./hello --sim frames
#include "gh0st_app.hpp"

struct Hello : gh0st::Page {
    std::string_view title() const override { return "Hello"; }

    void draw(gh0st::Ui &ui) const override {
        ui.heading("Hello, CardputerZero");
        ui.text("This page has the OS bars. Hold Esc to leave.");
    }
};

int main(int argc, char **argv) {
    return gh0st::run(std::make_unique<Hello>(), argc, argv);
}
