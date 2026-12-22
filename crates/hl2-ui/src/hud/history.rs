//! Pickup history HUD (`CHudHistoryResource` in Source SDK `game/client/history_resource.cpp`),
//! driven by `scripts/HudLayout.res` (`HudHistoryResource`), `scripts/hud_textures.txt`,
//! `scripts/weapon_*.txt`, and `resource/hl2_english.txt`.

use super::{alpha, color, font::HudFont, number, PanelLayout, WeaponHud};
use crate::gameui::localize::Localization;
use anyhow::Result;
use glam::vec2;
use hl2_simulation::gameplay::{Inventory, PickupEvent, Weapon, IMPLEMENTED};
use source_assets::{
    keyvalues::{self, Entry},
    vpk::Vfs,
};
use source_ui::{
    canvas::{Color, MutexCell},
    font::FontFace,
};
use std::collections::BTreeMap;

const ITEM_FLAG_NOAMMOPICKUPS: u32 = 8;
const ITEM_FLAG_EXHAUSTIBLE: u32 = 16;

type ItemIcons = BTreeMap<String, (IconFont, String)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IconFont {
    Weapon,
    Small,
}

impl IconFont {
    fn from_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("WeaponIcons") {
            Some(Self::Weapon)
        } else if name.eq_ignore_ascii_case("WeaponIconsSmall") {
            Some(Self::Small)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum SlotKind {
    Ammo { ammo_type: String, count: i32 },
    AmmoDenied { ammo_type: String },
    Weapon { class: String },
    Item { class: String },
}

#[derive(Clone, Debug, PartialEq)]
struct HistorySlot {
    kind: SlotKind,
    display_until: f64,
}

#[derive(Default)]
struct HistoryState {
    slots: Vec<Option<HistorySlot>>,
    current_slot: usize,
    last_time: f64,
}

impl HistoryState {
    fn reset(&mut self) {
        self.slots.clear();
        self.current_slot = 0;
    }

    fn alloc_slot(&mut self, height: f32, gap: f32, kind: SlotKind, display_until: f64) {
        if gap > 0. && gap * (self.current_slot + 1) as f32 > height {
            self.current_slot = 0;
        }
        if self.slots.len() <= self.current_slot {
            self.slots.resize(self.current_slot + 1, None);
        }
        self.slots[self.current_slot] = Some(HistorySlot {
            kind,
            display_until,
        });
        self.current_slot += 1;
    }

    fn push_one(
        &mut self,
        event: &PickupEvent,
        weapons: &BTreeMap<String, Weapon>,
        weapon_flags: &BTreeMap<String, u32>,
        item_icons: &ItemIcons,
        layout: (f32, f32),
        (time, draw_time): (f64, f64),
    ) {
        let (height, gap) = layout;
        match event {
            PickupEvent::Weapon(class) => {
                if weapon_flags.get(class).copied().unwrap_or(0) & ITEM_FLAG_EXHAUSTIBLE != 0 {
                    return;
                }
                let duplicate =
                    self.slots.iter().flatten().any(
                        |slot| matches!(&slot.kind, SlotKind::Weapon { class: c } if c == class),
                    );
                if !duplicate {
                    self.alloc_slot(
                        height,
                        gap,
                        SlotKind::Weapon {
                            class: class.clone(),
                        },
                        time + draw_time,
                    );
                }
            }
            PickupEvent::Ammo { ammo_type, count } => {
                self.push_ammo(
                    ammo_type,
                    *count,
                    weapons,
                    weapon_flags,
                    layout,
                    time + draw_time,
                );
            }
            PickupEvent::AmmoDenied { ammo_type } => {
                self.push_ammo_denied(ammo_type, layout, time + draw_time * 0.5);
            }
            PickupEvent::Item(class) => {
                let key = class.to_ascii_lowercase();
                if item_icons.contains_key(&key) {
                    self.alloc_slot(height, gap, SlotKind::Item { class: key }, time + draw_time);
                }
            }
        }
    }

    fn push_ammo(
        &mut self,
        ammo_type: &str,
        count: i32,
        weapons: &BTreeMap<String, Weapon>,
        weapon_flags: &BTreeMap<String, u32>,
        (height, gap): (f32, f32),
        display_until: f64,
    ) {
        if count <= 0 {
            return;
        }
        let hidden = weapons.values().any(|w| {
            (w.ammo_type.eq_ignore_ascii_case(ammo_type)
                || w.secondary_ammo_type.eq_ignore_ascii_case(ammo_type))
                && weapon_flags.get(&w.class).copied().unwrap_or(0) & ITEM_FLAG_NOAMMOPICKUPS != 0
        });
        if hidden {
            return;
        }
        if let Some(i) = self.slots.iter().position(|slot| {
            matches!(slot, Some(s) if matches!(&s.kind, SlotKind::AmmoDenied { ammo_type: a } if a.eq_ignore_ascii_case(ammo_type)))
        }) {
            self.slots[i] = None;
            self.current_slot = i;
        }
        self.alloc_slot(
            height,
            gap,
            SlotKind::Ammo {
                ammo_type: ammo_type.to_owned(),
                count,
            },
            display_until,
        );
    }

    fn push_ammo_denied(&mut self, ammo_type: &str, (height, gap): (f32, f32), denied_until: f64) {
        let has_ammo = self.slots.iter().flatten().any(|s| {
            matches!(&s.kind, SlotKind::Ammo { ammo_type: a, .. } if a.eq_ignore_ascii_case(ammo_type))
        });
        if has_ammo {
            return;
        }
        if let Some(slot) = self.slots.iter_mut().flatten().find(|s| {
            matches!(&s.kind, SlotKind::AmmoDenied { ammo_type: a } if a.eq_ignore_ascii_case(ammo_type))
        }) {
            slot.display_until = denied_until;
            return;
        }
        if gap > 0. && gap * (self.current_slot + 1) as f32 > height {
            self.current_slot = 0;
        }
        if self
            .slots
            .get(self.current_slot)
            .is_some_and(Option::is_some)
        {
            return;
        }
        self.alloc_slot(
            height,
            gap,
            SlotKind::AmmoDenied {
                ammo_type: ammo_type.to_owned(),
            },
            denied_until,
        );
    }
}

struct DrawSpec<'a> {
    font: &'a HudFont,
    glyph: &'a str,
    left_ammo: Option<&'a str>,
    count: i32,
    ammo_full: bool,
    half_height: bool,
    color: Color,
}

pub(super) struct PickupHistory {
    panel: PanelLayout,
    history_gap: f32,
    icon_inset: f32,
    text_inset: f32,
    number_font: HudFont,
    text_font: HudFont,
    normal_color: Color,
    caution_color: Color,
    ammo_full: String,
    item_icons: ItemIcons,
    weapon_small: BTreeMap<String, String>,
    weapon_flags: BTreeMap<String, u32>,
    state: MutexCell<HistoryState>,
}

impl PickupHistory {
    pub(super) fn load(
        vfs: &Vfs,
        layout: &Entry,
        (fonts, settings, loc, icon_face, bold_face): (
            &Entry,
            &Entry,
            &Localization,
            FontFace,
            FontFace,
        ),
    ) -> Result<Self> {
        let entry = layout.get("HudHistoryResource");
        let panel = entry.map(PanelLayout::read).unwrap_or_else(|| PanelLayout {
            x: "r252".into(),
            y: 40.,
            width: 248.,
            height: 320.,
            text: vec2(0., 0.),
            digit: vec2(0., 0.),
            secondary: vec2(0., 0.),
        });
        let number_name = entry
            .and_then(|e| e.get("NumberFont"))
            .and_then(Entry::text)
            .unwrap_or("HudNumbersSmall");
        let text_name = entry
            .and_then(|e| e.get("TextFont"))
            .and_then(Entry::text)
            .unwrap_or("Default");
        Ok(Self {
            panel,
            history_gap: entry.map_or(42., |e| number(e, "history_gap", 42.)),
            icon_inset: entry.map_or(28., |e| number(e, "icon_inset", 28.)),
            text_inset: entry.map_or(26., |e| number(e, "text_inset", 26.)),
            number_font: HudFont::read(fonts, number_name, icon_face, 16.),
            text_font: HudFont::read(fonts, text_name, bold_face, 12.),
            normal_color: color(settings, "Normal", Color::from_rgba(255, 208, 64, 255)),
            caution_color: color(settings, "Caution", Color::from_rgba(255, 48, 0, 255)),
            ammo_full: loc.lookup("hl2_AmmoFull").unwrap_or("FULL").to_owned(),
            item_icons: load_hud_textures(vfs)?,
            weapon_small: load_weapon_small(vfs)?,
            weapon_flags: load_weapon_flags(vfs)?,
            state: MutexCell::new(HistoryState::default()),
        })
    }

