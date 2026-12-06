use mochios_viewkit_gpu_protocol::window_management::{ContactPhase, TouchContact};

use super::{PlatformEvent, TouchPhase};

/// Surface-event coordinates are physical pixels. The scale is from the
/// receiving window, so a contact keeps its identity across a scale change.
pub(super) fn platform_event(contact: TouchContact, scale: f64) -> PlatformEvent {
    let phase = match contact.phase {
        ContactPhase::Started => TouchPhase::Started,
        ContactPhase::Moved => TouchPhase::Moved,
        ContactPhase::Ended => TouchPhase::Ended,
        ContactPhase::Cancelled => TouchPhase::Cancelled,
    };
    PlatformEvent::Touch {
        id: u64::from(contact.id),
        phase,
        x: (f64::from(contact.x) / scale) as f32,
        y: (f64::from(contact.y) / scale) as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_touch_keeps_contact_identity_and_converts_physical_coordinates() {
        let contact = TouchContact {
            surface: 5,
            id: u32::MAX,
            phase: ContactPhase::Moved,
            x: -12,
            y: 240,
        };
        assert_eq!(
            platform_event(contact, 1.5),
            PlatformEvent::Touch {
                id: u64::from(u32::MAX),
                phase: TouchPhase::Moved,
                x: -8.0,
                y: 160.0,
            },
        );
        assert!(matches!(
            platform_event(
                TouchContact {
                    phase: ContactPhase::Cancelled,
                    ..contact
                },
                2.0
            ),
            PlatformEvent::Touch {
                phase: TouchPhase::Cancelled,
                ..
            },
        ));
    }
}
