use super::super::file::size as file_size;
use super::*;

impl About {
    pub(in crate::look::about) fn edition_dialog(&self, frame: Frame, cx: &mut Context<Self>) -> Popover {
        let dialog = self.editions.as_ref().unwrap();
        let c = &colours(self.lamp_book(cx));
        let rows = &dialog.rows;
        let multiple = rows.len() > 1;
        let dismiss = cx.listener(|this, _, window, cx| this.dismiss_editions(window, cx));
        let close = cx.listener(|this, _: &Close, window, cx| this.dismiss_editions(window, cx));
        let mut panel = sheet(c).w(px(if multiple { 610. } else { 500. })).p(px(26.)).flex().flex_col().gap(px(16.));
        let heading = if multiple { t("library.editions") } else { rows[0].title.clone() };
        let head = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(div().text_color(c.lamp).child(glyph(if dialog.path.is_some() { FOLDER } else { CLOUD }, 24.)))
            .child(title(25., 32., heading).text_color(c.title).min_w_0().flex_1().truncate());
        panel = panel.child(head);
        let mut actions = div().flex().items_center().justify_end().gap(px(10.));
        let mut primary = None;
        let mut secondary = "ui.edition.cancel";
        match &dialog.stage {
            Stage::Choose if multiple => {
                let selected = dialog.selected().count();
                let bytes = dialog.selected().filter_map(|(_, row)| row.offer.as_ref()).map(|offer| offer.file.size).sum();
                let all = selected == rows.len();
                let toggle = pill("choose-all", t(if all { "library.editions.none" } else { "library.editions.all" }), c).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(dialog) = &mut this.editions {
                            for row in &mut dialog.rows {
                                row.selected = !all;
                            }
                            cx.notify();
                        }
                    }),
                );
                let total = fill("library.editions.selected", &[("n", &selected.to_string()), ("all", &rows.len().to_string())]);
                let total = if selected == 0 { total } else { format!("{total}  ·  {}", file_size(bytes)).into() };
                panel = panel
                    .child(say(500., 16., 21., t("library.editions.how")).text_color(c.text))
                    .child(div().flex().items_center().justify_between().child(say(600., 16., 20., total).text_color(c.soft)).child(toggle))
                    .child(self.edition_rows(dialog, c, cx));
                secondary = "ui.edition.later";
                if selected != 0 {
                    primary = Some("library.editions.apply");
                }
            }
            Stage::Choose => {
                let bytes = rows[0].offer.as_ref().map_or(0, |offer| offer.file.size);
                panel = panel.child(say(500., 16., 22., fill("ui.edition.offer", &[("size", &file_size(bytes))])));
                secondary = "ui.edition.later";
                primary = Some("ui.edition.download");
            }
            Stage::Running { index, number, total, percent, installing } => {
                if multiple {
                    let position = fill("library.moving.count", &[("done", &number.to_string()), ("all", &total.to_string())]);
                    panel = panel.child(
                        div()
                            .flex()
                            .gap(px(12.))
                            .child(figure(20., 24., position).text_color(c.soft).flex_none())
                            .child(say(700., 17., 24., rows[*index].title.clone()).min_w_0().truncate()),
                    );
                }
                let stopped = dialog.stop.load(Relaxed);
                let label = if stopped {
                    t("library.editions.stopping")
                } else if *installing || *percent == 0 {
                    t("ui.edition.wait")
                } else {
                    fill("library.comes.percent", &[("percent", &numbers::percent(*percent as f32))])
                };
                let share = (*number as f32 - 1. + if *installing { 1. } else { *percent as f32 / 100. }) / *total as f32;
                panel = panel.child(say(500., 16., 22., label).text_color(c.soft)).child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded(px(2.))
                        .bg(c.quiet.opacity(0.2))
                        .child(div().h_full().rounded(px(2.)).w(relative(share.clamp(0.01, 1.))).bg(c.lamp)),
                );
                secondary = "library.stop";
            }
            Stage::Preview(prepared) => {
                let update = &prepared.0;
                let note = t(if update.text_changed() { "ui.edition.move" } else { "ui.edition.same" });
                panel = panel
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(say(700., 17., 22., update.title().to_owned()).flex_1().min_w_0().truncate())
                            .child(say(600., 15., 20., file_size(update.size())).text_color(c.soft).flex_none()),
                    )
                    .child(say(500., 16., 22., note));
                primary = Some(if update.publishes() { "ui.edition.publish" } else { "ui.edition.replace" });
            }
            Stage::Finished => {
                let done = rows.iter().filter(|row| row.done).count();
                let message = if multiple {
                    let requested = rows.iter().filter(|row| row.selected).count();
                    fill("library.editions.result", &[("n", &done.to_string()), ("all", &requested.to_string())])
                } else if rows[0].done {
                    t("ui.edition.done")
                } else {
                    rows[0].error.clone().unwrap_or_else(|| t("library.editions.stopped"))
                };
                panel = panel.child(say(600., 17., 22., message));
                if multiple && dialog.stop.load(Relaxed) && dialog.selected().next().is_some() {
                    panel = panel.child(say(500., 16., 22., t("library.editions.stopped")).text_color(c.soft));
                }
                if multiple && rows.iter().any(|row| row.error.is_some()) {
                    panel = panel.child(self.edition_rows(dialog, c, cx));
                }
                secondary = "library.editions.close";
                if dialog.selected().next().is_some() {
                    primary = Some("library.editions.retry");
                }
            }
        }
        let installing = matches!(dialog.stage, Stage::Running { total: 1, installing: true, .. });
        if !installing {
            actions = actions.child(pill("dismiss-editions", t(secondary), c).h(px(38.)).on_click(dismiss));
        }
        if let Some(key) = primary {
            actions = actions.child(
                lamp_button("apply-editions", 38., c)
                    .px(px(18.))
                    .child(say(700., 16., 20., t(key)))
                    .on_click(cx.listener(|this, _, _, cx| this.run_editions(cx))),
            );
        }
        popover(frame, close).veil(c.floor.opacity(0.72)).child(panel.child(actions))
    }

    fn edition_rows(&self, dialog: &Dialog, c: &Colours, cx: &mut Context<Self>) -> Stateful<Div> {
        let choosing = matches!(dialog.stage, Stage::Choose);
        let hover = c.quiet.opacity(0.12);
        let rows = dialog.rows.iter().enumerate().filter(|(_, row)| choosing || row.error.is_some()).map(|(i, row)| {
            let mut line = div().id(("edition-item", i)).px(px(10.)).py(px(8.)).rounded(px(9.)).flex().items_center().gap(px(12.));
            if choosing {
                let check = div()
                    .size(px(20.))
                    .flex_none()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if row.selected { c.lamp } else { c.quiet })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(row.selected, |mark| mark.bg(c.lamp).text_color(c.ink).child(glyph(CHECK, 17.)));
                line = line.child(check).cursor_pointer().hover(move |line| line.bg(hover)).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(row) = this.editions.as_mut().and_then(|d| d.rows.get_mut(i)) {
                        row.selected = !row.selected;
                        cx.notify();
                    }
                }));
            }
            let offer = row.offer.as_ref().unwrap();
            let detail = row.error.clone().unwrap_or_else(|| offer.file.name.clone().into());
            let words = div()
                .flex_1()
                .min_w_0()
                .child(say(700., 16., 21., row.title.clone()).truncate())
                .child(say(500., 14., 19., detail.clone()).text_color(c.quiet).when(choosing, |text| text.truncate()));
            line.child(words)
                .child(say(600., 15., 21., file_size(offer.file.size)).flex_none().text_color(c.soft))
                .tooltip(hint(format!("{}\n{detail}", row.title).into(), c))
        });
        div()
            .id("edition-rows")
            .max_h(px((room().h - 310.).clamp(120., 360.)))
            .overflow_y_scroll()
            .rounded(px(12.))
            .bg(c.quiet.opacity(0.06))
            .p(px(5.))
            .children(rows)
    }
}
