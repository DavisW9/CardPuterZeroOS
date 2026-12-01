/* The smallest app: a title, two lines of text, Esc held to leave. The
 * same page as the Rust Hello in docs/sdk.md.
 *
 *   cc hello.c -I../../include -L<lib dir> -lgh0st_app -o hello
 *   printf 'down esc\nwait 800\nup esc\n' | ./hello --sim frames
 */
#include "gh0st_app.h"

static void title(void *user, gh0st_text *out) {
    (void)user;
    gh0st_text_set(out, GH0ST_LIT("Hello"));
}

static void draw(void *user, gh0st_ui *ui) {
    (void)user;
    gh0st_ui_heading(ui, GH0ST_LIT("Hello, CardputerZero"));
    gh0st_ui_text(ui, GH0ST_LIT("This page has the OS bars. Hold Esc to leave."));
}

static const gh0st_page_vtable hello = {
    .size = sizeof(gh0st_page_vtable),
    .title = title,
    .draw = draw,
};

int main(int argc, char **argv) {
    return gh0st_run_args(&hello, NULL, argc, argv);
}
