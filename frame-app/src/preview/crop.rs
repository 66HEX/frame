pub const MIN_CROP: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DragHandle {
    Move,
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviewRotation {
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl From<&str> for PreviewRotation {
    fn from(value: &str) -> Self {
        match value.trim() {
            "90" => Self::Deg90,
            "180" => Self::Deg180,
            "270" => Self::Deg270,
            _ => Self::Deg0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AspectOption {
    pub id: &'static str,
    pub display: &'static str,
    pub ratio: Option<f64>,
}

pub const ASPECT_OPTIONS: [AspectOption; 16] = [
    AspectOption {
        id: "free",
        display: "Free",
        ratio: None,
    },
    AspectOption {
        id: "1:1",
        display: "1:1",
        ratio: Some(1.0),
    },
    AspectOption {
        id: "4:3",
        display: "4:3",
        ratio: Some(4.0 / 3.0),
    },
    AspectOption {
        id: "3:4",
        display: "3:4",
        ratio: Some(3.0 / 4.0),
    },
    AspectOption {
        id: "3:2",
        display: "3:2",
        ratio: Some(3.0 / 2.0),
    },
    AspectOption {
        id: "2:3",
        display: "2:3",
        ratio: Some(2.0 / 3.0),
    },
    AspectOption {
        id: "5:4",
        display: "5:4",
        ratio: Some(5.0 / 4.0),
    },
    AspectOption {
        id: "4:5",
        display: "4:5",
        ratio: Some(4.0 / 5.0),
    },
    AspectOption {
        id: "16:9",
        display: "16:9",
        ratio: Some(16.0 / 9.0),
    },
    AspectOption {
        id: "9:16",
        display: "9:16",
        ratio: Some(9.0 / 16.0),
    },
    AspectOption {
        id: "16:10",
        display: "16:10",
        ratio: Some(16.0 / 10.0),
    },
    AspectOption {
        id: "10:16",
        display: "10:16",
        ratio: Some(10.0 / 16.0),
    },
    AspectOption {
        id: "21:9",
        display: "21:9",
        ratio: Some(21.0 / 9.0),
    },
    AspectOption {
        id: "9:21",
        display: "9:21",
        ratio: Some(9.0 / 21.0),
    },
    AspectOption {
        id: "2:1",
        display: "2:1",
        ratio: Some(2.0 / 1.0),
    },
    AspectOption {
        id: "1:2",
        display: "1:2",
        ratio: Some(1.0 / 2.0),
    },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragDelta {
    pub dx: f64,
    pub dy: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisualCropDrag<'a> {
    pub start_rect: CropRect,
    pub handle: DragHandle,
    pub start_point: Point,
    pub current_point: Point,
    pub aspect_id: &'a str,
    pub source_width: f64,
    pub source_height: f64,
    pub is_side_rotation: bool,
}

#[must_use]
pub fn aspect_value(id: &str) -> Option<f64> {
    let (width, height) = id.split_once(':')?;
    let width = width
        .parse::<u32>()
        .ok()
        .filter(|value| (1..=65_535).contains(value))?;
    let height = height
        .parse::<u32>()
        .ok()
        .filter(|value| (1..=65_535).contains(value))?;
    Some(f64::from(width) / f64::from(height))
}

#[must_use]
pub const fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.min(max).max(min)
}

#[must_use]
pub fn clamp_rect(rect: CropRect) -> CropRect {
    let mut x = rect.x;
    let mut y = rect.y;
    let mut width = rect.width;
    let mut height = rect.height;

    if width < MIN_CROP {
        width = MIN_CROP;
    }
    if height < MIN_CROP {
        height = MIN_CROP;
    }
    if x < 0.0 {
        x = 0.0;
    }
    if y < 0.0 {
        y = 0.0;
    }
    if x + width > 1.0 {
        x = 1.0 - width;
    }
    if y + height > 1.0 {
        y = 1.0 - height;
    }

    CropRect {
        x,
        y,
        width,
        height,
    }
}

#[must_use]
pub fn effective_aspect_ratio(
    target_ratio: f64,
    source_width: f64,
    source_height: f64,
    is_side_rotation: bool,
) -> f64 {
    if source_width.abs() <= f64::EPSILON || source_height.abs() <= f64::EPSILON {
        return target_ratio;
    }

    let physical_aspect = source_width / source_height;
    if is_side_rotation {
        1.0 / target_ratio / physical_aspect
    } else {
        target_ratio / physical_aspect
    }
}

#[must_use]
pub fn transform_crop_rect(
    rect: CropRect,
    rotation: PreviewRotation,
    flip_horizontal: bool,
    flip_vertical: bool,
    inverse: bool,
) -> CropRect {
    let center_x = rect.x + rect.width / 2.0 - 0.5;
    let center_y = rect.y + rect.height / 2.0 - 0.5;

    // Match the FFmpeg pipeline: source-axis flips precede rotation.
    let (center_x, center_y, width, height) = if inverse {
        let (center_x, center_y, width, height) =
            inverse_rotate_center(center_x, center_y, rect.width, rect.height, rotation);
        let (center_x, center_y) = flip_center(center_x, center_y, flip_horizontal, flip_vertical);
        (center_x, center_y, width, height)
    } else {
        let (center_x, center_y) = flip_center(center_x, center_y, flip_horizontal, flip_vertical);
        rotate_center(center_x, center_y, rect.width, rect.height, rotation)
    };

    CropRect {
        x: center_x - width / 2.0 + 0.5,
        y: center_y - height / 2.0 + 0.5,
        width,
        height,
    }
}

#[must_use]
pub fn remap_drag_deltas(
    dx: f64,
    dy: f64,
    rotation: PreviewRotation,
    flip_horizontal: bool,
    flip_vertical: bool,
) -> DragDelta {
    let (mut dx, mut dy) = match rotation {
        PreviewRotation::Deg0 => (dx, dy),
        PreviewRotation::Deg90 => (dy, -dx),
        PreviewRotation::Deg180 => (-dx, -dy),
        PreviewRotation::Deg270 => (-dy, dx),
    };

    if flip_horizontal {
        dx = -dx;
    }
    if flip_vertical {
        dy = -dy;
    }

    DragDelta { dx, dy }
}

#[must_use]
pub fn adjust_rect_to_ratio(
    rect: CropRect,
    ratio: f64,
    source_width: f64,
    source_height: f64,
    is_side_rotation: bool,
) -> CropRect {
    let effective_ratio =
        effective_aspect_ratio(ratio, source_width, source_height, is_side_rotation);
    let mut width = rect.width;
    let mut height = rect.height;

    if width / height > effective_ratio {
        width = height * effective_ratio;
    } else {
        height = width / effective_ratio;
    }

    let center_x = rect.x + rect.width / 2.0;
    let center_y = rect.y + rect.height / 2.0;
    let mut x = center_x - width / 2.0;
    let mut y = center_y - height / 2.0;

    if x < 0.0 {
        x = 0.0;
    }
    if y < 0.0 {
        y = 0.0;
    }
    if x + width > 1.0 {
        x = 1.0 - width;
    }
    if y + height > 1.0 {
        y = 1.0 - height;
    }

    CropRect {
        x,
        y,
        width,
        height,
    }
}

#[must_use]
pub fn enforce_aspect(
    rect: CropRect,
    handle: DragHandle,
    start_rect: CropRect,
    ratio: f64,
    source_width: f64,
    source_height: f64,
    is_side_rotation: bool,
) -> CropRect {
    let effective_ratio =
        effective_aspect_ratio(ratio, source_width, source_height, is_side_rotation);
    let mut width = rect.width;
    let mut height = rect.height;

    if width / height > effective_ratio {
        width = height * effective_ratio;
    } else {
        height = width / effective_ratio;
    }

    let mut next = rect;
    match handle {
        DragHandle::East => {
            next.x = start_rect.x;
            next.width = width;
            let center_y = start_rect.y + start_rect.height / 2.0;
            next.y = center_y - height / 2.0;
            next.height = height;
        }
        DragHandle::West => {
            next.width = width;
            next.x = start_rect.x + start_rect.width - width;
            let center_y = start_rect.y + start_rect.height / 2.0;
            next.y = center_y - height / 2.0;
            next.height = height;
        }
        DragHandle::North => {
            next.height = height;
            next.y = start_rect.y + start_rect.height - height;
            let center_x = start_rect.x + start_rect.width / 2.0;
            next.x = center_x - width / 2.0;
            next.width = width;
        }
        DragHandle::South => {
            next.height = height;
            next.y = start_rect.y;
            let center_x = start_rect.x + start_rect.width / 2.0;
            next.x = center_x - width / 2.0;
            next.width = width;
        }
        DragHandle::NorthEast => {
            next.x = start_rect.x;
            next.y = start_rect.y + start_rect.height - height;
            next.width = width;
            next.height = height;
        }
        DragHandle::NorthWest => {
            next.width = width;
            next.height = height;
            next.x = start_rect.x + start_rect.width - width;
            next.y = start_rect.y + start_rect.height - height;
        }
        DragHandle::SouthEast => {
            next.x = start_rect.x;
            next.y = start_rect.y;
            next.width = width;
            next.height = height;
        }
        DragHandle::SouthWest => {
            next.width = width;
            next.height = height;
            next.x = start_rect.x + start_rect.width - width;
            next.y = start_rect.y;
        }
        DragHandle::Move => {}
    }

    next
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectDragBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub min_width: f64,
    pub min_height: f64,
}

#[must_use]
pub fn clamp_move_or_resize_rect(
    start_rect: CropRect,
    handle: DragHandle,
    dx: f64,
    dy: f64,
    bounds: RectDragBounds,
) -> CropRect {
    if handle == DragHandle::Move {
        let max_x = (bounds.max_x - start_rect.width).max(bounds.min_x);
        let max_y = (bounds.max_y - start_rect.height).max(bounds.min_y);
        return CropRect {
            x: clamp(start_rect.x + dx, bounds.min_x, max_x),
            y: clamp(start_rect.y + dy, bounds.min_y, max_y),
            width: start_rect.width,
            height: start_rect.height,
        };
    }

    let mut left = start_rect.x;
    let mut right = start_rect.x + start_rect.width;
    let mut top = start_rect.y;
    let mut bottom = start_rect.y + start_rect.height;

    if handle.includes_west() {
        left = clamp(
            start_rect.x + dx,
            bounds.min_x,
            (right - bounds.min_width).max(bounds.min_x),
        );
    }
    if handle.includes_east() {
        right = clamp(
            start_rect.x + start_rect.width + dx,
            (left + bounds.min_width).min(bounds.max_x),
            bounds.max_x,
        );
    }
    if handle.includes_north() {
        top = clamp(
            start_rect.y + dy,
            bounds.min_y,
            (bottom - bounds.min_height).max(bounds.min_y),
        );
    }
    if handle.includes_south() {
        bottom = clamp(
            start_rect.y + start_rect.height + dy,
            (top + bounds.min_height).min(bounds.max_y),
            bounds.max_y,
        );
    }

    CropRect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

#[must_use]
pub fn apply_visual_crop_drag(drag: VisualCropDrag<'_>) -> CropRect {
    let dx = drag.current_point.x - drag.start_point.x;
    let dy = drag.current_point.y - drag.start_point.y;

    let mut next_rect = clamp_move_or_resize_rect(
        drag.start_rect,
        drag.handle,
        dx,
        dy,
        RectDragBounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 1.0,
            max_y: 1.0,
            min_width: MIN_CROP,
            min_height: MIN_CROP,
        },
    );
    if drag.handle == DragHandle::Move {
        return next_rect;
    }

    if let Some(ratio) = aspect_value(drag.aspect_id) {
        next_rect = enforce_aspect(
            next_rect,
            drag.handle,
            drag.start_rect,
            ratio,
            drag.source_width,
            drag.source_height,
            drag.is_side_rotation,
        );
    }

    clamp_rect(next_rect)
}

#[must_use]
pub const fn handle_cursor(handle: DragHandle, is_side_rotation: bool) -> &'static str {
    match handle {
        DragHandle::North | DragHandle::South => {
            if is_side_rotation {
                "ew-resize"
            } else {
                "ns-resize"
            }
        }
        DragHandle::East | DragHandle::West => {
            if is_side_rotation {
                "ns-resize"
            } else {
                "ew-resize"
            }
        }
        DragHandle::NorthWest | DragHandle::SouthEast => {
            if is_side_rotation {
                "nesw-resize"
            } else {
                "nwse-resize"
            }
        }
        DragHandle::NorthEast | DragHandle::SouthWest => {
            if is_side_rotation {
                "nwse-resize"
            } else {
                "nesw-resize"
            }
        }
        DragHandle::Move => "default",
    }
}

impl DragHandle {
    #[must_use]
    pub const fn includes_west(self) -> bool {
        matches!(self, Self::West | Self::NorthWest | Self::SouthWest)
    }

    #[must_use]
    pub const fn includes_east(self) -> bool {
        matches!(self, Self::East | Self::NorthEast | Self::SouthEast)
    }

    #[must_use]
    pub const fn includes_north(self) -> bool {
        matches!(self, Self::North | Self::NorthEast | Self::NorthWest)
    }

    #[must_use]
    pub const fn includes_south(self) -> bool {
        matches!(self, Self::South | Self::SouthEast | Self::SouthWest)
    }
}

fn rotate_center(
    center_x: f64,
    center_y: f64,
    width: f64,
    height: f64,
    rotation: PreviewRotation,
) -> (f64, f64, f64, f64) {
    match rotation {
        PreviewRotation::Deg0 => (center_x, center_y, width, height),
        PreviewRotation::Deg90 => (-center_y, center_x, height, width),
        PreviewRotation::Deg180 => (-center_x, -center_y, width, height),
        PreviewRotation::Deg270 => (center_y, -center_x, height, width),
    }
}

fn inverse_rotate_center(
    center_x: f64,
    center_y: f64,
    width: f64,
    height: f64,
    rotation: PreviewRotation,
) -> (f64, f64, f64, f64) {
    match rotation {
        PreviewRotation::Deg0 => (center_x, center_y, width, height),
        PreviewRotation::Deg90 => (center_y, -center_x, height, width),
        PreviewRotation::Deg180 => (-center_x, -center_y, width, height),
        PreviewRotation::Deg270 => (-center_y, center_x, height, width),
    }
}

fn flip_center(
    mut center_x: f64,
    mut center_y: f64,
    flip_horizontal: bool,
    flip_vertical: bool,
) -> (f64, f64) {
    if flip_horizontal {
        center_x = -center_x;
    }
    if flip_vertical {
        center_y = -center_y;
    }

    (center_x, center_y)
}