    pub(super) fn push(
        &self,
        events: &[PickupEvent],
        weapons: &BTreeMap<String, Weapon>,
        time: f64,
        draw_time: f32,
    ) {
        let mut state = self.state.borrow_mut();
        if time < state.last_time {
            state.reset();
        }
        state.last_time = time;
        if events.is_empty() || draw_time <= 0. {
            return;
        }
        let layout = (self.panel.height, self.history_gap);
        for event in events {
            state.push_one(
                event,
                weapons,
                &self.weapon_flags,
                &self.item_icons,
                layout,
                (time, f64::from(draw_time)),
            );
        }
    }

    pub(super) fn draw(
        &self,
        hud: &WeaponHud,
        inv: &Inventory,
        weapons: &BTreeMap<String, Weapon>,
        time: f64,
        draw_time: f32,
    ) {
        let mut state = self.state.borrow_mut();
        if time < state.last_time {
            state.reset();
        }
        state.last_time = time;
        if state.slots.iter().all(Option::is_none) {
            return;
        }
        let clamp_max = time + f64::from(draw_time.max(0.));
        for slot in &mut state.slots {
            if let Some(entry) = slot {
                entry.display_until = entry.display_until.min(clamp_max);
                if entry.display_until <= time {
                    *slot = None;
                }
            }
        }
        if state.slots.iter().all(Option::is_none) {
            state.current_slot = 0;
            return;
        }
        if !inv.suit || inv.health <= 0. || draw_time <= 0. {
            return;
        }
        let _frame = hud.framed();
        let viewport = hud.canvas_size();
        let scale = crate::proportional::scale(viewport);
        let rect = self.panel.rect(scale, viewport);
        for (i, slot) in state.slots.iter().enumerate() {
            let Some(entry) = slot else {
                continue;
            };
            let elapsed = (entry.display_until - time) as f32;
            let alpha_frac = ((elapsed * 80.).min(255.) / 255.).clamp(0., 1.);
            let Some(spec) = self.resolve_slot(hud, inv, weapons, &entry.kind) else {
                continue;
            };
            self.paint_slot(hud, rect, scale, i, spec, alpha_frac);
        }
    }

