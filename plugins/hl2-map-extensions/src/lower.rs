//! Lowers a building tree (`layout`) to the world-space plan the builders use (`plan`), checking
//! it against the descriptor catalog on the way. Every derived fact is worked out here once:
//! the style each surface inherits, the facade each wall opening is cut through, the world
//! position of everything placed relative to a room. Errors name the path of what is wrong
//! (`station_west/ground/hall/wall_max_x/openings/0`).

use crate::Catalog;
use crate::format::{Facade, Motion};
use crate::geometry::Facing;
use crate::layout::{self, SIDES, Style};
use crate::plan::{self, InteriorDoor, Panels, PlacedLink, PlacedOpening, RoomFixture};

/// Rooms facing each other across at most this gap can be joined by an opening.
pub(crate) const MAX_GAP: f32 = 32.;

pub fn building(b: &layout::Building, catalog: &Catalog) -> Result<plan::Building, String> {
    let kit = catalog
        .room(&b.kit)
        .ok_or(format!("{}: unknown room kit {}", b.id, b.kit))?;
    let base = Style {
        walls: Some(kit.walls.clone()),
        floor: Some(kit.floor.clone()),
        ceiling: Some(kit.ceiling.clone()),
        thickness: None,
    };
    let style = b.style.over(&base);
    let mut facades = Vec::new();
    for f in &b.facades {
        facade(f, catalog).map_err(|e| format!("{}/facades/{}: {e}", b.id, f.id))?;
        let path = format!("{}/facades/{}", b.id, f.id);
        facades.push(Facade { path, ..f.clone() });
    }
    let mut storeys: Vec<plan::Storey> = Vec::new();
    for (s, st) in b.storeys.iter().enumerate() {
        let path = format!(
            "{}/{}",
            b.id,
            st.id.clone().unwrap_or_else(|| s.to_string())
        );
        let below = storeys.last().map_or(f32::NEG_INFINITY, |p| p.ceiling);
        if st.z[0] <= below || st.z[1] <= st.z[0] {
            return Err(format!("{path}: storey heights out of order"));
        }
        let style = st.style.over(&style);
        let mut lowered = plan::Storey {
            path: path.clone(),
            floor: st.z[0],
            ceiling: st.z[1],
            rooms: Vec::new(),
            doors: Vec::new(),
            links: Vec::new(),
        };
        for room in &st.rooms {
            let path = format!("{path}/{}", room.id);
            let site = Site {
                storey: st,
                above: b.storeys.get(s + 1),
                path: &path,
            };
            let room = lower_room(room, &style, site, catalog, &mut facades, &mut lowered)?;
            lowered.rooms.push(room);
        }
        check_doors_once(&lowered, &path)?;
        storeys.push(lowered);
    }
    crate::slide::check(b, catalog)?;
    Ok(plan::Building {
        id: b.id.clone(),
        kit: b.kit.clone(),
        facades,
        storeys,
    })
}

fn facade(f: &Facade, catalog: &Catalog) -> Result<(), String> {
    if let Some(glass) = &f.glass {
        catalog
            .glass(glass)
            .ok_or(format!("unknown glass {glass}"))?;
    }
    if let Some(leaf) = &f.leaf {
        let kit = catalog.leaf(leaf).ok_or(format!("unknown leaf {leaf}"))?;
        if f.glass.is_some() {
            return Err("glass and leaf both fill its openings".to_owned());
        }
        if matches!(kit.motion, Motion::Slide(_)) {
            return Err(format!("{leaf} slides: place it in a room's wall"));
        }
    }
    if let Some(panel) = &f.panel {
        catalog
            .panel(panel)
            .ok_or(format!("unknown panel {panel}"))?;
    }
    if !f.openings_px.is_empty() && f.texture_px.is_none() {
        return Err("openings_px needs texture_px".to_owned());
    }
    match Facing::parse(&f.normal) {
        Some(facing) if facing.axis < 2 => Ok(()),
        _ => Err(format!("bad normal {}", f.normal)),
    }
}

/// Where a room is lowered: its storey, the storey above it and its path.
#[derive(Clone, Copy)]
struct Site<'a> {
    storey: &'a layout::Storey,
    above: Option<&'a layout::Storey>,
    path: &'a str,
}

