use super::*;
use enzui_widgets::focus_button::{FocusStatus, focus_button_maybe};
use iced::advanced::widget::Id;
use iced::widget::{column, row};
impl Recovery {
    pub(crate) fn restore_runtime_available(&self) -> bool {
        self.state["offline"] == true
            || self.state["images"]
                .as_array()
                .is_some_and(|images| !images.is_empty())
    }

    pub(crate) fn can_finish_activation(&self, id: &str, activation: &Value) -> bool {
        if let Some(finishable) = self.state["finishable"].as_array() {
            return finishable.iter().any(|entry| entry.as_str() == Some(id));
        }
        let run = &self.state["runs"][id];
        let workflow = &self.state["workflows"][id];
        let pending_activation = activation["phase"] == "selected";
        let pending_adopted = activation["phase"] == "adopted" && run["phase"] != "complete";
        if !(pending_activation || pending_adopted) {
            return false;
        }
        if !workflow.is_null() {
            if workflow["plan_sha256"] != run["plan_sha256"]
                || workflow["flavor"] != run["flavor"]
                || activation["selection"]["flavor"] != run["flavor"]
                || workflow["activation_sha256"] != activation["intent"]["intent_sha256"]
            {
                return false;
            }
            let normal = workflow["state"] == "complete"
                && matches!(run["phase"].as_str(), Some("executed" | "complete"));
            let post_selection = run["phase"] == "running"
                && run["result"].is_null()
                && (workflow["state"] == "complete"
                    || (workflow["state"] == "running" && workflow["action"] == "select"));
            return normal || post_selection;
        }
        matches!(run["phase"].as_str(), Some("executed" | "complete"))
    }

    pub(crate) fn pending_activations(&self) -> (Vec<String>, bool) {
        let mut finishable = Vec::new();
        let mut blocked = false;
        if let Some(activations) = self.state["activations"].as_object() {
            for (id, activation) in activations {
                let needs_attention = activation["phase"] == "selected"
                    || (activation["phase"] == "adopted"
                        && self.state["runs"][id]["phase"] != "complete");
                if !needs_attention {
                    continue;
                }
                if self.can_finish_activation(id, activation) {
                    finishable.push(id.clone());
                } else {
                    blocked = true;
                }
            }
        }
        (finishable, blocked)
    }