    fn resolve_slot<'a>(
        &'a self,
        hud: &'a WeaponHud,
        inv: &Inventory,
        weapons: &'a BTreeMap<String, Weapon>,
        kind: &SlotKind,
    ) -> Option<DrawSpec<'a>> {
        match kind {
            SlotKind::Ammo { ammo_type, count } => {
                let (w, ammo_glyph) = find_weapon_for_ammo(hud, inv, weapons, ammo_type)?;
                let (glyph, left_ammo) = if w.magazine >= 0 {
                    if let Some(small) = self.weapon_small.get(&w.class) {
                        (small.as_str(), Some(ammo_glyph))
                    } else {
                        (ammo_glyph, None)
                    }
                } else {
                    (ammo_glyph, None)
                };
                Some(DrawSpec {
                    font: &hud.ammo_icon_font,
                    glyph,
                    left_ammo,
                    count: *count,
                    ammo_full: false,
                    half_height: true,
                    color: self.normal_color,
                })
            }
            SlotKind::AmmoDenied { ammo_type } => {
                let (_, ammo_glyph) = find_weapon_for_ammo(hud, inv, weapons, ammo_type)?;
                Some(DrawSpec {
                    font: &hud.ammo_icon_font,
                    glyph: ammo_glyph,
                    left_ammo: None,
                    count: 0,
                    ammo_full: true,
                    half_height: true,
                    color: self.caution_color,
                })
            }
            SlotKind::Weapon { class } => {
                let w = weapons.get(class)?;
                if w.icon.is_empty() {
                    return None;
                }
                Some(DrawSpec {
                    font: &hud.icons,
                    glyph: w.icon.as_str(),
                    left_ammo: None,
                    count: 0,
                    ammo_full: false,
                    half_height: false,
                    color: if weapon_has_ammo(inv, w, weapons) {
                        self.normal_color
                    } else {
                        self.caution_color
                    },
                })
            }
            SlotKind::Item { class } => {
                let (font_kind, glyph) = self.item_icons.get(class)?;
                let font = match font_kind {
                    IconFont::Weapon => &hud.icons,
                    IconFont::Small => &hud.ammo_icon_font,
                };
                Some(DrawSpec {
                    font,
                    glyph: glyph.as_str(),
                    left_ammo: None,
                    count: 0,
                    ammo_full: false,
                    half_height: false,
                    color: self.normal_color,
                })
            }
        }
    }

    fn paint_slot(
        &self,
        hud: &WeaponHud,
        rect: source_ui::canvas::Rect,
        scale: f32,
        index: usize,
        spec: DrawSpec<'_>,
        alpha_frac: f32,
    ) {
        let icon_w = spec.font.width(spec.glyph);
        let icon_h = spec.font.gdi_height();
        let mut y = rect.y + rect.h - self.history_gap * scale * (index + 1) as f32;
        if spec.half_height {
            y += icon_h * 0.5;
        }
        let x = rect.x + rect.w - icon_w - self.icon_inset * scale;
        let clr = alpha(spec.color, alpha_frac);
        hud.canvas.additive(true);
        spec.font.draw(spec.glyph, x, y, clr);
        if let Some(ammo) = spec.left_ammo {
            let aw = hud.ammo_icon_font.width(ammo);
            hud.ammo_icon_font.draw(ammo, x - aw * 1.25, y, clr);
        }
        let text_x = rect.x + rect.w - self.text_inset * scale;
        if spec.count > 0 {
            let ty = y - (self.number_font.gdi_height() - icon_h) * 0.5;
            self.number_font
                .draw(&spec.count.to_string(), text_x, ty, clr);
        } else if spec.ammo_full {
            let ty = y - (self.text_font.gdi_height() - icon_h) * 0.5;
            self.text_font.draw(&self.ammo_full, text_x, ty, clr);
        }
        hud.canvas.additive(false);
    }
}

