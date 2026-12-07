//! Settings → Compute section for `kitchen-shell` (matching `lucem-views/src/screens/settings.rs`).

use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Sizable as _, h_flex, v_flex};
use gpui::{App, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px};
use kitchen_shell::SettingsSection;
use kitchen_ui::theme::{self, color};

use crate::{SharedVm, Workbench};

/// Builds the `Compute` settings section for `ShellSpec::settings`.
pub fn compute_section(wb: SharedVm) -> SettingsSection {
    SettingsSection::new("Compute", IconName::Cpu, move |_window: &mut Window, cx: &mut App| {
        let st = wb.read(cx).vm.compute.clone();
        let active_label = st.label.clone();
        let pref = st.preferred.clone();

        let wb_auto = wb.clone();
        let auto_btn = {
            let b = Button::new("set-runtime-auto")
                .xsmall()
                .label("Automatic")
                .on_click(move |_, _, cx| Workbench::switch_runtime(&wb_auto, None, cx));
            if pref.is_none() { b.primary() } else { b.outline() }
        };

        let target_btns = st.options.iter().enumerate().map(|(i, opt)| {
            let selected = pref.as_deref() == Some(opt.id.as_str());
            let id_owned = opt.id.clone();
            let wb_t = wb.clone();
            let label = if opt.usable { opt.title.clone() } else { format!("{} (unavailable)", opt.title) };
            let b = Button::new(SharedString::from(format!("set-runtime-{i}")))
                .xsmall()
                .label(label)
                .on_click(move |_, _, cx| Workbench::switch_runtime(&wb_t, Some(id_owned.clone()), cx));
            if selected { b.primary() } else { b.outline() }
        });

        let option_notes = st.options.iter().map(|opt| {
            let dot_col = if opt.usable { color::success() } else { color::text_disabled() };
            let detail = match &opt.reason {
                Some(why) => format!("Not usable here: {why}"),
                None => format!("Available (GARNISH_BACKEND={})", opt.id),
            };
            h_flex()
                .gap(px(theme::SM))
                .items_start()
                .child(div().pt(px(5.0)).w(px(8.0)).h(px(8.0)).rounded_full().bg(dot_col).flex_none())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::text())
                                .child(opt.title.clone()),
                        )
                        .child(div().text_xs().text_color(color::text_muted()).child(detail)),
                )
        });

        v_flex()
            .gap(px(theme::LG))
            .p(px(theme::MD))
            .child(
                v_flex()
                    .gap(px(theme::XS))
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Compute runtime"))
                    .child(div().text_sm().text_color(color::text_muted()).child(
                        "Chooses which device runs GPU clustering, linear algebra, and multivariate operations. Also reads GARNISH_BACKEND.",
                    )),
            )
            .child(
                h_flex()
                    .gap(px(theme::SM))
                    .items_center()
                    .p(px(theme::MD))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(color::success()).flex_none())
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(format!("Active: {active_label}"))),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(theme::XS))
                    .child(auto_btn)
                    .children(target_btns),
            )
            .children(st.warning.map(|warn| {
                div()
                    .p(px(theme::SM))
                    .bg(color::control())
                    .border_1()
                    .border_color(color::warning())
                    .rounded(px(theme::RADIUS_SM))
                    .text_xs()
                    .text_color(color::warning())
                    .child(warn)
            }))
            .child(
                v_flex()
                    .gap(px(theme::SM))
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text_muted()).child("COMPILED-IN BACKENDS"))
                    .children(option_notes),
            )
            .into_any_element()
    })
}
