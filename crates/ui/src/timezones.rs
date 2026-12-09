//! The Timezones plugin: a fixed UTC offset saved per person, and their local time.
//!
//! No timezone database or service is used. A stored offset never learns daylight saving, so
//! the picker says that changes have to be made by hand.
use crate::{built_in_plugins, design, i18n, icons, local_time};
use model::Id;
use std::sync::Arc;
use time::OffsetDateTime;

pub const PLUGIN: &str = built_in_plugins::TIMEZONES;

const KEY: &str = "user-timezones";
const PICKER: &str = "user-timezone-picker";
/// Kept in step with the local store's bound so a session list cannot outgrow its table.
const MAX_USER_TIMEZONES: usize = 1000;

/// The plugin's device settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
	/// Show the author's local time in a message timestamp tooltip; off by default.
	pub show_in_messages: bool,
}

/// Offsets offered by the picker, oldest order irrelevant; labels come from the catalogs.
const COMMON_OFFSETS: &[i16] = &[
	-720, -660, -600, -540, -480, -420, -360, -300, -240, -210, -180, -120, -60, 0, 60, 120, 180,
	210, 240, 300, 330, 345, 360, 390, 420, 480, 525, 540, 570, 600, 660, 720, 765, 780, 840,
];

/// Example cities for one offset, in the interface language.
fn cities_key(offset: i16) -> &'static str {
	match offset {
		-720 => "timezones-cities-minus-720",
		-660 => "timezones-cities-minus-660",
		-600 => "timezones-cities-minus-600",
		-540 => "timezones-cities-minus-540",
		-480 => "timezones-cities-minus-480",
		-420 => "timezones-cities-minus-420",
		-360 => "timezones-cities-minus-360",
		-300 => "timezones-cities-minus-300",
		-240 => "timezones-cities-minus-240",
		-210 => "timezones-cities-minus-210",
		-180 => "timezones-cities-minus-180",
		-120 => "timezones-cities-minus-120",
		-60 => "timezones-cities-minus-60",
		0 => "timezones-cities-zero",
		60 => "timezones-cities-plus-60",
		120 => "timezones-cities-plus-120",
		180 => "timezones-cities-plus-180",
		210 => "timezones-cities-plus-210",
		240 => "timezones-cities-plus-240",
		300 => "timezones-cities-plus-300",
		330 => "timezones-cities-plus-330",
		345 => "timezones-cities-plus-345",
		360 => "timezones-cities-plus-360",
		390 => "timezones-cities-plus-390",
		420 => "timezones-cities-plus-420",
		480 => "timezones-cities-plus-480",
		525 => "timezones-cities-plus-525",
		540 => "timezones-cities-plus-540",
		570 => "timezones-cities-plus-570",
		600 => "timezones-cities-plus-600",
		660 => "timezones-cities-plus-660",
		720 => "timezones-cities-plus-720",
		765 => "timezones-cities-plus-765",
		780 => "timezones-cities-plus-780",
		840 => "timezones-cities-plus-840",
		_ => "timezones-cities-zero",
	}
}

/// Per-account offsets, oldest-set first, and this device's tooltip switch.
pub struct Timezones {
	offsets: Vec<(Id, i16)>,
	/// Whether a saved offset already changed in this session and needs writing.
	changed: bool,
	/// Whether this session edited the list at all; a late initial load must not undo it.
	edited: bool,
	loaded: bool,
	/// A restore or a local edit bumps this so the published copy is rebuilt only when needed.
	revision: u64,
	published_revision: u64,
	published_show_in_messages: bool,
	pub settings: Settings,
	pub reload: bool,
	pub load_pending: bool,
	pub save_pending: bool,
	pub status: &'static str,
}

impl Default for Timezones {
	fn default() -> Self {
		Self {
			offsets: Vec::new(),
			changed: false,
			edited: false,
			loaded: false,
			revision: 0,
			// The first publish always writes, including after an account switch cleared state.
			published_revision: u64::MAX,
			published_show_in_messages: false,
			settings: Settings::default(),
			reload: false,
			load_pending: false,
			save_pending: false,
			status: "",
		}
	}
}

impl Timezones {
	pub fn offsets(&self) -> &[(Id, i16)] {
		&self.offsets
	}

	pub fn loaded(&self) -> bool {
		self.loaded
	}

	/// Restores saved offsets unless this session already changed them.
	pub fn restore(&mut self, values: Vec<(Id, i16)>) {
		if self.edited {
			return;
		}
		let mut seen = std::collections::BTreeSet::new();
		self.offsets = values
			.into_iter()
			.filter(|(user, offset)| {
				user.0 != 0 && model::timezones::valid_offset_minutes(*offset) && seen.insert(*user)
			})
			.collect();
		let keep = self.offsets.len().saturating_sub(MAX_USER_TIMEZONES);
		self.offsets.drain(..keep);
		self.loaded = true;
		self.reload = false;
		self.status = "";
		self.revision = self.revision.wrapping_add(1);
	}

