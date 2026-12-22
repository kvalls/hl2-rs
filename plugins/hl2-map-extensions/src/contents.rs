//! What stands in an opening: its descriptor with what the map file chose, at the size it gets,
//! checked. Doors and windows end here as the same few things: models, fixed bars, a leaf that
//! moves, and panes.

use crate::Catalog;
use crate::bars::{bounds, centre};
use crate::format::{LeafKit, Motion, Picture};
use crate::layout::WallOpening;
use crate::window::{Grid, Pane, WindowFrame, WindowKit, outline, rectangle};
use glam::Vec2;

/// The glass of a window in a door that names none.
const WINDOW_GLASS: &str = "glass.window";

#[derive(Clone, Debug)]
pub struct Contents {
    pub id: String,
    pub hardware: crate::handles::Hardware,
    /// The size of the hole.
    pub width: f32,
    pub height: f32,
    /// Entity descriptors: a door that is a model, or a window's frame.
    pub entities: Vec<String>,
    /// How far the arch over the hole rises, if it has one.
    pub rise: Option<f32>,
    /// The bars of a fixed window, and what they show instead of their panel.
    pub frame: Option<WindowFrame>,
    pub picture: Option<Picture>,
    /// What moves: a door, or a window with its casing.
    pub leaf: Option<LeafKit>,
    /// Fixed glass stays in the opening even if a separate leaf moves.
    pub panes: Vec<Glazed>,
    pub leaf_panes: Vec<Glazed>,
    /// Where it is placed, over those of its models.
    pub look: crate::looks::ModelLook,
}

/// A pane with its glass: a convex outline about the middle of the opening, counterclockwise in
/// the wall's tangent plane.
#[derive(Clone, Debug)]
pub struct Glazed {
    pub outline: Vec<Vec2>,
    pub glass: String,
    /// How far its texture is turned, in degrees clockwise as seen from where it is listed.
    pub angle: f32,
}

impl Contents {
    pub fn size(&self) -> Vec2 {
        Vec2::new(self.width, self.height)
    }

    fn new(id: &str, size: Vec2) -> Self {
        Self {
            id: id.to_owned(),
            hardware: crate::handles::Hardware::None,
            width: size.x,
            height: size.y,
            entities: Vec::new(),
            rise: None,
            frame: None,
            picture: None,
            leaf: None,
            panes: Vec::new(),
            leaf_panes: Vec::new(),
            look: Default::default(),
        }
    }

    fn small(&self) -> String {
        let (width, height) = (self.width, self.height);
        format!("{} does not fit {width} by {height}", self.id)
    }
}

/// What the opening `o` of a map file places: a `window` or an `opening` descriptor, at its own
/// size or the one the file gives, or one of glass or a leaf alone at the file's. `right` says
/// which way along its wall's first tangent is right for whoever sees it as the file lists it.
pub(crate) fn of(o: &WallOpening, catalog: &Catalog, right: f32) -> Result<Contents, String> {
    let mut contents = resolve(o, catalog, right)?;
    contents.hardware = crate::handles::resolve(o, &contents, catalog)?;
    let mut kits = contents.entities.iter().filter_map(|e| catalog.entity(e));
    if !o.look.is_none() && !kits.any(crate::format::EntityKit::has_model) {
        return Err(format!("look: {} has no model", contents.id));
    }
    contents.look = o.look;
    Ok(contents)
}

