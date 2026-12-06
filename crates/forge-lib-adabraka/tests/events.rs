//! Live interaction tests — `adabraka.*` elements inside a real window.
//!
//! Covers the two paths the review flagged: the catalog renders on the
//! gpui-kit base, and a bound-value push into `Input` stays silent (the
//! `on change:` hook must not echo a programmatic `set_value`).

// See gpui-forge-runtime/tests/render.rs — no live App on macOS worker threads.
#![cfg(not(target_os = "macos"))]

use forge_lib_adabraka::Adabraka;
use gpui::{TestAppContext, VisualTestContext, px, size};
use gpui_forge_runtime::base::{BASE_ID, kit};
use gpui_forge_runtime::check;
use gpui_forge_runtime::render::ForgeView;
use std::cell::RefCell;
use std::rc::Rc;

const WIDGETS: &str = r##"forge: "1.0"
base: gpui-kit
use:
  adabraka: adabraka

root:
  VStack:
  children:
    - adabraka.Button:
      label: "Go"
    - adabraka.Input:
      placeholder: "type…"
      value: $q
    - adabraka.Checkbox:
      label: "a checkbox"
      checked: $check
    - adabraka.Switch:
      checked: $sw
    - adabraka.Select:
      options: "one\ntwo\nthree"
      value: $sel
      placeholder: "pick one"
    - adabraka.Calendar:
      value: $cal
    - adabraka.DatePicker:
      placeholder: "pick a date"
      value: $picked
    - adabraka.ColorPicker:
      value: $paint
      colors: ["#ef4444", "#3b82f6"]
    - adabraka.HoverCard:
      children:
        - adabraka.Button#trigger:
          label: "hover"
        - Text: "card body"
    - adabraka.Sheet:
      open: $sh
      title: "a Sheet"
      children:
        - adabraka.Button#footer:
          label: "close"
    - adabraka.BottomSheet:
      open: $bs
      title: "a BottomSheet"
      children:
        - adabraka.Button#actions:
          label: "ok"
    - adabraka.AlertDialog:
      open: $ad
      title: "sure?"
    - adabraka.Popover:
      label: "open"
      children:
        - Text: "body"
    - adabraka.ContextMenu:
      open: $cm
      x: 10
      y: 10
      children:
        - adabraka.ContextMenuItem:
          label: "cut"
    - adabraka.PopoverMenu:
      open: $pm
      x: 10
      y: 40
      children:
        - adabraka.PopoverMenuItem:
          label: "one"
    - adabraka.CommandPalette:
      open: $cp
      children:
        - adabraka.CommandItem:
          label: "quit"
    - adabraka.Toast:
      position: BottomRight
      children:
        - adabraka.ToastItem#one:
          title: "saved"
          persistent: true
    - adabraka.Table:
      children:
        - adabraka.TableColumn:
          label: name
        - adabraka.TableRow:
          children:
            - adabraka.TableCell:
              label: ada
    - adabraka.StatusBarWidget:
      children:
        - adabraka.StatusItem:
          label: "ready"
        - adabraka.StatusItem:
          slot: Right
          badge: "3"
    - adabraka.Form:
      on submit: submitted()
      children:
        - Text: "form field"
    - adabraka.DrawerNavigation:
      open: $dr
      children:
        - Text: "drawer"
    - adabraka.Sidebar:
      children:
        - adabraka.SidebarItem:
          label: home
    - adabraka.LineChartAda:
      children:
        - adabraka.Series:
          label: a
          values: [1, 4, 2]
    - adabraka.AreaChart:
      size: Sm
      children:
        - adabraka.Series:
          label: load
          values: [3, 5, 4]
    - adabraka.BarChart:
      children:
        - adabraka.Bar:
          label: q1
          value: 4
    - adabraka.DonutChart:
      size: Sm
      children:
        - adabraka.Segment:
          label: rust
          value: 60
    - adabraka.RadarChartAda:
      size: Sm
      axes: [speed, power]
      children:
        - adabraka.Series:
          label: unit
          values: [4, 6]
    - adabraka.AnimatedCounter:
      value: 42
      suffix: "%"
    - adabraka.Marquee:
      children:
        - Text: "scroll"
    - adabraka.TiltCard:
      children:
        - Text: "tilt"
    - adabraka.MagneticButton:
      children:
        - adabraka.Button:
          label: pull
    - adabraka.GlassMorphism:
      intensity: Light
      children:
        - Text: "frosted"
    - adabraka.TypeWriter:
      text: "typing"
      speed: 40
    - adabraka.TextReveal:
      text: "revealed"
      mode: ByWord
    - adabraka.AnimatedText:
      text: "waved"
      animation: Wave
    - adabraka.Spotlight:
      children:
        - Text: "zone"
    - adabraka.Meteors:
      count: 4
      children:
        - Text: "sky"
    - adabraka.Confetti:
      auto: false
    - adabraka.AnimatedList:
      children:
        - Text: "one"
    - adabraka.AnimatedPresence:
      visible: true
      children:
        - Text: "present"
    - adabraka.Dock:
      children:
        - adabraka.Button:
          label: a
    - adabraka.NavigationMenuWidget:
      children:
        - adabraka.NavigationMenuItem:
          label: home
        - adabraka.NavigationMenuItem:
          label: more
          children:
            - adabraka.NavigationMenuItem:
              label: sub
    - adabraka.ViewRouter:
      route: home
      children:
        - adabraka.Route:
          id: home
          children:
            - Text: "route home"
    - adabraka.ResizablePanelGroup:
      children:
        - adabraka.ResizablePanel:
          children:
            - Text: "left"
        - adabraka.ResizablePanel:
          children:
            - Text: "right"
    - adabraka.FileTree:
      children:
        - adabraka.FileNode:
          path: src
          directory: true
          children:
            - adabraka.FileNode:
              path: src/main.rs
    - adabraka.TreeList:
      children:
        - adabraka.TreeNode:
          label: root
          children:
            - adabraka.TreeNode:
              label: child
    - adabraka.DataTable:
      children:
        - adabraka.DataColumn:
          label: name
        - adabraka.DataRow:
          cells: [ada, eng]
    - adabraka.SortableList:
      items: [alpha, beta]
    - adabraka.InfiniteScroll:
      threshold: 100
      children:
        - Text: "row"
    - adabraka.CropArea:
      aspect_ratio: 1.5
      children:
        - Text: "crop"
    - adabraka.DropZone:
      min_height: 40
      children:
        - Text: "drop"
    - adabraka.Editor:
      value: "fn main() {{ }}"
      language: rs
      min_lines: 4