fn find_weapon_for_ammo<'a>(
    hud: &'a WeaponHud,
    inv: &Inventory,
    weapons: &'a BTreeMap<String, Weapon>,
    ammo_type: &str,
) -> Option<(&'a Weapon, &'a str)> {
    for class in inv.owned.keys() {
        let Some(w) = weapons.get(class) else {
            continue;
        };
        if w.ammo_type.eq_ignore_ascii_case(ammo_type) {
            if let Some(glyph) = hud.ammo_icons.get(&w.class) {
                return Some((w, glyph.as_str()));
            }
        } else if w.secondary_ammo_type.eq_ignore_ascii_case(ammo_type) {
            if let Some(glyph) = hud.secondary_ammo_icons.get(&w.class) {
                return Some((w, glyph.as_str()));
            }
        }
    }
    None
}

fn weapon_has_ammo(inv: &Inventory, weapon: &Weapon, weapons: &BTreeMap<String, Weapon>) -> bool {
    let uses_primary =
        !weapon.ammo_type.is_empty() && !weapon.ammo_type.eq_ignore_ascii_case("none");
    let uses_secondary = !weapon.secondary_ammo_type.is_empty()
        && !weapon.secondary_ammo_type.eq_ignore_ascii_case("none");
    if !uses_primary && !uses_secondary {
        return true;
    }
    inv.owned.get(&weapon.class).copied().unwrap_or(0) > 0
        || (uses_primary && inv.reserve_for(&weapon.class, weapons) > 0)
        || (uses_secondary && inv.secondary_for(&weapon.class, weapons) > 0)
}