	/// The current list and whether it changed since the last call.
	pub fn take_changed(&mut self) -> Option<Vec<(Id, i16)>> {
		if !self.changed {
			return None;
		}
		self.changed = false;
		Some(self.offsets.clone())
	}

	pub(crate) fn set(&mut self, user: Id, offset: i16) {
		if user.0 == 0 || !model::timezones::valid_offset_minutes(offset) {
			return;
		}
		self.offsets.retain(|(id, _)| *id != user);
		self.offsets.push((user, offset));
		let keep = self.offsets.len().saturating_sub(MAX_USER_TIMEZONES);
		self.offsets.drain(..keep);
		self.changed = true;
		self.edited = true;
		self.revision = self.revision.wrapping_add(1);
	}

	pub(crate) fn clear(&mut self, user: Id) {
		let before = self.offsets.len();
		self.offsets.retain(|(id, _)| *id != user);
		if self.offsets.len() != before {
			self.changed = true;
			self.edited = true;
			self.revision = self.revision.wrapping_add(1);
		}
	}

	/// Publishes this frame's offsets and tooltip switch for menus, cards and the timeline.
	pub fn publish(&mut self, ctx: &egui::Context) {
		if self.published_revision == self.revision
			&& self.published_show_in_messages == self.settings.show_in_messages
		{
			return;
		}
		let published = Arc::new(Published {
			offsets: self.offsets.clone(),
			show_in_messages: self.settings.show_in_messages,
		});
		ctx.data_mut(|data| data.insert_temp(egui::Id::unique(KEY), published));
		self.published_revision = self.revision;
		self.published_show_in_messages = self.settings.show_in_messages;
	}
}

struct Published {
	offsets: Vec<(Id, i16)>,
	show_in_messages: bool,
}

fn published(ctx: &egui::Context) -> Option<Arc<Published>> {
	ctx.data(|data| data.get_temp::<Arc<Published>>(egui::Id::unique(KEY)))
}

/// The saved offset for `user`, when the plugin is on and one was set.
pub(crate) fn offset_for(ctx: &egui::Context, user: Id) -> Option<i16> {
	if !built_in_plugins::on(ctx, PLUGIN) {
		return None;
	}
	published(ctx)?
		.offsets
		.iter()
		.find(|(id, _)| *id == user)
		.map(|(_, offset)| *offset)
}

fn show_in_messages(ctx: &egui::Context) -> bool {
	published(ctx).is_some_and(|published| published.show_in_messages)
}

/// `instant` shifted to a fixed offset; both directions cross the date boundary the same way.
pub fn at_offset(instant: OffsetDateTime, minutes: i16) -> OffsetDateTime {
	let seconds = i32::from(minutes) * 60;
	let offset = time::UtcOffset::from_whole_seconds(seconds).unwrap_or(time::UtcOffset::UTC);
	instant.to_offset(offset)
}

/// `UTC−05:00` or `UTC+05:45`, always with a two-digit hour and minute.
pub fn format_utc_offset(minutes: i16) -> String {
	let sign = if minutes < 0 { '\u{2212}' } else { '+' };
	let absolute = minutes.unsigned_abs();
	format!("UTC{sign}{:02}:{:02}", absolute / 60, absolute % 60)
}

/// "Local time 3:41 PM (UTC−05:00)" in the chosen clock style.
pub fn local_time_text(offset: i16, at: OffsetDateTime) -> String {
	let clock = local_time::clock(at_offset(at, offset));
	let zone = format_utc_offset(offset);
	i18n::translate_args(
		"timezones-local-time",
		&[("time", &clock), ("offset", &zone)],
	)
}

/// A message timestamp tooltip, with the author's local time appended when the switch is on.
pub(crate) fn timestamp_hover(ui: &egui::Ui, author: &model::User, at: OffsetDateTime) -> String {
	let full = local_time::full(at);
	if !built_in_plugins::on(ui.ctx(), PLUGIN) || !show_in_messages(ui.ctx()) {
		return full;
	}
	offset_for(ui.ctx(), author.id).map_or(full.clone(), |offset| {
		format!("{full}\n{}", local_time_text(offset, at))
	})
}

/// The picker offers the common offsets, each labeled with example cities.
fn choice_label(offset: i16) -> String {
	format!(
		"{} · {}",
		format_utc_offset(offset),
		i18n::translate(cities_key(offset))
	)
}

#[derive(Clone, Default)]
struct PickerState {
	target: Option<Id>,
	query: String,
}

fn picker_state(ctx: &egui::Context) -> PickerState {
	ctx.data(|data| data.get_temp::<PickerState>(egui::Id::unique(PICKER)))
		.unwrap_or_default()
}

/// Opens the picker for `user` on this frame's next draw.
pub(crate) fn request_picker(ctx: &egui::Context, user: Id) {
	let state = PickerState {
		target: Some(user),
		query: String::new(),
	};
	ctx.data_mut(|data| data.insert_temp(egui::Id::unique(PICKER), state));
}