"##;

const INPUT_ECHO: &str = r#"forge: "1.0"
base: gpui-kit
use:
  adabraka: adabraka

root:
  VStack:
  children:
    - adabraka.Input:
      placeholder: "type…"
      value: $q
      on change: changed()
"#;

fn open_doc(
    cx: &mut TestAppContext,
    doc_src: &'static str,
    fired: Rc<RefCell<Vec<String>>>,
) -> gpui::AnyWindowHandle {
    cx.open_window(size(px(400.), px(300.)), move |_, cx| {
        let mut view = ForgeView::new(check::catalogs());
        let (doc, diagnostics) = check::check(doc_src, BASE_ID, &view.catalogs);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        view.register_library(Adabraka::new());
        let f2 = fired.clone();
        view.set_hook(
            "changed",
            Rc::new(move |args, _, _| f2.borrow_mut().push(args.join(","))),
        );
        view.set_document(doc.expect("document parses"), cx);
        view
    })
    .into()
}

#[gpui::test]
fn catalog_widgets_render(cx: &mut TestAppContext) {
    cx.update(kit::init);
    let window = open_doc(cx, WIDGETS, Default::default());
    let cx = VisualTestContext::from_window(window, cx);
    cx.run_until_parked();
}

#[gpui::test]
fn bound_value_push_does_not_fire_change(cx: &mut TestAppContext) {
    cx.update(kit::init);
    let fired = Rc::new(RefCell::new(Vec::new()));
    let window = open_doc(cx, INPUT_ECHO, fired.clone());
    let mut cx = VisualTestContext::from_window(window, cx);
    cx.run_until_parked();

    // Push a bound value in — `Input::set_value` emits Change, but the echo
    // carries nothing new, so the hook must stay silent.
    window
        .update(&mut cx, |view, _, cx| {
            view.downcast::<ForgeView>()
                .expect("root view")
                .update(cx, |view, cx| {
                    view.update_state(
                        &gpui_forge_runtime::forge_spec::value::parse_path("q").unwrap(),
                        serde_json::json!("hello ada"),
                        cx,
                    );
                });
        })
        .expect("window");
    cx.run_until_parked();
    assert!(fired.borrow().is_empty(), "{:?}", fired.borrow());
}