fn load_hud_textures(vfs: &Vfs) -> Result<ItemIcons> {
    let mut map = BTreeMap::new();
    let Some(bytes) = vfs.read("scripts/hud_textures.txt")? else {
        return Ok(map);
    };
    let Some(root) = keyvalues::parse_resource(&bytes)?.into_iter().next() else {
        return Ok(map);
    };
    let Some(textures) = root.get("TextureData") else {
        return Ok(map);
    };
    for child in textures.children() {
        let font = child
            .get("font")
            .and_then(Entry::text)
            .and_then(IconFont::from_name);
        let glyph = child.get("character").and_then(Entry::text);
        if let (Some(font), Some(glyph)) = (font, glyph) {
            map.insert(child.key.to_ascii_lowercase(), (font, glyph.into()));
        }
    }
    Ok(map)
}

fn load_weapon_small(vfs: &Vfs) -> Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for class in IMPLEMENTED {
        if let Some(bytes) = vfs.read(&format!("scripts/{class}.txt"))? {
            if let Some(glyph) = keyvalues::parse_resource(&bytes)?
                .first()
                .and_then(|r| r.get("TextureData"))
                .and_then(|t| t.get("weapon_small"))
                .and_then(|e| e.get("character"))
                .and_then(Entry::text)
            {
                map.insert(class.into(), glyph.into());
            }
        }
    }
    Ok(map)
}

