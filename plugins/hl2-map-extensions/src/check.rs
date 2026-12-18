//! Load-time checks of a map extension against the descriptor catalog: every id it names
//! exists, storeys rise, and doors and links stand where they can be built.

use crate::Catalog;
use crate::format::{Building, Facade, InteriorDoor, Room, Storey};
use crate::geometry::Facing;

pub fn building(b: &Building, catalog: &Catalog) -> Result<(), String> {
    catalog
        .room(&b.kit)
        .ok_or(format!("{}: unknown room kit {}", b.id, b.kit))?;
    for f in &b.facades {
        facade(f, catalog)?;
    }
    let mut below = f32::NEG_INFINITY;
    for (s, st) in b.storeys.iter().enumerate() {
        if st.floor <= below || st.ceiling <= st.floor {
            return Err(format!("{}: storey {s} out of order", b.id));
        }
        below = st.ceiling;
        storey(st, b.storeys.get(s + 1).is_some(), catalog)
            .map_err(|e| format!("{} storey {s}: {e}", b.id))?;
    }
    Ok(())
}

fn facade(f: &Facade, catalog: &Catalog) -> Result<(), String> {
    for door in &f.placed {
        catalog
            .opening(&door.opening)
            .ok_or(format!("{}: unknown opening {}", f.id, door.opening))?;
    }
    if let Some(glass) = &f.glass {
        catalog
            .glass(glass)
            .ok_or(format!("{}: unknown glass {glass}", f.id))?;
    }
    if !f.openings_px.is_empty() && f.texture_px.is_none() {
        return Err(format!("{}: openings_px needs texture_px", f.id));
    }
    Facing::parse(&f.normal).ok_or(format!("{}: bad normal {}", f.id, f.normal))?;
    Ok(())
}

fn storey(st: &Storey, has_next: bool, catalog: &Catalog) -> Result<(), String> {
    for panel in [&st.floor_panel, &st.ceiling_panel].into_iter().flatten() {
        catalog
            .panel(panel)
            .ok_or(format!("unknown panel {panel}"))?;
    }
    for f in st.rooms.iter().flat_map(|r| &r.fixtures) {
        catalog
            .fixture(&f.fixture)
            .ok_or(format!("unknown fixture {}", f.fixture))?;
    }
    for door in &st.doors {
        interior_door(door, &st.rooms, catalog)?;
    }
    for link in &st.links {
        if catalog.stairs(&link.link).is_none() && catalog.ladder(&link.link).is_none() {
            return Err(format!("unknown stairs or ladder {}", link.link));
        }
        if link.yaw.rem_euclid(90.) != 0. {
            return Err(format!("{} yaw must be a multiple of 90", link.link));
        }
        if !has_next {
            return Err(format!("{} has no storey above it", link.link));
        }
        let inside = |r: &Room| (0..2).all(|a| (r.min[a]..=r.max[a]).contains(&link.origin[a]));
        if !st.rooms.iter().any(inside) {
            return Err(format!("{} stands in no room", link.link));
        }
    }
    Ok(())
}

/// The two rooms exist, face each other across a gap of at most 32 units on one axis, and
/// both span the opening along the other.
fn interior_door(door: &InteriorDoor, rooms: &[Room], catalog: &Catalog) -> Result<(), String> {
    let opening = catalog
        .opening(&door.opening)
        .ok_or(format!("unknown opening {}", door.opening))?;
    let find = |id: &str| {
        rooms
            .iter()
            .find(|r| r.id == id)
            .ok_or(format!("unknown room {id}"))
    };
    let (a, b) = (find(&door.rooms[0])?, find(&door.rooms[1])?);
    let half = opening.width / 2.;
    let fits = (0..2).any(|axis| {
        let along = 1 - axis;
        let gap = (b.min[axis] - a.max[axis]).max(a.min[axis] - b.max[axis]);
        let spans = |r: &Room| r.min[along] <= door.at - half && door.at + half <= r.max[along];
        (0. ..=32.).contains(&gap) && spans(a) && spans(b)
    });
    if !fits {
        return Err(format!(
            "door {} does not join {} and {}",
            door.opening, a.id, b.id
        ));
    }
    Ok(())
}
