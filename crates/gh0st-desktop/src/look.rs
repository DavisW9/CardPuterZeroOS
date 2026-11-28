//! The desktop's look, made from the device's palette: labwc's theme and
//! title bar buttons, a GTK layer over Adwaita, foot's colours, and the
//! GSettings GTK apps read. Pure: it returns files, and the session writes
//! them into its runtime folder at each start, so a new palette shows the
//! next time the desktop opens.

use gh0st_ui::color::{Color, luminance, mix, to_rgb8};
use gh0st_ui::theme::{Palette, Syntax};

/// The theme's name, for labwc and GTK alike.
pub const THEME: &str = "Gh0st";
pub const UI_FONT: &str = "Inter";
pub const MONO_FONT: &str = "JetBrains Mono";
/// Points. At 720p on a TV across a room, 11 reads as a laptop's 10.
pub const FONT_SIZE: u32 = 11;
/// The cursor set GTK pulls in with Adwaita.
pub const CURSOR: &str = "Adwaita";
pub const CURSOR_SIZE: u32 = 24;

/// A file the session writes, relative to its runtime folder.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub path: String,
    pub body: String,
}

fn file(path: impl Into<String>, body: String) -> File {
    File {
        path: path.into(),
        body,
    }
}

/// `#rrggbb`.
pub fn hex(c: Color) -> String {
    let [r, g, b] = to_rgb8(c);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// `#rrggbbaa`.
fn hexa(c: Color, a: u8) -> String {
    format!("{}{a:02x}", hex(c))
}

/// `rrggbb`, as foot wants it.
fn bare(c: Color) -> String {
    hex(c)[1..].to_string()
}

/// A dark ground gets Adwaita's dark variant underneath our colours.
pub fn is_dark(p: &Palette) -> bool {
    luminance(p.bg) < 0.2
}

/// Every file of the look. `menu` is the root menu's apps.
pub fn files(p: &Palette, menu: &[crate::menu::Entry]) -> Vec<File> {
    let mut out = vec![
        file("labwc/rc.xml", rc_xml()),
        file("labwc/menu.xml", crate::menu::xml(menu)),
        file(format!("share/themes/{THEME}/labwc/themerc"), themerc(p)),
        file(format!("share/themes/{THEME}/gtk-3.0/gtk.css"), gtk_css(p)),
        file("etc/gtk-3.0/settings.ini", settings_ini(p)),
        file("etc/foot/foot.ini", foot_ini(p)),
        file(
            "share/gtksourceview-4/styles/gh0st.xml",
            sourceview_scheme(p),
        ),
    ];
    out.extend(buttons(p));
    out
}

/// labwc's settings: no shadows, a gap around snapped windows, and keys a
/// keyboard without a Super key can reach. Alt does what Super would.
pub fn rc_xml() -> String {
    let font = |place: &str| {
        format!(
            "    <font place=\"{place}\"><name>{UI_FONT}</name><size>{FONT_SIZE}</size>\
             <slant>normal</slant><weight>normal</weight></font>\n"
        )
    };
    let mut fonts = String::new();
    for place in [
        "ActiveWindow",
        "InactiveWindow",
        "MenuHeader",
        "MenuItem",
        "OnScreenDisplay",
    ] {
        fonts.push_str(&font(place));
    }
    let keys = KEYS
        .iter()
        .map(|(key, action)| format!("    <keybind key=\"{key}\">{action}</keybind>\n"))
        .collect::<String>();
    format!(
        r#"<?xml version="1.0"?>
<!-- Written by gh0st-desktop at each start. -->
<labwc_config>
  <core>
    <decoration>server</decoration>
    <gap>8</gap>
    <xwaylandPersistence>no</xwaylandPersistence>
  </core>
  <placement>
    <policy>automatic</policy>
  </placement>
  <theme>
    <name>{THEME}</name>
    <titlebar>
      <layout>:iconify,max,close</layout>
      <showTitle>yes</showTitle>
    </titlebar>
    <cornerRadius>8</cornerRadius>
    <keepBorder>yes</keepBorder>
    <dropShadows>no</dropShadows>
{fonts}  </theme>
  <windowSwitcher show="yes" preview="no" outlines="no">
    <fields>
      <field content="desktop_entry_name" width="30%" />
      <field content="title" width="70%" />
    </fields>
  </windowSwitcher>
  <focus>
    <followMouse>no</followMouse>
    <raiseOnFocus>no</raiseOnFocus>
  </focus>
  <snapping>
    <range>8</range>
    <topMaximize>yes</topMaximize>
  </snapping>
  <keyboard>
    <repeatRate>25</repeatRate>
    <repeatDelay>500</repeatDelay>
{keys}  </keyboard>
  <mouse>
    <default />
  </mouse>
</labwc_config>
"#
    )
}

/// The desktop's keys: Alt for the device keyboard, Super for one plugged in.
pub const KEYS: &[(&str, &str)] = &[
    ("A-Tab", "<action name=\"NextWindow\" />"),
    ("A-S-Tab", "<action name=\"PreviousWindow\" />"),
    ("A-F4", "<action name=\"Close\" />"),
    (
        "A-space",
        "<action name=\"ShowMenu\" menu=\"root-menu\" atCursor=\"no\" />",
    ),
    (
        "A-Return",
        "<action name=\"Execute\" command=\"/usr/bin/gh0st-desktop launch foot\" />",
    ),
    ("A-Up", "<action name=\"ToggleMaximize\" />"),
    ("A-Down", "<action name=\"Iconify\" />"),
    (
        "A-Left",
        "<action name=\"SnapToEdge\" direction=\"left\" />",
    ),
    (
        "A-Right",
        "<action name=\"SnapToEdge\" direction=\"right\" />",
    ),
    ("W-Up", "<action name=\"ToggleMaximize\" />"),
    ("W-Down", "<action name=\"Iconify\" />"),
    (
        "W-Left",
        "<action name=\"SnapToEdge\" direction=\"left\" />",
    ),
    (
        "W-Right",
        "<action name=\"SnapToEdge\" direction=\"right\" />",
    ),
    (
        "W-Return",
        "<action name=\"Execute\" command=\"/usr/bin/gh0st-desktop launch foot\" />",
    ),
];

/// Title bars on `surface`, the focused window ringed in the accent, menus
/// and the window switcher as the device draws its own rows.
pub fn themerc(p: &Palette) -> String {
    let rows = [
        ("border.width", "1".to_string()),
        ("window.titlebar.padding.width", "6".into()),
        ("window.titlebar.padding.height", "2".into()),
        ("window.active.border.color", hex(p.accent)),
        ("window.inactive.border.color", hex(p.border)),
        (
            "window.active.indicator.toggled-keybind.color",
            hex(p.warning),
        ),
        ("window.active.title.bg.color", hex(p.surface)),
        ("window.inactive.title.bg.color", hex(p.bg)),
        ("window.active.label.text.color", hex(p.fg)),
        ("window.inactive.label.text.color", hex(p.muted)),
        ("window.label.text.justify", "left".into()),
        ("window.button.width", "28".into()),
        ("window.button.height", "24".into()),
        ("window.button.spacing", "2".into()),
        ("window.button.hover.bg.corner-radius", "6".into()),
        ("window.active.button.unpressed.image.color", hex(p.soft())),
        ("window.inactive.button.unpressed.image.color", hex(p.muted)),
        ("window.active.shadow.size", "0".into()),
        ("window.inactive.shadow.size", "0".into()),
        ("menu.width.min", "180".into()),
        ("menu.width.max", "320".into()),
        ("menu.border.width", "1".into()),
        ("menu.border.color", hex(p.border)),
        ("menu.items.bg.color", hex(p.surface)),
        ("menu.items.text.color", hex(p.fg)),
        ("menu.items.active.bg.color", hex(p.accent)),
        ("menu.items.active.text.color", hex(p.accent_fg)),
        ("menu.items.padding.x", "12".into()),
        ("menu.items.padding.y", "6".into()),
        ("menu.separator.width", "1".into()),
        ("menu.separator.padding.width", "8".into()),
        ("menu.separator.padding.height", "4".into()),
        ("menu.separator.color", hex(p.border)),
        ("menu.title.bg.color", hex(p.bg)),
        ("menu.title.text.color", hex(p.muted)),
        ("menu.title.text.justify", "left".into()),
        ("osd.bg.color", hex(p.surface)),
        ("osd.border.color", hex(p.border)),
        ("osd.border.width", "1".into()),
        ("osd.label.text.color", hex(p.fg)),
        ("osd.window-switcher.width", "520".into()),
        ("osd.window-switcher.padding", "6".into()),
        ("osd.window-switcher.item.padding.x", "10".into()),
        ("osd.window-switcher.item.padding.y", "6".into()),
        ("osd.window-switcher.item.active.border.width", "2".into()),
        ("snapping.overlay.region.bg.color", hexa(p.accent, 0x40)),
        ("snapping.overlay.edge.bg.color", hexa(p.accent, 0x40)),
        ("snapping.overlay.region.border.width", "0".into()),
        ("snapping.overlay.edge.border.width", "0".into()),
    ];
    let mut s = format!(
        "# {THEME}, from the palette {}. Written by gh0st-desktop.\n",
        p.name
    );
    for (k, v) in rows {
        s.push_str(&format!("{k}: {v}\n"));
    }
    s
}

/// labwc's title bar buttons, drawn with the device's own icons: each in
/// four states, the close button red under the pointer.
pub fn buttons(p: &Palette) -> Vec<File> {
    let icons = [
        ("close", ICON_CLOSE, p.critical),
        ("max", ICON_MAX, p.fg),
        ("max_toggled", ICON_RESTORE, p.fg),
        ("iconify", ICON_ICONIFY, p.fg),
    ];
    let mut out = Vec::new();
    for (name, svg, hover) in icons {
        for (state, colour) in [
            ("active", p.soft()),
            ("inactive", p.muted),
            ("hover-active", hover),
            ("hover-inactive", hover),
        ] {
            let file_name = match state.strip_prefix("hover-") {
                Some(rest) => format!("{name}_hover-{rest}.svg"),
                None => format!("{name}-{state}.svg"),
            };
            out.push(file(
                format!("share/themes/{THEME}/labwc/{file_name}"),
                button_svg(svg, colour),
            ));
        }
    }
    out
}

const ICON_CLOSE: &str = include_str!("../../../assets/icons/x.svg");
const ICON_MAX: &str = include_str!("../../../assets/icons/maximize.svg");
const ICON_RESTORE: &str = include_str!("../../../assets/icons/minimize.svg");
const ICON_ICONIFY: &str = include_str!("../../../assets/icons/minus.svg");

/// A Lucide icon in one colour, with room around it: labwc draws a button
/// icon across the whole button.
fn button_svg(svg: &str, c: Color) -> String {
    svg.replace("currentColor", &hex(c))
        .replace("viewBox=\"0 0 24 24\"", "viewBox=\"-7 -7 38 38\"")
}

/// GTK apps on Adwaita, with the palette over the parts that carry the
/// look: grounds, text, selection, focus and the "on" states.
pub fn gtk_css(p: &Palette) -> String {
    let base = if is_dark(p) {
        "gtk-contained-dark.css"
    } else {
        "gtk-contained.css"
    };
    let hover = mix(p.surface, p.fg, 24);
    format!(
        r#"/* {THEME}, from the palette {name}. Written by gh0st-desktop. */
@import url("resource:///org/gtk/libgtk/theme/Adwaita/{base}");

@define-color theme_bg_color {bg};
@define-color theme_fg_color {fg};
@define-color theme_base_color {surface};
@define-color theme_text_color {fg};
@define-color theme_selected_bg_color {accent};
@define-color theme_selected_fg_color {accent_fg};
@define-color borders {border};

window, .background {{ background-color: {bg}; color: {fg}; }}
headerbar, .titlebar, menubar, toolbar, .toolbar, .inline-toolbar, statusbar {{
  background-color: {surface}; background-image: none; color: {fg};
  border-color: {border}; box-shadow: none;
}}
.view, textview text, iconview, treeview.view, entry, spinbutton, list, row {{
  background-color: {surface}; color: {fg};
}}
entry, spinbutton, button, combobox button, frame > border, scrolledwindow.frame {{
  border-color: {border};
}}
button, combobox button {{ background-image: none; background-color: {surface}; color: {fg}; box-shadow: none; text-shadow: none; }}
button:hover, combobox button:hover, menubar > menuitem:hover {{ background-color: {hover}; }}
menu, .menu, .context-menu, popover, popover.background, tooltip, tooltip.background {{
  background-color: {surface}; color: {fg}; border-color: {border};
}}
menu menuitem:hover, .menu menuitem:hover, modelbutton.flat:hover {{
  background-color: {accent}; color: {accent_fg};
}}
selection, *:selected, row:selected, .view:selected, treeview.view:selected,
textview text selection, entry selection, flowboxchild:selected {{
  background-color: {accent}; color: {accent_fg};
}}
check:checked, radio:checked, switch:checked, button.suggested-action,
progressbar progress, scale highlight, levelbar block.filled {{
  background-image: none; background-color: {accent}; color: {accent_fg}; border-color: {accent};
}}
*:focus {{ outline-color: {accent}; }}
entry:focus {{ border-color: {accent}; box-shadow: none; }}
scrollbar slider {{ background-color: {muted}; }}
label.dim-label, .dim-label {{ color: {muted}; }}

/* An unfocused window keeps its colours: Adwaita's backdrop rules are
   more specific than the ones above. */
window:backdrop, .background:backdrop {{ background-color: {bg}; }}
headerbar:backdrop, .titlebar:backdrop, menubar:backdrop, toolbar:backdrop,
.toolbar:backdrop, .inline-toolbar:backdrop, statusbar:backdrop {{
  background-color: {surface}; background-image: none; border-color: {border};
}}
.view:backdrop, textview text:backdrop, iconview:backdrop, treeview.view:backdrop,
entry:backdrop, spinbutton:backdrop, list:backdrop, row:backdrop,
button:backdrop, combobox button:backdrop {{
  background-color: {surface}; background-image: none; border-color: {border};
}}
selection:backdrop, *:selected:backdrop, row:selected:backdrop, .view:selected:backdrop,
treeview.view:selected:backdrop, iconview:selected:backdrop, flowboxchild:selected:backdrop {{
  background-color: {border}; color: {fg};
}}
"#,
        name = p.name,
        bg = hex(p.bg),
        fg = hex(p.fg),
        surface = hex(p.surface),
        border = hex(p.border),
        accent = hex(p.accent),
        accent_fg = hex(p.accent_fg),
        muted = hex(p.muted),
        hover = hex(hover),
    )
}

/// GTK's own settings. GSettings carries the same names for apps that read
/// it (`gsettings`, below).
pub fn settings_ini(p: &Palette) -> String {
    format!(
        "[Settings]\n\
         gtk-theme-name={THEME}\n\
         gtk-icon-theme-name=Adwaita\n\
         gtk-font-name={UI_FONT} {FONT_SIZE}\n\
         gtk-cursor-theme-name={CURSOR}\n\
         gtk-cursor-theme-size={CURSOR_SIZE}\n\
         gtk-cursor-blink=false\n\
         gtk-enable-animations=false\n\
         gtk-application-prefer-dark-theme={}\n",
        is_dark(p)
    )
}

/// The keys GTK on Wayland reads from GSettings, which win over
/// settings.ini there. A blinking caret wakes the app twice a second.
pub fn gsettings(p: &Palette) -> Vec<(&'static str, String)> {
    let scheme = if is_dark(p) { "prefer-dark" } else { "default" };
    vec![
        ("gtk-theme", format!("'{THEME}'")),
        ("icon-theme", "'Adwaita'".into()),
        ("cursor-theme", format!("'{CURSOR}'")),
        ("cursor-size", CURSOR_SIZE.to_string()),
        ("font-name", format!("'{UI_FONT} {FONT_SIZE}'")),
        ("document-font-name", format!("'{UI_FONT} {FONT_SIZE}'")),
        ("monospace-font-name", format!("'{MONO_FONT} {FONT_SIZE}'")),
        ("cursor-blink", "false".into()),
        ("enable-animations", "false".into()),
        ("color-scheme", format!("'{scheme}'")),
    ]
}

/// The GSettings group those keys live in, as a keyfile names it.
pub const GSETTINGS_GROUP: &str = "org/gnome/desktop/interface";

/// Sets `keys` in `group` of a GLib keyfile, keeping every other line, so
/// what apps saved there stays. A missing group is added at the end. With
/// `replace` false a key already there keeps its value: a default the user
/// can change.
pub fn merge_keyfile(text: &str, group: &str, keys: &[(&str, String)], replace: bool) -> String {
    let header = format!("[{group}]");
    let mut out: Vec<String> = Vec::new();
    let mut in_group = false;
    let mut seen_group = false;
    let mut done: Vec<&str> = Vec::new();
    let flush = |out: &mut Vec<String>, done: &mut Vec<&str>| {
        for (k, v) in keys {
            if !done.contains(k) {
                out.push(format!("{k}={v}"));
            }
        }
    };
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if in_group {
                flush(&mut out, &mut done);
                done = keys.iter().map(|(k, _)| *k).collect();
            }
            in_group = t == header;
            seen_group |= in_group;
            out.push(line.to_string());
            continue;
        }
        if in_group
            && let Some((k, _)) = t.split_once('=')
            && let Some((key, v)) = keys.iter().find(|(key, _)| *key == k.trim())
        {
            if replace {
                out.push(format!("{key}={v}"));
            } else {
                out.push(line.to_string());
            }
            done.push(*key);
            continue;
        }
        out.push(line.to_string());
    }
    if in_group {
        flush(&mut out, &mut done);
    } else if !seen_group {
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(header);
        flush(&mut out, &mut done);
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Mousepad's GSettings group, and its scheme as a default the user can
/// change in its preferences.
pub const MOUSEPAD_GROUP: &str = "org/xfce/mousepad/preferences/view";

pub fn mousepad_defaults() -> Vec<(&'static str, String)> {
    vec![("color-scheme", "'gh0st'".into())]
}

/// A GtkSourceView scheme in the colours the Text app highlights with, for
/// Mousepad and any editor on GtkSourceView 4.
pub fn sourceview_scheme(p: &Palette) -> String {
    let s = |role| hex(p.syntax(role));
    let rows: Vec<(&str, String)> = vec![
        (
            "text",
            format!("foreground=\"{}\" background=\"{}\"", hex(p.fg), hex(p.bg)),
        ),
        (
            "selection",
            format!(
                "foreground=\"{}\" background=\"{}\"",
                hex(p.accent_fg),
                hex(p.accent)
            ),
        ),
        (
            "selection-unfocused",
            format!(
                "foreground=\"{}\" background=\"{}\"",
                hex(p.fg),
                hex(p.border)
            ),
        ),
        ("cursor", format!("foreground=\"{}\"", hex(p.accent))),
        ("current-line", format!("background=\"{}\"", hex(p.surface))),
        (
            "line-numbers",
            format!(
                "foreground=\"{}\" background=\"{}\"",
                hex(p.muted),
                hex(p.bg)
            ),
        ),
        (
            "current-line-number",
            format!(
                "foreground=\"{}\" background=\"{}\"",
                hex(p.fg),
                hex(p.surface)
            ),
        ),
        (
            "bracket-match",
            format!("foreground=\"{}\" bold=\"true\"", hex(p.accent)),
        ),
        (
            "search-match",
            format!(
                "foreground=\"{}\" background=\"{}\"",
                hex(p.bg),
                hex(p.warning)
            ),
        ),
        ("draw-spaces", format!("foreground=\"{}\"", hex(p.border))),
        ("right-margin", format!("foreground=\"{}\"", hex(p.border))),
        (
            "def:comment",
            format!("foreground=\"{}\" italic=\"true\"", s(Syntax::Comment)),
        ),
        (
            "def:string",
            format!("foreground=\"{}\"", s(Syntax::String)),
        ),
        (
            "def:special-char",
            format!("foreground=\"{}\"", s(Syntax::Number)),
        ),
        (
            "def:keyword",
            format!("foreground=\"{}\"", s(Syntax::Keyword)),
        ),
        (
            "def:statement",
            format!("foreground=\"{}\"", s(Syntax::Keyword)),
        ),
        ("def:type", format!("foreground=\"{}\"", s(Syntax::Type))),
        (
            "def:number",
            format!("foreground=\"{}\"", s(Syntax::Number)),
        ),
        (
            "def:constant",
            format!("foreground=\"{}\"", s(Syntax::Number)),
        ),
        (
            "def:boolean",
            format!("foreground=\"{}\"", s(Syntax::Number)),
        ),
        (
            "def:function",
            format!("foreground=\"{}\"", s(Syntax::Func)),
        ),
        (
            "def:operator",
            format!("foreground=\"{}\"", s(Syntax::Punct)),
        ),
        (
            "def:preprocessor",
            format!("foreground=\"{}\"", s(Syntax::Attr)),
        ),
        (
            "def:heading",
            format!("foreground=\"{}\" bold=\"true\"", s(Syntax::Heading)),
        ),
        ("def:emphasis", "italic=\"true\"".into()),
        ("def:strong-emphasis", "bold=\"true\"".into()),
        ("def:link-text", format!("foreground=\"{}\"", hex(p.accent))),
        (
            "def:error",
            format!("foreground=\"{}\" underline=\"error\"", hex(p.critical)),
        ),
        (
            "def:note",
            format!("foreground=\"{}\" bold=\"true\"", hex(p.warning)),
        ),
        (
            "diff:added-line",
            format!("foreground=\"{}\"", s(Syntax::Added)),
        ),
        (
            "diff:removed-line",
            format!("foreground=\"{}\"", s(Syntax::Removed)),
        ),
    ];
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!-- Written by gh0st-desktop at each start. -->\n\
         <style-scheme id=\"gh0st\" name=\"{THEME}\" version=\"1.0\">\n\
         \x20 <description>From the palette {}.</description>\n",
        crate::menu::escape(p.name)
    );
    for (name, attrs) in rows {
        out.push_str(&format!("  <style name=\"{name}\" {attrs}/>\n"));
    }
    out.push_str("</style-scheme>\n");
    out
}