fn load_weapon_flags(vfs: &Vfs) -> Result<BTreeMap<String, u32>> {
    let mut map = BTreeMap::new();
    for class in IMPLEMENTED {
        if let Some(bytes) = vfs.read(&format!("scripts/{class}.txt"))? {
            if let Some(flags) = keyvalues::parse_resource(&bytes)?
                .first()
                .and_then(|r| r.get("item_flags"))
                .and_then(Entry::text)
                .and_then(|s| s.parse::<u32>().ok())
            {
                map.insert(class.into(), flags);
            }
        }
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_weapons() -> BTreeMap<String, Weapon> {
        let mut weapons = BTreeMap::new();
        weapons.insert(
            "weapon_pistol".into(),
            Weapon {
                class: "weapon_pistol".into(),
                icon: "d".into(),
                ammo_type: "Pistol".into(),
                ammo_max: 150,
                magazine: 18,
                ..Weapon::default()
            },
        );
        weapons.insert(
            "weapon_frag".into(),
            Weapon {
                class: "weapon_frag".into(),
                icon: "k".into(),
                ammo_type: "Grenade".into(),
                ammo_max: 5,
                magazine: -1,
                ..Weapon::default()
            },
        );
        weapons
    }

    fn empty_state() -> (HistoryState, BTreeMap<String, u32>, ItemIcons) {
        let mut flags = BTreeMap::new();
        flags.insert("weapon_pistol".into(), 0);
        flags.insert("weapon_frag".into(), ITEM_FLAG_EXHAUSTIBLE);
        let mut items = BTreeMap::new();
        items.insert("item_healthkit".into(), (IconFont::Weapon, "+".into()));
        items.insert("item_battery".into(), (IconFont::Weapon, "*".into()));
        (HistoryState::default(), flags, items)
    }

    #[test]
    fn history_slots_wrap_dedup_and_handle_denied_ammo() {
        let weapons = test_weapons();
        let (mut state, flags, items) = empty_state();
        let layout = (320., 56.);

        // Exhaustible weapons are skipped.
        state.push_one(
            &PickupEvent::Weapon("weapon_frag".into()),
            &weapons,
            &flags,
            &items,
            layout,
            (1.0, 5.0),
        );
        assert!(state.slots.is_empty());

        // Weapon dedup + item without icon in hud_textures.txt skipped.
        state.push_one(
            &PickupEvent::Weapon("weapon_pistol".into()),
            &weapons,
            &flags,
            &items,
            layout,
            (1.0, 5.0),
        );
        state.push_one(
            &PickupEvent::Weapon("weapon_pistol".into()),
            &weapons,
            &flags,
            &items,
            layout,
            (1.0, 5.0),
        );
        state.push_one(
            &PickupEvent::Item("item_healthvial".into()),
            &weapons,
            &flags,
            &items,
            layout,
            (1.0, 5.0),
        );
        assert_eq!(state.slots.len(), 1);

        // Fill up slots 1..4 so 5 slots total (0..=4) before wrap.
        state.push_one(
            &PickupEvent::AmmoDenied {
                ammo_type: "Pistol".into(),
            },
            &weapons,
            &flags,
            &items,
            layout,
            (2.0, 5.0),
        );
        assert_eq!(state.current_slot, 2);
        assert_eq!(
            state.slots[1].as_ref().unwrap().display_until,
            4.5,
            "AmmoDenied uses half of hud_drawhistory_time"
        );
        // Refreshing AmmoDenied updates timer in place.
        state.push_one(
            &PickupEvent::AmmoDenied {
                ammo_type: "pistol".into(),
            },
            &weapons,
            &flags,
            &items,
            layout,
            (3.0, 5.0),
        );
        assert_eq!(state.slots[1].as_ref().unwrap().display_until, 5.5);

        // Picking up Pistol ammo replaces the AmmoDenied slot in-place.
        state.push_one(
            &PickupEvent::Ammo {
                ammo_type: "Pistol".into(),
                count: 20,
            },
            &weapons,
            &flags,
            &items,
            layout,
            (3.0, 5.0),
        );
        assert!(matches!(
            &state.slots[1].as_ref().unwrap().kind,
            SlotKind::Ammo { count: 20, .. }
        ));
        // AmmoDenied while Ammo is already listed is ignored.
        state.push_one(
            &PickupEvent::AmmoDenied {
                ammo_type: "Pistol".into(),
            },
            &weapons,
            &flags,
            &items,
            layout,
            (3.5, 5.0),
        );
        assert_eq!(state.slots.len(), 2);

        // Fill remaining rows 2, 3, 4 and wrap to 0 on row 5 (6th slot).
        for _ in 0..3 {
            state.push_one(
                &PickupEvent::Item("item_healthkit".into()),
                &weapons,
                &flags,
                &items,
                layout,
                (4.0, 5.0),
            );
        }
        assert_eq!(state.slots.len(), 5);
        assert_eq!(state.current_slot, 5);
        // AmmoDenied will NOT overwrite live slot 0 after wrapping.
        state.push_one(
            &PickupEvent::AmmoDenied {
                ammo_type: "Buckshot".into(),
            },
            &weapons,
            &flags,
            &items,
            layout,
            (4.0, 5.0),
        );
        assert!(matches!(
            &state.slots[0].as_ref().unwrap().kind,
            SlotKind::Weapon { class } if class == "weapon_pistol"
        ));
        // Item DOES overwrite slot 0 after wrapping.
        state.push_one(
            &PickupEvent::Item("item_battery".into()),
            &weapons,
            &flags,
            &items,
            layout,
            (4.0, 5.0),
        );
        assert!(matches!(
            &state.slots[0].as_ref().unwrap().kind,
            SlotKind::Item { class } if class == "item_battery"
        ));
    }

    #[test]
    fn owned_hud_textures_resolve_battery_and_healthkit_only() {
        let Ok(root) = source_assets::install::discover() else {
            return;
        };
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let items = load_hud_textures(&vfs).unwrap();
        assert_eq!(
            items.get("item_battery"),
            Some(&(IconFont::Weapon, "*".into()))
        );
        assert_eq!(
            items.get("item_healthkit"),
            Some(&(IconFont::Weapon, "+".into()))
        );
        assert!(!items.contains_key("item_healthvial"));
        let small = load_weapon_small(&vfs).unwrap();
        assert_eq!(small.get("weapon_pistol"), Some(&"d".into()));
        let flags = load_weapon_flags(&vfs).unwrap();
        assert_eq!(flags.get("weapon_frag"), Some(&18));
    }
}
