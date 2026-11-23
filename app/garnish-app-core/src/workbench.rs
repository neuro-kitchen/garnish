//! The window's content: the open session, what it holds, and the plugins' panels.

use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use garnish_session::{Command, Document, Session, SessionResult};

use crate::plugin::plugins;

pub struct Workbench {
    session: Session,
    status: SharedString,
}

impl Workbench {
    pub fn new(document: Document, _window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self { session: Session::new(document), status: "Ready".into() }
    }

    pub fn document(&self) -> &Document {
        self.session.document()
    }

    /// Applies a change (recorded, undoable) and redraws; a refused change is said in the status.
    pub fn apply(&mut self, command: Command, cx: &mut Context<Self>) {
        let result = self.session.apply(command);
        self.after(result, cx);
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let result = self.session.undo();
        self.after(result, cx);
    }

    fn after(&mut self, result: SessionResult<()>, cx: &mut Context<Self>) {
        self.status = match result {
            Ok(()) => "Ready".into(),
            Err(e) => e.to_string().into(),
        };
        cx.notify();
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let document = self.session.document().clone();
        let summary = format!(
            "{} sources · {} pipeline nodes · {} views",
            document.sources.len(),
            document.pipeline.nodes.len(),
            document.views.len()
        );
        let panels: Vec<AnyElement> = plugins()
            .iter()
            .filter_map(|plugin| plugin.panel(&document, window, cx))
            .map(|(title, body)| {
                v_flex().gap_1().child(div().text_xs().text_color(muted).child(title)).child(body).into_any_element()
            })
            .collect();
        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(SharedString::from(document.name.clone())))
            .child(div().text_xs().text_color(muted).child(SharedString::from(summary)))
            .children(panels)
            .child(div().flex_1())
            .child(div().text_xs().text_color(muted).child(self.status.clone()))
    }
}
