//! Harness coverage (#185) — the headless `Harness` feeds events, then
//! reads state and the element tree, on each GPUI-free base.
//!
//! Run: `cargo test -p gpui-forge-runtime --no-default-features
//! --features base-iced --test harness` (or `base-ratatui`). Under a
//! GPUI base the file compiles empty — the bases are mutually exclusive.

#[cfg(feature = "base-iced")]
mod iced {
    use gpui_forge_runtime::harness::iced::Harness;
    use serde_json::json;

    const DOC: &str = r#"forge: "1.0"
base: iced
state:
  name: string
  on: bool
  level: number
root:
  VStack:
  children:
    - TextInput:
      value: bind $name
    - Checkbox:
      checked: bind $on
    - Slider:
      value: bind $level
"#;

    #[test]
    fn feed_events_read_state() {
        let mut h = Harness::from_yaml(DOC).expect("doc parses");
        assert!(h.tree().contains("TextInput"), "tree: {}", h.tree());

        h.input("name", "Ada");
        h.toggle("on", true);
        h.slide("level", 0.5);
        assert_eq!(h.state()["name"], json!("Ada"));
        assert_eq!(h.state()["on"], json!(true));
        assert_eq!(h.state()["level"], json!(0.5));

        h.set_state(json!({"name": "Grace"}));
        assert_eq!(h.state()["name"], json!("Grace"));
    }

    #[test]
    fn bad_doc_reports_diagnostics() {
        let err = Harness::from_yaml("forge: \"1.0\"\nbase: iced\nroot: [unclosed\n");
        assert!(err.is_err());
    }

    #[test]
    fn error_channel_fires_on_error() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: iced
root:
  VStack:
  on error: oops()
  children:
    - Text: "hi"
"#,
        )
        .expect("doc parses");
        let log = h.hook_log();
        h.push_error("etag-7", "conflict");
        assert_eq!(log.borrow().as_slice(), ["oops(etag-7, conflict)"]);
    }

    #[test]
    fn unclaimed_error_reports() {
        let mut h = Harness::from_yaml(DOC).expect("doc parses");
        h.push_error("etag-7", "conflict");
        assert_eq!(h.view.take_errors(), ["error[etag-7]: conflict"]);
    }
}

#[cfg(feature = "base-ratatui")]
mod ratatui {
    use gpui_forge_runtime::harness::ratatui::Harness;
    use serde_json::json;

    const DOC: &str = r#"forge: "1.0"
base: ratatui
state:
  tab: number
root:
  VStack:
  children:
    - Tabs:
      titles: "one\ntwo"
      selected: $tab
"#;

    #[test]
    fn feed_keys_read_state_and_frame() {
        let mut h = Harness::from_yaml(DOC, 40, 10).expect("doc parses");
        assert!(h.tree().contains("Tabs"), "tree: {}", h.tree());
        h.key("Tab");
        let frame = h.text();
        assert!(frame.contains("one"), "frame: {frame}");
    }

    #[test]
    fn set_state_round_trips() {
        let mut h = Harness::from_yaml(DOC, 40, 10).expect("doc parses");
        h.set_state(json!({"tab": 1}));
        assert_eq!(h.state()["tab"], json!(1));
    }

    #[test]
    fn error_channel_fires_on_error() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
root:
  VStack:
  on error: oops()
  children:
    - Text:
      text: "hi"
"#,
            40,
            10,
        )
        .expect("doc parses");
        let log = h.hook_log();
        h.push_error("etag-7", "conflict");
        assert_eq!(log.borrow().as_slice(), ["oops(etag-7, conflict)"]);
    }

    /// #177 — `keymap:` mode groups gate the same key: `j` moves in
    /// `normal` mode and inserts in `insert` mode. `*` bindings fire in
    /// every mode, and unbound keys fall through to the focused widget.
    #[test]
    fn keymap_modes_gate_keys() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
state:
  mode: string
  src: text
keymap:
  mode: $mode
  normal:
    j: down()
    q: quit()
  insert:
    Esc: normal()
  "*":
    "Ctrl-s": save()
root:
  VStack:
  children:
    - CodeEditor:
      text: $src
"#,
            40,
            10,
        )
        .expect("doc parses");
        h.set_state(json!({"mode": "normal", "src": "x"}));
        let _ = h.text();
        h.key("Tab");
        let log = h.hook_log();
        // `j` hits the normal group — the focused editor never sees it.
        h.key("j");
        assert_eq!(log.borrow().as_slice(), ["down()"]);
        assert_eq!(h.state()["src"], json!("x"));
        // `*` fires regardless of mode.
        h.key("Ctrl-s");
        assert_eq!(log.borrow().as_slice(), ["down()", "save()"]);
        // In insert mode `j` falls through to the editor and types.
        // `set_state` resets the widget caches — draw a frame first so
        // the editor rebuilds, as the host loop would.
        h.set_state(json!({"mode": "insert", "src": "x"}));
        let _ = h.text();
        h.key("j");
        assert_eq!(h.state()["src"], json!("jx"));
        assert_eq!(log.borrow().len(), 2);
    }

    /// #186 — `menus:` accelerators fire in every keymap mode and the
    /// block round-trips through the YAML writer.
    #[test]
    fn menu_keys_fire_in_any_mode() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