/// A room's panels, fixtures, openings and links, the openings and links recorded on the
/// storey (`out`) or the facade they are cut through.
fn lower_room(
    room: &layout::Room,
    style: &Style,
    site: Site,
    catalog: &Catalog,
    facades: &mut [Facade],
    out: &mut plan::Storey,
) -> Result<plan::Room, String> {
    let path = site.path;
    if (0..2).any(|a| room.max[a] <= room.min[a]) {
        return Err(format!("{path}: max must exceed min"));
    }
    let style = room.style.over(style);
    let panels = panels(room, &style, catalog).map_err(|e| format!("{path}: {e}"))?;
    let mut fixtures = Vec::new();
    for (surface, s) in [("ceiling", &room.ceiling), ("floor", &room.floor)] {
        let listed = s.iter().flat_map(|s| &s.fixtures);
        let at = format!("{path}/{surface}");
        fixtures.extend(lower_fixtures(listed, surface, &at, catalog)?);
    }
    for (side, key, wall) in room.walls() {
        let at = format!("{path}/{key}");
        fixtures.extend(lower_fixtures(wall.fixtures.iter(), side, &at, catalog)?);
        for (n, opening) in wall.openings.iter().enumerate() {
            let at = format!("{at}/openings/{n}");
            let wall = WallSite { room, side, site };
            lower_opening(opening, (wall, &at), catalog, facades, out)
                .map_err(|e| format!("{at}: {e}"))?;
        }
    }
    for (n, link) in room.links.iter().enumerate() {
        let name = link.id.clone().unwrap_or_else(|| n.to_string());
        let at = format!("{path}/links/{name}");
        let placed = lower_link(link, room, site, catalog).map_err(|e| format!("{at}: {e}"))?;
        out.links.push(PlacedLink { path: at, ..placed });
    }
    Ok(plan::Room {
        id: room.id.clone(),
        min: room.min,
        max: room.max,
        panels,
        fixtures,
    })
}

/// Floor, ceiling and wall panels through the cascade, each wall with its slab thickness.
fn panels(room: &layout::Room, style: &Style, catalog: &Catalog) -> Result<Panels, String> {
    let known = |id: &str| {
        catalog
            .panel(id)
            .map(|p| (id.to_owned(), p.thickness))
            .ok_or(format!("unknown panel {id}"))
    };
    let pick = |own: Option<&String>, inherited: &Option<String>| {
        known(own.or(inherited.as_ref()).map_or("", String::as_str))
    };
    let floor = pick(
        room.floor.as_ref().and_then(|s| s.panel.as_ref()),
        &style.floor,
    )?
    .0;
    let ceiling = pick(
        room.ceiling.as_ref().and_then(|s| s.panel.as_ref()),
        &style.ceiling,
    )?
    .0;
    let mut walls = Vec::new();
    for side in SIDES {
        let wall = room.wall(side);
        let (id, own) = pick(wall.and_then(|w| w.panel.as_ref()), &style.walls)?;
        let thickness = wall
            .and_then(|w| w.thickness)
            .or(style.thickness)
            .unwrap_or(own);
        walls.push((id, thickness));
    }
    let walls = walls.try_into().expect("four sides");
    Ok(Panels {
        floor,
        ceiling,
        walls,
    })
}

fn lower_fixtures<'a>(
    listed: impl Iterator<Item = &'a layout::Fixture>,
    surface: &str,
    path: &str,
    catalog: &Catalog,
) -> Result<Vec<RoomFixture>, String> {
    listed
        .enumerate()
        .map(|(n, f)| {
            catalog.fixture(&f.fixture).ok_or(format!(
                "{path}/fixtures/{n}: unknown fixture {}",
                f.fixture
            ))?;
            Ok(RoomFixture {
                fixture: f.fixture.clone(),
                surface: surface.to_owned(),
                at: f.at,
            })
        })
        .collect()
}

/// A wall of a room: the room, its side and where the room stands.
#[derive(Clone, Copy)]
struct WallSite<'a> {
    room: &'a layout::Room,
    side: &'static str,
    site: Site<'a>,
}

impl WallSite<'_> {
    fn facing(&self) -> Facing {
        Facing::parse(self.side).expect("a wall side")
    }
    /// The axis the wall runs along.
    fn along(&self) -> usize {
        1 - self.facing().axis
    }
    /// The wall's plane coordinate.
    fn plane(&self) -> f32 {
        let f = self.facing();
        if f.sign > 0. {
            self.room.max[f.axis]
        } else {
            self.room.min[f.axis]
        }
    }
}