fn resolve(o: &WallOpening, catalog: &Catalog, right: f32) -> Result<Contents, String> {
    let id = &o.opening;
    let sized = |own: [Option<f32>; 2]| match (o.width.or(own[0]), o.height.or(own[1])) {
        (Some(width), Some(height)) => Ok(Vec2::new(width, height)),
        _ => Err(format!("{id} needs a width and a height")),
    };
    if let Some(kit) = catalog.window(id) {
        if o.windows.is_some() {
            return Err(format!(
                "{id} has panes of its own; \"windows\" are for a door"
            ));
        }
        let glass = o.glass.as_ref().unwrap_or(&kit.glass);
        let glazing = (glass.as_str(), o.angle.unwrap_or(kit.angle));
        let window = window(kit, sized([kit.width, kit.height])?, glazing, right)?;
        known(&window, catalog)?;
        return Ok(window);
    }
    if o.glass.is_some() || (o.angle.is_some() && catalog.glass(id).is_none()) {
        return Err(format!("{id} is not a window, whose glass can be chosen"));
    }
    if let Some(own) = catalog.opening(id) {
        let size = sized([Some(own.width), Some(own.height)])?;
        let given = Vec2::new(own.width, own.height);
        if size != given && !own.entities.is_empty() {
            return Err(format!(
                "{id} is made of models, which keep their size: {} wide and {} high",
                own.width, own.height
            ));
        }
        let mut contents = Contents::new(id, size);
        contents.entities.clone_from(&own.entities);
        if let Some(glass) = &own.glass {
            contents.panes = vec![bare(glass, size, 0.)];
        }
        let leaf = own.leaf.as_deref().and_then(|l| catalog.leaf(l));
        return with_leaf(contents, leaf, (o, right), catalog);
    }
    if catalog.glass(id).is_some() {
        let size = sized([None; 2])?;
        let mut contents = Contents::new(id, size);
        contents.panes = vec![bare(id, size, o.angle.unwrap_or(0.))];
        return with_leaf(contents, None, (o, right), catalog);
    }
    let leaf = catalog.leaf(id).ok_or(format!("unknown opening {id}"))?;
    let contents = Contents::new(id, sized([None; 2])?);
    with_leaf(contents, Some(leaf), (o, right), catalog)
}

fn bare(glass: &str, size: Vec2, angle: f32) -> Glazed {
    Glazed {
        outline: outline(size, None),
        glass: glass.to_owned(),
        angle,
    }
}

fn known(contents: &Contents, catalog: &Catalog) -> Result<(), String> {
    let mut panes = contents.panes.iter().chain(&contents.leaf_panes);
    match panes.find(|p| catalog.glass(&p.glass).is_none()) {
        Some(pane) => Err(format!("{}: unknown glass {}", contents.id, pane.glass)),
        None => Ok(()),
    }
}

/// Puts a door's leaf into `contents`, with the windows of the map file or its own.
fn with_leaf(
    mut contents: Contents,
    leaf: Option<&LeafKit>,
    (o, right): (&WallOpening, f32),
    catalog: &Catalog,
) -> Result<Contents, String> {
    let Some(leaf) = leaf else {
        return match o.windows {
            Some(_) => Err(format!("{} has no leaf to put a window in", contents.id)),
            None => Ok(contents),
        };
    };
    let size = contents.size();
    let windows = o.windows.as_deref().unwrap_or(&leaf.windows);
    if leaf.paired
        && (leaf.classname != "func_door_rotating"
            || !matches!(leaf.motion, Motion::Turn(_))
            || !windows.is_empty()
            || o.hinge.is_some()
            || size.x <= 2. * leaf.thickness)
    {
        return Err(
            "paired needs a solid rotating door with room for two leaves and automatic hinges"
                .into(),
        );
    }
    if size.min_element() <= 0. {
        return Err(contents.small());
    }
    let glazing = (WINDOW_GLASS, 0.);
    contents.leaf_panes = listed(windows, (size, None), glazing, right)
        .map_err(|e| format!("{e} the leaf, {} by {}", size.x, size.y))?;
    contents.leaf = Some(leaf.clone());
    known(&contents, catalog)?;
    Ok(contents)
}

/// A window at a size, its panes in `glass`, turned by `angle`, where they name none.
pub(crate) fn window(
    kit: &WindowKit,
    size: Vec2,
    (glass, angle): (&str, f32),
    right: f32,
) -> Result<Contents, String> {
    let mut contents = Contents::new(&kit.id, size);
    let around = kit.casing.as_ref().map_or(0., |c| c.width);
    // What its casing leaves of the opening.
    let size = size - 2. * around;
    let width = kit.frame.as_ref().map_or(0., |f| f.width);
    let stop = kit.casing.as_ref().map_or(0., |c| c.stop);
    if size.min_element() <= 2. * width.max(stop) {
        return Err(contents.small());
    }
    let rise = kit.shape.rise();
    if let Some(rise) = rise.filter(|rise| *rise >= size.y) {
        return Err(format!(
            "its arch rises {rise}, and it is only {} high",
            size.y
        ));
    }
    let panes = match (&kit.panes, &kit.grid) {
        (Some(panes), _) => listed(panes, (size, rise), (glass, angle), right)
            .map_err(|e| format!("{e} its frame, {} by {}", size.x, size.y))?,
        (None, grid) => {
            let one = Grid::one();
            let grid = grid.as_ref().unwrap_or(&one);
            gridded(grid, (size, rise, width), (glass, angle), right)
                .ok_or_else(|| contents.small() + ": there is no room for its panes")?
        }
    };
    contents.rise = rise;
    match kit.leaf() {
        Some(leaf) => {
            contents.leaf = Some(leaf);
            contents.leaf_panes = panes;
        }
        None => {
            contents.panes = panes;
            contents.frame.clone_from(&kit.frame);
            contents.picture.clone_from(&kit.picture);
        }
    }
    Ok(contents)
}