state:
  mode: string
keymap:
  mode: $mode
  normal:
    j: down()
menus:
  File:
    - label: Save
      key: Ctrl-s
      call: save('buf')
    - "-"
    - menu: Recent
      items:
        - label: Reopen
          key: Ctrl-r
          call: reopen()
root:
  VStack:
  children:
    - Text:
      text: "hi"
"#,
            40,
            10,
        )
        .expect("doc parses");
        h.set_state(json!({"mode": "normal"}));
        let log = h.hook_log();
        h.key("Ctrl-s");
        h.key("Ctrl-r");
        assert_eq!(log.borrow().as_slice(), ["save(buf)", "reopen()"]);
        // And in insert mode too — menu keys ignore the active mode.
        h.set_state(json!({"mode": "insert"}));
        h.key("Ctrl-s");
        assert_eq!(log.borrow().last().map(String::as_str), Some("save(buf)"));
    }

    /// `menus:` without a `keymap:` — accelerators still fire. The keymap
    /// search must not gate the menu search.
    #[test]
    fn menu_keys_fire_without_keymap() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
menus:
  File:
    - label: Save
      key: Ctrl-s
      call: save('buf')
root:
  VStack:
  children:
    - Text:
      text: "hi"
"#,
            40,
            10,
        )
        .expect("doc parses");
        let log = h.hook_log();
        h.key("Ctrl-s");
        assert_eq!(log.borrow().as_slice(), ["save(buf)"]);
    }

    /// #178 — a bound `CodeEditor` edits through `Action`s: typed keys
    /// write the buffer back to `text` and fire `change`, arrows move the
    /// cursor and `Shift-<arrow>` extends the selection.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn code_editor_edits_and_fires_change() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
state:
  src: text
root:
  VStack:
  children:
    - CodeEditor:
      language: rust
      text: $src
      on change: edited()
"#,
            40,
            10,
        )
        .expect("doc parses");
        h.set_state(json!({"src": "fn main() {}"}));
        // Render once so the editor registers its focus zone.
        let _ = h.text();
        h.key("Tab"); // focus the editor
        let log = h.hook_log();
        h.key("x");
        assert_eq!(h.state()["src"], json!("xfn main() {}"));
        h.key("y");
        assert_eq!(h.state()["src"], json!("xyfn main() {}"));
        // An arrow moves the cursor without touching the buffer.
        h.key("Right");
        assert_eq!(h.state()["src"], json!("xyfn main() {}"));
        h.key("Backspace");
        assert_eq!(h.state()["src"], json!("xyn main() {}"));
        // The arrow is navigation — only the three edits fire `change`.
        assert_eq!(
            log.borrow().as_slice(),
            ["edited()", "edited()", "edited()"]
        );
    }

    /// #204 — `Text` `spans` style runs, `Block` `border-type` picks the
    /// glyph set, and `Diff` renders `from`/`to` through ratatui-diff.
    #[test]
    fn spans_border_type_and_diff_render() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
root:
  VStack:
  children:
    - Block:
      title: hi
      border-type: plain
      children:
        - Text:
          spans:
            - text: one
              color: red
            - text: two
              weight: bold
    - Diff:
      from: "a\nb\n"
      to: "a\nc\n"
"#,
            30,
            12,
        )
        .expect("doc parses");
        let frame = h.text();
        assert!(frame.contains("one"), "frame: {frame}");
        assert!(frame.contains("two"), "frame: {frame}");
        assert!(frame.contains("hi"), "frame: {frame}");
        assert!(frame.contains("@@"), "frame: {frame}");
    }

    /// #204 — a bound `hunk` takes arrows and writes the index back.
    #[test]
    fn diff_hunk_binding_moves() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
state:
  h: number
root:
  VStack:
  children:
    - Diff:
      patch: "@@ -1,2 +1,2 @@\n-a\n+b\n@@ -5,2 +5,2 @@\n-x\n+y\n"
      hunk: $h
"#,
            30,
            10,
        )
        .expect("doc parses");
        h.set_state(json!({"h": 0}));
        let _ = h.text();
        h.key("Tab");
        h.key("Down");
        assert_eq!(h.state()["h"], json!(1));
    }

    /// #213 — `mode: split` draws both sides, `stats` reserves the
    /// totals row, and a multi-file `patch` parses.
    #[test]
    fn diff_split_stats_and_multifile() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
root:
  Diff:
  mode: split
  stats: true
  patch: "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1 @@\n-old\n+new\ndiff --git a/b.txt b/b.txt\n--- a/b.txt\n+++ b/b.txt\n@@ -1 +1 @@\n-x\n+y\n"
"#,
            40,
            10,
        )
        .expect("doc parses");
        let frame = h.text();
        assert!(frame.contains("a.txt"), "file header: {frame}");
        assert!(frame.contains("new"), "new side: {frame}");
    }

    /// #213 — a malformed `patch` paints the parse error, not a panic.
    #[test]
    fn diff_bad_patch_shows_error() {
        let mut h = Harness::from_yaml(
            r#"forge: "1.0"
base: ratatui
root:
  Diff:
  patch: "this is not a diff"
"#,
            40,
            6,
        )
        .expect("doc parses");
        let frame = h.text();
        assert!(frame.contains("parse error"), "frame: {frame}");
    }
}