/// An opening fits its wall, then joins the room it names or is bound to the one facade whose
/// cut holds it.
fn lower_opening(
    opening: &layout::WallOpening,
    (wall, path): (WallSite, &str),
    catalog: &Catalog,
    facades: &mut [Facade],
    out: &mut plan::Storey,
) -> Result<(), String> {
    let size = catalog
        .opening(&opening.opening)
        .ok_or(format!("unknown opening {}", opening.opening))?;
    let (room, storey) = (wall.room, wall.site.storey);
    let along = wall.along();
    let length = room.max[along] - room.min[along];
    let half = size.width / 2.;
    if opening.at - half < 0. || opening.at + half > length {
        return Err(format!(
            "{} wide at {} does not fit the {length}-unit wall",
            size.width, opening.at
        ));
    }
    if opening.sill < 0. || opening.sill + size.height > storey.z[1] - storey.z[0] {
        return Err(format!(
            "{} tall at sill {} does not fit the storey",
            size.height, opening.sill
        ));
    }
    let world_at = room.min[along] + opening.at;
    if let Some(to) = &opening.to {
        let other = storey
            .rooms
            .iter()
            .find(|r| &r.id == to)
            .ok_or(format!("unknown room {to}"))?;
        joins(wall, other, (world_at, half))?;
        out.doors.push(InteriorDoor {
            path: path.to_owned(),
            opening: opening.opening.clone(),
            rooms: [room.id.clone(), to.clone()],
            at: world_at,
            sill: opening.sill,
            slide: opening.slide,
        });
        return Ok(());
    }
    let centre = [world_at, storey.z[0] + opening.sill + size.height / 2.];
    let bound: Vec<usize> = (0..facades.len())
        .filter(|&i| holds(&facades[i], wall, centre))
        .collect();
    let [index] = bound[..] else {
        return Err(match bound.len() {
            0 => "no facade on this wall holds it, and it has no `to` room".to_owned(),
            _ => "more than one facade holds it".to_owned(),
        });
    };
    facades[index].placed.push(PlacedOpening {
        opening: opening.opening.clone(),
        at: [world_at, storey.z[0] + opening.sill],
        slide: opening.slide,
    });
    Ok(())
}

/// The room across the wall faces it within the joining gap and spans the opening.
fn joins(wall: WallSite, other: &layout::Room, (at, half): (f32, f32)) -> Result<(), String> {
    let facing = wall.facing();
    let (axis, along) = (facing.axis, wall.along());
    let gap = if facing.sign > 0. {
        other.min[axis] - wall.room.max[axis]
    } else {
        wall.room.min[axis] - other.max[axis]
    };
    let spans = other.min[along] <= at - half && at + half <= other.max[along];
    if (0. ..=MAX_GAP).contains(&gap) && spans {
        Ok(())
    } else {
        Err(format!("{} is not across this wall", other.id))
    }
}

/// The facade faces the same way as the wall, its inner face lies in the wall's plane, and its
/// cut (the face and the brushes it goes through) holds the opening's centre `[along, up]`.
fn holds(facade: &Facade, wall: WallSite, centre: [f32; 2]) -> bool {
    let Some(normal) = Facing::parse(&facade.normal) else {
        return false;
    };
    let facing = wall.facing();
    if normal != facing {
        return false;
    }
    let boxes = facade.cut_brushes.iter().chain([&facade.face_box]);
    let (lo, hi) = boxes.clone().fold((f32::MAX, f32::MIN), |(lo, hi), b| {
        (lo.min(b[0][facing.axis]), hi.max(b[1][facing.axis]))
    });
    let inner = if facing.sign > 0. { lo } else { hi };
    let along = wall.along();
    (inner - wall.plane()).abs() < 0.5
        && boxes.into_iter().any(|b| {
            (b[0][along]..=b[1][along]).contains(&centre[0])
                && (b[0][2]..=b[1][2]).contains(&centre[1])
        })
}

/// A stairs or ladder stands inside its room, climbs to a storey above, and its foot lies
/// under a room of that storey.
fn lower_link(
    link: &layout::Link,
    room: &layout::Room,
    site: Site,
    catalog: &Catalog,
) -> Result<PlacedLink, String> {
    if catalog.stairs(&link.link).is_none() && catalog.ladder(&link.link).is_none() {
        return Err(format!("unknown stairs or ladder {}", link.link));
    }
    if link.yaw.rem_euclid(90.) != 0. {
        return Err("yaw must be a multiple of 90".to_owned());
    }
    let foot = [room.min[0] + link.at[0], room.min[1] + link.at[1]];
    if (0..2).any(|a| !(room.min[a]..=room.max[a]).contains(&foot[a])) {
        return Err(format!("at {:?} is outside the room", link.at));
    }
    let above = site.above.ok_or("no storey above it")?;
    let under = |r: &layout::Room| (0..2).all(|a| (r.min[a]..=r.max[a]).contains(&foot[a]));
    if !above.rooms.iter().any(under) {
        return Err("no room above its foot".to_owned());
    }
    Ok(PlacedLink {
        path: String::new(),
        link: link.link.clone(),
        origin: [foot[0], foot[1], site.storey.z[0]],
        yaw: link.yaw,
    })
}

/// An opening between two rooms is declared once: from one room, not again from the other.
fn check_doors_once(storey: &plan::Storey, path: &str) -> Result<(), String> {
    for (i, a) in storey.doors.iter().enumerate() {
        let twice = storey.doors[i + 1..].iter().any(|b| {
            b.rooms[0] == a.rooms[1] && b.rooms[1] == a.rooms[0] && (b.at - a.at).abs() < 1.
        });
        if twice {
            return Err(format!(
                "{path}: the opening between {} and {} at {} is declared from both rooms",
                a.rooms[0], a.rooms[1], a.at
            ));
        }
    }
    Ok(())
}
