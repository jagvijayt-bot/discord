//! Built-in PlatformIndicators plugin: a small client badge beside a name.
//!
//! Presence already reaches the client through the gateway's `client_status`
//! (`model::ClientPlatforms`), so nothing new is fetched: this module only decides which
//! single glyph a name row shows and paints it.
use egui::{Color32, Rect, Sense, Ui, Vec2};
use model::ClientPlatforms;

/// A client a member's presence reports, plus the offline case with no session at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlatformKind {
	Desktop,
	Mobile,
	Web,
	Offline,
}

impl PlatformKind {
	/// Tooltip and accessibility text, looked up per frame like neighbouring names.
	fn label(self) -> String {
		crate::i18n::translate(match self {
			Self::Desktop => "platform-indicator-desktop",
			Self::Mobile => "platform-indicator-mobile",
			Self::Web => "platform-indicator-web",
			Self::Offline => "platform-indicator-offline",
		})
	}

	/// The bundled glyph; offline has no client, so it keeps a hollow ring instead.
	fn icon(self) -> Option<crate::icons::Icon> {
		Some(match self {
			Self::Desktop => crate::icons::Icon::Television,
			Self::Mobile => crate::icons::Icon::DeviceMobile,
			Self::Web => crate::icons::Icon::Globe,
			Self::Offline => return None,
		})
	}
}

/// Like Discord, a platform shows only while its owner reads as online, idle or do not
/// disturb; several active clients win in the order mobile, desktop, web.
///
/// A missing or unreadable status carries no badge, and a member the client itself reports
/// as offline keeps the offline ring.
pub(crate) fn kind(status: Option<&str>, clients: ClientPlatforms) -> Option<PlatformKind> {
	match status? {
		"online" | "idle" | "dnd" => {
			if clients.mobile {
				Some(PlatformKind::Mobile)
			} else if clients.desktop {
				Some(PlatformKind::Desktop)
			} else if clients.web {
				Some(PlatformKind::Web)
			} else {
				None
			}
		}
		"offline" => Some(PlatformKind::Offline),
		_ => None,
	}
}

/// Side of the square a badge occupies beside a name, about one body-text line tall.
const BADGE: f32 = 14.0;

/// `kind` painted inside `rect`, tinted by `color`.
pub(crate) fn paint(painter: &egui::Painter, rect: Rect, kind: PlatformKind, color: Color32) {
	match kind.icon() {
		Some(icon) => crate::icons::paint(painter, icon, rect, color),
		None => {
			painter.circle_stroke(
				rect.center(),
				rect.width().min(rect.height()) * 0.32,
				egui::Stroke::new(1.5, color),
			);
		}
	}
}

/// A badge widget for a name row, hover-only so the row keeps its click, with a tooltip
/// naming the platform.
pub(crate) fn badge(ui: &mut Ui, kind: PlatformKind, color: Color32) -> egui::Response {
	let label = kind.label();
	let (rect, response) = ui.allocate_exact_size(Vec2::splat(BADGE), Sense::hover());
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
	paint(ui.painter(), rect, kind, color);
	response.on_hover_text(label)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn clients(desktop: bool, mobile: bool, web: bool) -> ClientPlatforms {
		ClientPlatforms {
			desktop,
			mobile,
			web,
			vr: false,
		}
	}

	#[test]
	fn platform_badge_follows_the_most_specific_active_client() {
		let only_web = clients(false, false, true);
		assert_eq!(kind(Some("online"), only_web), Some(PlatformKind::Web));
		assert_eq!(
			kind(Some("idle"), clients(true, false, true)),
			Some(PlatformKind::Desktop),
			"desktop outranks web"
		);
		assert_eq!(
			kind(Some("dnd"), clients(true, true, true)),
			Some(PlatformKind::Mobile),
			"mobile outranks desktop and web"
		);
		assert_eq!(
			kind(Some("online"), clients(false, false, false)),
			None,
			"an online presence without client flags names no platform"
		);
	}

	#[test]
	fn unreadable_and_offline_presences_do_not_claim_a_client() {
		let everywhere = clients(true, true, true);
		assert_eq!(
			kind(Some("offline"), everywhere),
			Some(PlatformKind::Offline),
			"a stale client flag never turns an offline member online"
		);
		assert_eq!(kind(None, everywhere), None);
		assert_eq!(kind(Some("invisible"), everywhere), None);
		assert_eq!(kind(Some(""), everywhere), None);
	}
}