/// The terminal in the device's terminal colours.
pub fn foot_ini(p: &Palette) -> String {
    let mut s = format!(
        "# {THEME}, from the palette {}. Written by gh0st-desktop.\n\
         [main]\n\
         font={MONO_FONT}:size={FONT_SIZE}\n\
         pad=8x6\n\
         \n\
         [cursor]\n\
         blink=no\n\
         \n\
         [colors]\n\
         background={}\n\
         foreground={}\n\
         selection-background={}\n\
         selection-foreground={}\n",
        p.name,
        bare(p.bg),
        bare(p.fg),
        bare(p.accent),
        bare(p.accent_fg),
    );
    for (i, c) in p.ansi.iter().enumerate() {
        let key = if i < 8 {
            format!("regular{i}")
        } else {
            format!("bright{}", i - 8)
        };
        s.push_str(&format!("{key}={}\n", bare(*c)));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use gh0st_ui::theme::{MINT, PAPER};

    #[test]
    fn colours_come_from_the_palette() {
        let t = themerc(&MINT);
        assert!(t.contains(&format!("window.active.border.color: {}", hex(MINT.accent))));
        assert!(t.contains(&format!("menu.items.active.bg.color: {}", hex(MINT.accent))));
        assert!(t.contains(&format!(
            "window.active.title.bg.color: {}",
            hex(MINT.surface)
        )));
        assert!(foot_ini(&MINT).contains(&format!("background={}", bare(MINT.bg))));
        assert!(foot_ini(&MINT).contains("bright7="));
    }

    #[test]
    fn dark_and_light_pick_adwaitas_variant() {
        assert!(is_dark(&MINT));
        assert!(!is_dark(&PAPER));
        assert!(gtk_css(&MINT).contains("gtk-contained-dark.css"));
        assert!(gtk_css(&PAPER).contains("gtk-contained.css\""));
        assert!(settings_ini(&PAPER).contains("prefer-dark-theme=false"));
    }

    #[test]
    fn every_button_has_four_states_in_one_colour() {
        let b = buttons(&MINT);
        assert_eq!(b.len(), 16);
        let close = b
            .iter()
            .find(|f| f.path.ends_with("/close_hover-active.svg"))
            .expect("close hover");
        assert!(close.body.contains(&hex(MINT.critical)));
        assert!(!close.body.contains("currentColor"));
        assert!(
            b.iter()
                .any(|f| f.path.ends_with("/max_toggled-inactive.svg"))
        );
    }

    #[test]
    fn rc_xml_names_the_theme_and_binds_alt() {
        let rc = rc_xml();
        assert!(rc.contains("<name>Gh0st</name>"));
        assert!(rc.contains("<keybind key=\"A-Tab\">"));
        assert!(rc.contains("<layout>:iconify,max,close</layout>"));
        assert_eq!(rc.matches("<keybind ").count(), KEYS.len());
        assert_eq!(rc.matches("<font ").count(), 5);
    }

    #[test]
    fn keyfile_merge_keeps_other_lines() {
        let keys = vec![
            ("gtk-theme", "'Gh0st'".to_string()),
            ("cursor-blink", "false".to_string()),
        ];
        let before = "[org/gnome/gnumeric]\nzoom=1.5\n\n[org/gnome/desktop/interface]\ngtk-theme='Adwaita'\nclock-format='24h'\n";
        let after = merge_keyfile(before, GSETTINGS_GROUP, &keys, true);
        assert!(after.contains("zoom=1.5"));
        assert!(after.contains("clock-format='24h'"));
        assert!(after.contains("gtk-theme='Gh0st'"));
        assert!(!after.contains("'Adwaita'"));
        assert_eq!(after.matches("cursor-blink=false").count(), 1);
        assert_eq!(merge_keyfile(&after, GSETTINGS_GROUP, &keys, true), after);
    }

    #[test]
    fn a_default_keeps_what_the_user_picked() {
        let before = "[org/xfce/mousepad/preferences/view]\ncolor-scheme='oblivion'\n";
        let after = merge_keyfile(before, MOUSEPAD_GROUP, &mousepad_defaults(), false);
        assert_eq!(after, before);
        let fresh = merge_keyfile("", MOUSEPAD_GROUP, &mousepad_defaults(), false);
        assert!(fresh.contains("color-scheme='gh0st'"));
    }

    #[test]
    fn the_editor_scheme_uses_the_text_apps_colours() {
        let x = sourceview_scheme(&MINT);
        assert!(x.contains("id=\"gh0st\""));
        let kw = format!(
            "<style name=\"def:keyword\" foreground=\"{}\"/>",
            hex(MINT.syntax(Syntax::Keyword))
        );
        assert!(x.contains(&kw));
        assert!(x.contains(&format!("background=\"{}\"", hex(MINT.bg))));
        assert!(
            files(&MINT, &[])
                .iter()
                .any(|f| f.path == "share/gtksourceview-4/styles/gh0st.xml")
        );
    }

    #[test]
    fn keyfile_merge_adds_a_missing_group() {
        let keys = vec![("gtk-theme", "'Gh0st'".to_string())];
        let after = merge_keyfile("[other]\na=1\n", GSETTINGS_GROUP, &keys, true);
        assert_eq!(
            after,
            "[other]\na=1\n\n[org/gnome/desktop/interface]\ngtk-theme='Gh0st'\n"
        );
        assert_eq!(
            merge_keyfile("", GSETTINGS_GROUP, &keys, true),
            "[org/gnome/desktop/interface]\ngtk-theme='Gh0st'\n"
        );
    }

    #[test]
    fn keyfile_merge_fills_keys_before_the_next_group() {
        let keys = vec![("cursor-blink", "false".to_string())];
        let before = "[org/gnome/desktop/interface]\na=1\n[next]\nb=2\n";
        let after = merge_keyfile(before, GSETTINGS_GROUP, &keys, true);
        assert_eq!(
            after,
            "[org/gnome/desktop/interface]\na=1\ncursor-blink=false\n[next]\nb=2\n"
        );
    }
}
