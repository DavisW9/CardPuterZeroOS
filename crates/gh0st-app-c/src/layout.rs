//! The header's structs laid out as this crate's mirrors of them: each
//! size and offset, written as C11 static asserts and compiled against
//! `gh0st_app.h`. A field moved on one side alone fails here.

use crate::abi::{JobEventC, KeyC, PointerC, RectC, StepC, Str};
use crate::cx::DialogC;
use crate::page::VTable;
use crate::ui::{ItemC, KeyHintC, RowC};
use crate::widgets::ActionC;
use std::fmt::Write;
use std::mem::{offset_of, size_of};

macro_rules! layout {
    ($out:ident, $c:literal, $t:ty, [$($f:ident),* $(,)?]) => {
        writeln!($out, "_Static_assert(sizeof({}) == {}, \"sizeof {}\");", $c, size_of::<$t>(), $c)
            .ok();
        $(
            writeln!(
                $out,
                "_Static_assert(offsetof({}, {}) == {}, \"{}.{}\");",
                $c,
                stringify!($f),
                offset_of!($t, $f),
                $c,
                stringify!($f)
            )
            .ok();
        )*
    };
}

fn asserts() -> String {
    let mut c = String::from("#include <stddef.h>\n#include \"gh0st_app.h\"\n");
    layout!(c, "gh0st_str", Str, [ptr, len]);
    layout!(c, "gh0st_rect", RectC, [x, y, w, h]);
    layout!(c, "gh0st_key", KeyC, [kind, code]);
    layout!(c, "gh0st_step", StepC, [kind, n]);
    layout!(
        c,
        "gh0st_job_event",
        JobEventC,
        [kind, has_code, code, line]
    );
    layout!(
        c,
        "gh0st_pointer",
        PointerC,
        [
            kind, wheel, x, y, has_raw, raw, rect, fraction, from_x, from_y, touch
        ]
    );
    layout!(c, "gh0st_action", ActionC, [kind, index, delta]);
    layout!(
        c,
        "gh0st_key_hint",
        KeyHintC,
        [size, key, label, runs, command]
    );
    layout!(
        c,
        "gh0st_row",
        RowC,
        [
            size, kind, flags, label, value, icon, note, disabled, tone, level
        ]
    );
    layout!(
        c,
        "gh0st_item",
        ItemC,
        [size, label, note, icon, letter, tint, count, tag, tag_tone]
    );
    layout!(
        c,
        "gh0st_dialog",
        DialogC,
        [
            size,
            kind,
            flags,
            title,
            line,
            placeholder,
            value,
            yes,
            no,
            error,
            also
        ]
    );
    layout!(
        c,
        "gh0st_page_vtable",
        VTable,
        [
            size,
            destroy,
            title,
            draw,
            icon,
            context,
            about,
            status,
            bars,
            commands,
            typing,
            start,
            stop,
            covered,
            uncovered,
            front,
            key,
            back,
            command,
            answer,
            timer,
            job,
            ready,
            opened,
            network_changed,
            low_memory,
            locked,
            pointer,
        ]
    );
    c
}

#[test]
fn the_header_lays_out_as_the_mirrors() {
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src = std::env::temp_dir().join(format!("gh0st-layout-{}.c", std::process::id()));
    std::fs::write(&src, asserts()).unwrap();
    let out = std::process::Command::new(&cc)
        .args(["-std=c11", "-fsyntax-only", "-I"])
        .arg(dir.join("include"))
        .arg(&src)
        .output();
    std::fs::remove_file(&src).ok();
    let Ok(out) = out else {
        println!("skip: no {cc} to check the header's layout");
        return;
    };
    assert!(
        out.status.success(),
        "the header and the mirrors differ:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