/// Asks for this person's saved offset to be removed; `MessagingUi` applies it.
pub(crate) fn request_clear(ctx: &egui::Context, user: Id) {
	ctx.data_mut(|data| data.insert_temp(egui::Id::unique(PICKER).with("clear"), Some(user)));
}

pub(crate) fn take_clear_request(ctx: &egui::Context) -> Option<Id> {
	let id = egui::Id::unique(PICKER).with("clear");
	let cleared = ctx.data(|data| data.get_temp::<Option<Id>>(id)).flatten();
	if cleared.is_some() {
		ctx.data_mut(|data| data.insert_temp::<Option<Id>>(id, None));
	}
	cleared
}

pub(crate) enum Edit {
	Set(Id, i16),
	Clear(Id),
}

fn close_row(ui: &mut egui::Ui) -> bool {
	design::button(
		ui,
		&i18n::translate("extensions-ui-show-result-close"),
		design::ButtonKind::Neutral,
	)
	.clicked()
}

/// Draws the open picker, if any, and reports the offset the owner picked or cleared.
pub(crate) fn dialog(ctx: &egui::Context, offsets: &[(Id, i16)]) -> Option<Edit> {
	let mut state = picker_state(ctx);
	let user = state.target?;
	if !built_in_plugins::on(ctx, PLUGIN) {
		ctx.data_mut(|data| {
			data.insert_temp(
				egui::Id::unique(PICKER),
				PickerState {
					target: None,
					query: String::new(),
				},
			);
		});
		return None;
	}
	let current = offsets
		.iter()
		.find(|(id, _)| *id == user)
		.map(|(_, offset)| *offset);
	let query = state.query.trim().to_lowercase();
	let mut edit = None;
	let mut close = false;
	let response = crate::dialog::Dialog::new(
		("timezones-picker-dialog", user.0),
		i18n::translate("timezones-picker-title"),
	)
	.subtitle(i18n::translate("timezones-picker-subtitle"))
	.icon(icons::Icon::Globe)
	.width(430.0)
	.show(ctx, |d| {
		d.content(|ui| {
			ui.add(
				egui::TextEdit::singleline(&mut state.query)
					.hint_text(i18n::translate("timezones-search"))
					.desired_width(f32::INFINITY),
			);
			ui.add_space(2.0);
			design::hint(ui, &i18n::translate("timezones-dst-hint"));
		});
		d.scroll(230.0, |ui| {
			let mut shown = 0;
			for offset in COMMON_OFFSETS {
				let label = choice_label(*offset);
				if !query.is_empty() && !label.to_lowercase().contains(&query) {
					continue;
				}
				shown += 1;
				let selected = current == Some(*offset);
				let picked = ui
					.add_sized(
						[ui.available_width(), 28.0],
						egui::Button::new(label).selected(selected),
					)
					.clicked();
				if picked {
					edit = Some(Edit::Set(user, *offset));
				}
			}
			if shown == 0 {
				ui.label(
					egui::RichText::new(i18n::translate("timezones-no-matches"))
						.color(design::palette(ui).muted),
				);
			}
		});
		d.footer(|ui| {
			if current.is_some()
				&& design::button(
					ui,
					&i18n::translate("timezones-clear"),
					design::ButtonKind::Neutral,
				)
				.clicked()
			{
				edit = Some(Edit::Clear(user));
			}
			close = close_row(ui);
		});
	});
	if response.close || close || edit.is_some() {
		state.target = None;
	}
	ctx.data_mut(|data| data.insert_temp(egui::Id::unique(PICKER), state));
	edit
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn local_time_crosses_the_date_boundary_in_both_directions() {
		let at = OffsetDateTime::from_unix_timestamp(1_700_000_000).unwrap();
		assert_eq!((at.day(), at.hour(), at.minute()), (14, 22, 13));
		let west = at_offset(at, -300);
		assert_eq!((west.day(), west.hour(), west.minute()), (14, 17, 13));
		let far_east = at_offset(at, 840);
		assert_eq!(
			(far_east.day(), far_east.hour(), far_east.minute()),
			(15, 12, 13)
		);
		let late =
			OffsetDateTime::from_unix_timestamp(1_700_000_000).unwrap() - time::Duration::hours(20);
		assert_eq!((late.day(), late.hour()), (14, 2));
		let west_early = at_offset(late, -720);
		assert_eq!((west_early.day(), west_early.hour()), (13, 14));
		let east_early = at_offset(late, 840);
		assert_eq!((east_early.day(), east_early.hour()), (14, 16));
	}

	#[test]
	fn utc_offsets_use_a_two_digit_hour_and_minute() {
		assert_eq!(format_utc_offset(-300), "UTC\u{2212}05:00");
		assert_eq!(format_utc_offset(345), "UTC+05:45");
		assert_eq!(format_utc_offset(0), "UTC+00:00");
	}
}