    pub(crate) fn snapshots_view(&self) -> Element<'_, Msg> {
        let (finishable, blocked_activation) = self.pending_activations();
        let mut list =
            column![enz_text(crate::i18n::label("Restore points")).size(TextSize::Title3)]
                .spacing(8);
        for id in finishable {
            list = list.push(
                enz_button(
                    crate::i18n::label("Confirm recovered system"),
                    Msg::Finish(id),
                )
                .kind(ButtonKind::Accent)
                .enabled(!self.busy)
                .into_element(),
            );
        }
        if blocked_activation {
            list = list.push(
                enz_banner(crate::i18n::label("Previous recovery needs review"))
                    .body(crate::i18n::label(
                        "A previous recovery attempt did not finish cleanly. Use command-line recovery to inspect its state before updating.",
                    ))
                    .tone(BannerTone::Warning)
                    .into_element(),
            );
        }
        if self.state["can_create"] == true {
            list = list.push(
                enz_button(
                    crate::i18n::label("Create a restore point"),
                    Msg::CreateSnapshot,
                )
                .icon("plus")
                .enabled(!self.busy)
                .into_element(),
            );
        } else if self.state["live_updates"] == true {
            list = list.push(
                enz_text(crate::i18n::label(
                    "Restore points are created automatically before updates. Manage them in Settings > System updates.",
                ))
                .size(TextSize::Caption)
                .tone(TextTone::Muted),
            );
        }
        if let Some(choices) = self.state["choices"].as_array() {
            for (i, c) in choices.iter().enumerate() {
                let selected = self.snapshot == Some(i);
                let available = c["available"] != false;
                let label = snapshot_label(c);
                let created = c["created"]
                    .as_str()
                    .unwrap_or(crate::i18n::label("Date unavailable"));
                let accessible_label = format!("{label} · {created}");
                let content = row![
                    enz_icon(if selected { "circle-check" } else { "history" })
                        .size(22.0)
                        .tint_theme_accent(),
                    column![
                        enz_text(label).size(TextSize::Body),
                        enz_text(created)
                            .size(TextSize::Caption)
                            .tone(TextTone::Muted)
                    ]
                    .spacing(5)
                ]
                .spacing(12)
                .align_y(Alignment::Center);
                list = list.push(
                    focus_button_maybe(
                        content,
                        (available && !self.busy).then_some(Msg::ChooseSnapshot(i)),
                    )
                    .id(snapshot_row_id(i))
                    .content_text(accessible_label)
                    .padding(14)
                    .width(Length::Fill)
                    .content_align_x(Alignment::Start)
                    .inset_focus_ring(true)
                    .style_focus(move |theme, status| {
                        let p = enzui_widgets::theme_lookup::palette(theme);
                        let hover = matches!(status, FocusStatus::Hovered | FocusStatus::Pressed);
                        iced::widget::button::Style {
                            background: Some(
                                if selected {
                                    p.surface_selected
                                } else if hover {
                                    p.surface_hover
                                } else {
                                    p.surface
                                }
                                .into(),
                            ),
                            text_color: p.text,
                            border: iced::Border {
                                radius: 9.0.into(),
                                width: if status == FocusStatus::Focused {
                                    enzui_theme::text_defaults::focus_ring_width()
                                } else {
                                    0.0
                                },
                                color: p.focus_ring,
                            },
                            ..Default::default()
                        }
                    }),
                );
                if !available {
                    list = list.push(
                        enz_text(
                            c["reason"]
                                .as_str()
                                .unwrap_or(crate::i18n::label("Unavailable")),
                        )
                        .size(TextSize::Caption)
                        .tone(TextTone::Muted),
                    );
                }
            }
            if choices.is_empty() {
                list = list.push(
                    enz_text(crate::i18n::label("No restore points yet")).tone(TextTone::Muted),
                );
            }
        } else {
            list = list.push(
                enz_text(crate::i18n::label("Finding restore points…")).tone(TextTone::Muted),
            );
        }
        let mut detail = column![].spacing(20);
        if let Some(i) = self.snapshot {
            let c = &self.state["choices"][i];
            detail = detail.push(
                column![
                    enz_text(snapshot_label(c)).size(TextSize::Title2),
                    enz_text(
                        c["created"]
                            .as_str()
                            .unwrap_or(crate::i18n::label("Date unavailable")),
                    )
                    .tone(TextTone::Muted),
                ]
                .spacing(6),
            );
            if self.busy && self.action == "snapshot_details" {
                detail = detail.push(
                    enz_text(crate::i18n::label("Reading system changes…")).tone(TextTone::Muted),
                );
            } else if !self.details.is_null() {
                detail = detail.push(self.snapshot_details());
            }
            detail=detail.push(enz_divider().into_element())
                .push(row![enz_icon("folder-check").size(22.0).tint_theme_accent(),column![
                    enz_text(crate::i18n::label("Your personal files stay as they are")).size(TextSize::Title3),
                    enz_text(crate::i18n::label("System files return to this restore point. Your home folder, disk encryption and package trust are preserved.")).tone(TextTone::Muted)].spacing(8)] .spacing(12))
                .push(enz_text(crate::i18n::label("After restarting, choose enzimOS in the firmware boot menu if another operating system starts by default. Enter your enzimOS disk passphrase to begin recovery. Keep the computer connected to power.")).tone(TextTone::Muted));
            if c["generation"]
                .as_str()
                .is_some_and(|generation| generation.starts_with("pre-update-"))
            {
                detail = detail.push(
                    enz_text(crate::i18n::label(
                        "Flatpak apps are kept. System package changes are reverted.",
                    ))
                    .tone(TextTone::Muted),
                );
            }
        } else {
            detail=detail.push(enz_icon("history").size(40.0).tint_theme_accent())
                .push(enz_text(crate::i18n::label("Choose a restore point")).size(TextSize::Title2))
                .push(enz_text(crate::i18n::label("See what will change before restoring. Your current system is retained so recovery can be reviewed if something goes wrong.")).tone(TextTone::Muted));
        }
        if !self.error.is_empty() {
            detail = detail.push(
                enz_banner(crate::i18n::label("Could not restore the system"))
                    .body(&self.error)
                    .tone(BannerTone::Danger)
                    .into_element(),
            );
        }
        if self.busy && self.action == "restore" {
            detail = detail.push(progress_bar(0.0..=1.0, self.loading).girth(4));
        }
        let ready = self.snapshot.is_some()
            && !self.details.is_null()
            && !self.busy
            && self.restore_runtime_available();
        let mut actions = row![].spacing(8).align_y(Alignment::Center);
        if self.snapshot.is_some() {
            actions = actions.push(
                enz_button(crate::i18n::label("Back to restore points"), Msg::Back)
                    .icon("arrow-left")
                    .id("recovery-snapshot-back".into())
                    .kind(ButtonKind::Secondary)
                    .enabled(!self.busy)
                    .into_element(),
            );
        }
        container(
            column![
                column![
                    row![
                        enz_icon("history").size(28.0).tint_resolved(|theme| {
                            enzui_widgets::theme_lookup::palette(theme).text
                        }),
                        enz_text(crate::i18n::label("Restore system")).size(TextSize::Title1)
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                    enz_text(crate::i18n::label("Return to an earlier working state"))
                        .tone(TextTone::Muted)
                ]
                .spacing(8),
                row![
                    // Allow the summary to shrink on narrow windows so the details remain visible.
                    container(enz_scroll_view(list).height(Length::Fill).into_element())
                        .width(Length::Fill.max(340.0)),
                    container(enz_scroll_view(detail).height(Length::Fill).into_element())
                        .width(Length::Fill)
                ]
                .spacing(30)
                .height(Length::Fill),
                actions
                    .push(if ready {
                        Element::from(
                            row![
                                enz_icon("rotate-ccw")
                                    .size(16.0)
                                    .tint_theme_tone(enzui_widgets::icon::IconTone::Muted),
                                enz_text(crate::i18n::label(
                                    "Restarts the computer · personal files stay"
                                ))
                                .size(TextSize::Callout)
                                .tone(TextTone::Muted)
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        )
                    } else {
                        Space::new().into()
                    })
                    .push(Space::new().width(Length::Fill))
                    .push(
                        enz_button(
                            if self.busy && self.action == "restore" {
                                crate::i18n::label("Starting recovery…")
                            } else {
                                crate::i18n::label("Restore and restart")
                            },
                            Msg::Restore
                        )
                        .icon("rotate-ccw")
                        .kind(ButtonKind::Accent)
                        .enabled(ready)
                        .into_element(),
                    )
            ]
            .spacing(26)
            .height(Length::Fill),
        )
        .padding([28, 32])
        .height(Length::Fill)
        .into()
    }
    pub(crate) fn logs_view(&self) -> Element<'_, Msg> {
        container(
            column![
                row![
                    column![
                        row![
                            enz_icon("file-text").size(28.0).tint_resolved(|theme| {
                                enzui_widgets::theme_lookup::palette(theme).text
                            }),
                            enz_text(crate::i18n::label("Boot logs")).size(TextSize::Title1)
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                        enz_text(crate::i18n::label("Current boot · refreshes automatically"))
                            .tone(TextTone::Muted)
                    ]
                    .spacing(8),
                    Space::new().width(Length::Fill),
                    enz_button(crate::i18n::label("Copy with QR"), Msg::ShowQr)
                        .icon("qr-code")
                        .kind(ButtonKind::Secondary)
                        .enabled(!self.logs.is_empty())
                        .into_element()
                ]
                .align_y(Alignment::Center),
                enz_scroll_view(
                    container(text(&self.logs).font(iced::Font::MONOSPACE).size(13)).padding(16)
                )
                .height(Length::Fill)
                .into_element(),
            ]
            .spacing(22)
            .height(Length::Fill),
        )
        .padding([28, 32])
        .height(Length::Fill)
        .into()
    }
    pub(crate) fn qr_dialog<'a>(&'a self, q: &'a log_transfer::Transfer) -> Element<'a, Msg> {
        enzui_widgets::modal_surface::enz_modal_surface(
            column![
                row![
                    enz_text(crate::i18n::label("Latest boot output")).size(TextSize::Title2),
                    Space::new().width(Length::Fill),
                    enz_button(crate::i18n::label("Close"), Msg::CloseQr)
                        .kind(ButtonKind::Secondary)
                        .into_element()
                ]
                .align_y(Alignment::Center),
                container(iced::widget::qr_code(&q.code).total_size(360.0).style(|_| {
                    iced::widget::qr_code::Style {
                        cell: iced::Color::BLACK,
                        background: iced::Color::WHITE,
                    }
                }))
                .padding(16)
                .style(|_| container::Style::default().background(iced::Color::WHITE))
                .center_x(Length::Fill),
                enz_text(crate::i18n::label("Scan to copy · updates every second"))
                    .size(TextSize::Caption)
                    .tone(TextTone::Muted)
            ]
            .spacing(16)
            .into(),
        )
        .width(540.0)
        .padding(20.0)
        .into_element()
    }
}

pub(crate) fn snapshot_row_id(index: usize) -> Id {
    Id::from(format!("recovery-snapshot-{index}"))
}