/// The panes of a grid in a frame `around` wide, or none if one of them has no size.
fn gridded(
    grid: &Grid,
    (size, rise, around): (Vec2, Option<f32>, f32),
    (glass, angle): (&str, f32),
    right: f32,
) -> Option<Vec<Glazed>> {
    let outlines = grid.panes(size, rise, around);
    let open = |o: &Vec<Vec2>| o[0].x < o[1].x && o[2..].iter().all(|p| p.y > o[0].y);
    if !outlines.iter().all(open) {
        return None;
    }
    let glazed = outlines.into_iter().enumerate().map(|(n, outline)| {
        // Columns count from the left as seen, and the panes along the wall's first tangent.
        let along = n % grid.columns;
        let column = match right > 0. {
            true => along + 1,
            false => grid.columns - along,
        };
        let at = (column, n / grid.columns + 1);
        let own = grid.panes.iter().find(|p| (p.column, p.row) == at);
        let chosen = own.and_then(|p| p.glass.as_deref());
        Glazed {
            outline,
            glass: chosen.unwrap_or(glass).to_owned(),
            angle: own.and_then(|p| p.angle).unwrap_or(angle),
        }
    });
    Some(glazed.collect())
}

/// Panes one by one in what is `size` big, each inside it and beside the others. An error is the
/// start of a sentence that ends with what they are in.
fn listed(
    panes: &[Pane],
    (size, rise): (Vec2, Option<f32>),
    (glass, angle): (&str, f32),
    right: f32,
) -> Result<Vec<Glazed>, String> {
    let whole = outline(size, rise);
    let edges = whole.iter().zip(whole.iter().cycle().skip(1));
    let within = |p: &Vec2| edges.clone().all(|(&a, &b)| (b - a).perp_dot(*p - a) > 0.);
    let mut glazed: Vec<Glazed> = Vec::with_capacity(panes.len());
    for pane in panes {
        let min = Vec2::new(pane.x, pane.y);
        let max = min + Vec2::new(pane.width, pane.height);
        let said = format!(
            "a pane of its glass, {} to {} across and {} to {} up,",
            min.x, max.x, min.y, max.y
        );
        let (low, high) = (min - size / 2., max - size / 2.);
        let outline = match right > 0. {
            true => rectangle(low, high),
            false => rectangle(Vec2::new(-high.x, low.y), Vec2::new(-low.x, high.y)),
        };
        if !(max.cmpgt(min).all() && outline.iter().all(within)) {
            return Err(format!("{said} does not fit inside"));
        }
        let (low, high) = bounds(&outline);
        let over = |other: &Glazed| {
            let (lo, hi) = bounds(&other.outline);
            lo.cmplt(high).all() && low.cmplt(hi).all()
        };
        if glazed.iter().any(over) {
            return Err(format!("{said} lies over another in"));
        }
        glazed.push(Glazed {
            outline,
            glass: pane.glass.as_deref().unwrap_or(glass).to_owned(),
            angle: pane.angle.unwrap_or(angle),
        });
    }
    Ok(glazed)
}

impl Glazed {
    pub fn outlines(panes: &[Self]) -> Vec<&[Vec2]> {
        panes.iter().map(|p| p.outline.as_slice()).collect()
    }

    /// Its middle, and its outline about that.
    pub fn about_middle(&self) -> (Vec2, Vec<Vec2>) {
        let middle = centre(&self.outline);
        let outline = self.outline.iter().map(|&p| p - middle).collect();
        (middle, outline)
    }
}
