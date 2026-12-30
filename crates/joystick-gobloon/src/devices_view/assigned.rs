//! What a controller's inputs send in the profile, in a few characters: the Input viewer shows it
//! on them instead of their own numbers.

use std::collections::HashMap;

use gob_core::{InputType, Profile, VirtualOutput};
use gob_i18n::I18n;
use gob_input::DeviceInfo;

use super::{Bound, mode_chain, same_device_name};

/// Labels by input; an input without one does nothing.
pub(crate) type Assigned = HashMap<(InputType, u32), String>;

/// The labels of `device`'s inputs in `mode` (own or inherited, without modifiers held). `None`
/// for a virtual controller: its numbers are what the profile sends already.
pub(crate) fn assigned(
    i18n: &I18n,
    profile: &Profile,
    mode: &str,
    device: &DeviceInfo,
) -> Option<Assigned> {
    if device.is_own() || device.guid == gob_core::LOGICAL_DEVICE_GUID {
        return None;
    }
    // As on the Devices page: the same stick under another id is known by its name.
    let known = |d: &&gob_core::Device| d.id.eq_ignore_ascii_case(&device.guid);
    let named = |d: &&gob_core::Device| same_device_name(&device.name, &d.name);
    let devices = &profile.devices;
    let id = (devices.iter().find(known).or(devices.iter().find(named)))
        .map_or(device.guid.as_str(), |d| d.id.as_str());
    let index = profile.action_index();
    let mut labels = Assigned::new();
    for m in mode_chain(profile, mode) {
        for b in &profile.inputs {
            if b.mode != m || !b.device_id.eq_ignore_ascii_case(id) {
                continue;
            }
            let Ok(n) = b.input_id.parse() else { continue };
            let kind = b.input_type();
            // The nearest mode's binding wins.
            labels.entry((kind, n)).or_insert_with(|| {
                let Some(root) = Bound::Own(b).root(&index) else {
                    return String::new();
                };
                let mut texts: Vec<String> = Vec::new();
                // `tree_outputs` lists the last action first.
                for (_, output) in profile.tree_outputs(&[root.id.as_str()]).iter().rev() {
                    let text = output_label(i18n, output, kind);
                    if !texts.contains(&text) {
                        texts.push(text);
                    }
                }
                if texts.is_empty() {
                    // Keys, a mode change...: the action's icon.
                    texts.extend(
                        (root.child_ids().into_iter())
                            .filter_map(|id| index.get(id))
                            .find(|a| !matches!(a.kind.as_str(), "description" | "response-curve"))
                            .map(|a| crate::action_editor::kind_icon(&a.kind).to_string()),
                    );
                }
                texts.join("+")
            });
        }
    }
    labels.retain(|_, text| !text.is_empty());
    Some(labels)
}

/// An output's number (an axis: its letter), with a letter before it when it is of another kind
/// than the input.
fn output_label(i18n: &I18n, output: &VirtualOutput, input: InputType) -> String {
    let (kind, id) = match output {
        VirtualOutput::Vjoy { input_type, id, .. } | VirtualOutput::Logical { input_type, id } => {
            (*input_type, *id)
        }
        VirtualOutput::Gamepad { control, .. } => {
            let key = format!("pad-{control}-short");
            let short = i18n.tr(&key);
            return if short == key {
                i18n.tr(&format!("pad-{control}"))
            } else {
                short
            };
        }
    };
    match (kind, id) {
        (InputType::Axis, 1..=6) => ["X", "Y", "Z", "Rx", "Ry", "Rz"][id as usize - 1].into(),
        (InputType::Axis, _) => super::axis_name(i18n, id),
        _ if kind == input => id.to_string(),
        (InputType::Hat, _) => format!("H{id}"),
        _ => format!("B{id}"),
    }
}
