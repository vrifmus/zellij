use zellij_utils::pane_size::{Offset, PaneGeom, Viewport};

use crate::output::CharacterChunk;
use crate::panes::terminal_character::{TerminalCharacter, EMPTY_TERMINAL_CHARACTER, RESET_STYLES};
use crate::panes::PaneId;
use crate::tab::Pane;
use crate::ui::border_glyphs::{corner, remap_light_glyph, Corner};
use std::collections::HashMap;
use zellij_utils::errors::prelude::*;
use zellij_utils::{
    data::{BorderStyle, LineStyle, PaletteColor},
    shared::colors,
};

pub mod boundary_type {
    pub const TOP_RIGHT: &str = "┐";
    pub const TOP_RIGHT_ROUND: &str = "╮";
    pub const VERTICAL: &str = "│";
    pub const HORIZONTAL: &str = "─";
    pub const TOP_LEFT: &str = "┌";
    pub const TOP_LEFT_ROUND: &str = "╭";
    pub const BOTTOM_RIGHT: &str = "┘";
    pub const BOTTOM_RIGHT_ROUND: &str = "╯";
    pub const BOTTOM_LEFT: &str = "└";
    pub const BOTTOM_LEFT_ROUND: &str = "╰";
    pub const VERTICAL_LEFT: &str = "┤";
    pub const VERTICAL_RIGHT: &str = "├";
    pub const HORIZONTAL_DOWN: &str = "┬";
    pub const HORIZONTAL_UP: &str = "┴";
    pub const CROSS: &str = "┼";
}

pub type BoundaryType = &'static str; // easy way to refer to boundary_type above

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundarySymbol {
    boundary_type: BoundaryType,
    invisible: bool,
    color: Option<(PaletteColor, usize)>, // (color, color_precedence)
    line_style: Option<LineStyle>,
}

impl BoundarySymbol {
    pub fn new(boundary_type: BoundaryType) -> Self {
        BoundarySymbol {
            boundary_type,
            invisible: false,
            color: Some((PaletteColor::EightBit(colors::GRAY), 0)),
            line_style: Some(LineStyle::Single),
        }
    }
    pub fn color(&mut self, color: Option<(PaletteColor, usize)>) -> Self {
        self.color = color;
        *self
    }
    pub fn line_style(&mut self, line_style: LineStyle) -> Self {
        self.line_style = Some(line_style);
        *self
    }
    pub fn glyph(&self, fallback_line_style: LineStyle) -> BoundaryType {
        remap_light_glyph(
            self.boundary_type,
            self.line_style.unwrap_or(fallback_line_style),
        )
    }
    pub fn as_terminal_character(
        &self,
        fallback_line_style: LineStyle,
    ) -> Result<TerminalCharacter> {
        let tc = if self.invisible {
            EMPTY_TERMINAL_CHARACTER
        } else {
            let glyph = self.glyph(fallback_line_style);
            let character = glyph
                .chars()
                .next()
                .context("no boundary symbols defined")
                .with_context(|| {
                    format!(
                        "failed to convert boundary symbol {} into terminal character",
                        glyph
                    )
                })?;
            TerminalCharacter::new_singlewidth_styled(
                character,
                RESET_STYLES
                    .foreground(self.color.map(|palette_color| palette_color.0.into()))
                    .into(),
            )
        };
        Ok(tc)
    }
}

fn combine_symbols(
    current_symbol: BoundarySymbol,
    next_symbol: BoundarySymbol,
) -> Option<BoundarySymbol> {
    use boundary_type::*;
    let invisible = current_symbol.invisible || next_symbol.invisible;
    let color = match (current_symbol.color, next_symbol.color) {
        (Some(current_symbol_color), Some(next_symbol_color)) => {
            let ret = if current_symbol_color.1 >= next_symbol_color.1 {
                Some(current_symbol_color)
            } else {
                Some(next_symbol_color)
            };
            ret
        },
        _ => current_symbol.color.or(next_symbol.color),
    };
    let line_style = match (current_symbol.line_style, next_symbol.line_style) {
        (Some(current_line_style), Some(next_line_style)) => {
            if current_line_style == next_line_style {
                Some(current_line_style)
            } else {
                None
            }
        },
        _ => None,
    };
    match (current_symbol.boundary_type, next_symbol.boundary_type) {
        (CROSS, _) | (_, CROSS) => {
            // (┼, *) or (*, ┼) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (TOP_RIGHT, TOP_RIGHT) => {
            // (┐, ┐) => Some(┐)
            let boundary_type = TOP_RIGHT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (TOP_RIGHT, VERTICAL) | (TOP_RIGHT, BOTTOM_RIGHT) | (TOP_RIGHT, VERTICAL_LEFT) => {
            // (┐, │) => Some(┤)
            // (┐, ┘) => Some(┤)
            // (─, ┤) => Some(┤)
            let boundary_type = VERTICAL_LEFT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (TOP_RIGHT, HORIZONTAL) | (TOP_RIGHT, TOP_LEFT) | (TOP_RIGHT, HORIZONTAL_DOWN) => {
            // (┐, ─) => Some(┬)
            // (┐, ┌) => Some(┬)
            // (┐, ┬) => Some(┬)
            let boundary_type = HORIZONTAL_DOWN;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (TOP_RIGHT, BOTTOM_LEFT) | (TOP_RIGHT, VERTICAL_RIGHT) | (TOP_RIGHT, HORIZONTAL_UP) => {
            // (┐, └) => Some(┼)
            // (┐, ├) => Some(┼)
            // (┐, ┴) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (HORIZONTAL, HORIZONTAL) => {
            // (─, ─) => Some(─)
            let boundary_type = HORIZONTAL;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (HORIZONTAL, VERTICAL) | (HORIZONTAL, VERTICAL_LEFT) | (HORIZONTAL, VERTICAL_RIGHT) => {
            // (─, │) => Some(┼)
            // (─, ┤) => Some(┼)
            // (─, ├) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (HORIZONTAL, TOP_LEFT) | (HORIZONTAL, HORIZONTAL_DOWN) => {
            // (─, ┌) => Some(┬)
            // (─, ┬) => Some(┬)
            let boundary_type = HORIZONTAL_DOWN;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (HORIZONTAL, BOTTOM_RIGHT) | (HORIZONTAL, BOTTOM_LEFT) | (HORIZONTAL, HORIZONTAL_UP) => {
            // (─, ┘) => Some(┴)
            // (─, └) => Some(┴)
            // (─, ┴) => Some(┴)
            let boundary_type = HORIZONTAL_UP;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (VERTICAL, VERTICAL) => {
            // (│, │) => Some(│)
            let boundary_type = VERTICAL;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (VERTICAL, TOP_LEFT) | (VERTICAL, BOTTOM_LEFT) | (VERTICAL, VERTICAL_RIGHT) => {
            // (│, ┌) => Some(├)
            // (│, └) => Some(├)
            // (│, ├) => Some(├)
            let boundary_type = VERTICAL_RIGHT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (VERTICAL, BOTTOM_RIGHT) | (VERTICAL, VERTICAL_LEFT) => {
            // (│, ┘) => Some(┤)
            // (│, ┤) => Some(┤)
            let boundary_type = VERTICAL_LEFT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (VERTICAL, HORIZONTAL_DOWN) | (VERTICAL, HORIZONTAL_UP) => {
            // (│, ┬) => Some(┼)
            // (│, ┴) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (TOP_LEFT, TOP_LEFT) => {
            // (┌, ┌) => Some(┌)
            let boundary_type = TOP_LEFT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (TOP_LEFT, BOTTOM_RIGHT) | (TOP_LEFT, VERTICAL_LEFT) | (TOP_LEFT, HORIZONTAL_UP) => {
            // (┌, ┘) => Some(┼)
            // (┌, ┤) => Some(┼)
            // (┌, ┴) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (TOP_LEFT, BOTTOM_LEFT) | (TOP_LEFT, VERTICAL_RIGHT) => {
            // (┌, └) => Some(├)
            // (┌, ├) => Some(├)
            let boundary_type = VERTICAL_RIGHT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (TOP_LEFT, HORIZONTAL_DOWN) => {
            // (┌, ┬) => Some(┬)
            let boundary_type = HORIZONTAL_DOWN;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (BOTTOM_RIGHT, BOTTOM_RIGHT) => {
            // (┘, ┘) => Some(┘)
            let boundary_type = BOTTOM_RIGHT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (BOTTOM_RIGHT, BOTTOM_LEFT) | (BOTTOM_RIGHT, HORIZONTAL_UP) => {
            // (┘, └) => Some(┴)
            // (┘, ┴) => Some(┴)
            let boundary_type = HORIZONTAL_UP;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (BOTTOM_RIGHT, VERTICAL_LEFT) => {
            // (┘, ┤) => Some(┤)
            let boundary_type = VERTICAL_LEFT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (BOTTOM_RIGHT, VERTICAL_RIGHT) | (BOTTOM_RIGHT, HORIZONTAL_DOWN) => {
            // (┘, ├) => Some(┼)
            // (┘, ┬) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (BOTTOM_LEFT, BOTTOM_LEFT) => {
            // (└, └) => Some(└)
            let boundary_type = BOTTOM_LEFT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (BOTTOM_LEFT, VERTICAL_LEFT) | (BOTTOM_LEFT, HORIZONTAL_DOWN) => {
            // (└, ┤) => Some(┼)
            // (└, ┬) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (BOTTOM_LEFT, VERTICAL_RIGHT) => {
            // (└, ├) => Some(├)
            let boundary_type = VERTICAL_RIGHT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (BOTTOM_LEFT, HORIZONTAL_UP) => {
            // (└, ┴) => Some(┴)
            let boundary_type = HORIZONTAL_UP;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (VERTICAL_LEFT, VERTICAL_LEFT) => {
            // (┤, ┤) => Some(┤)
            let boundary_type = VERTICAL_LEFT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (VERTICAL_LEFT, VERTICAL_RIGHT)
        | (VERTICAL_LEFT, HORIZONTAL_DOWN)
        | (VERTICAL_LEFT, HORIZONTAL_UP) => {
            // (┤, ├) => Some(┼)
            // (┤, ┬) => Some(┼)
            // (┤, ┴) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (VERTICAL_RIGHT, VERTICAL_RIGHT) => {
            // (├, ├) => Some(├)
            let boundary_type = VERTICAL_RIGHT;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (VERTICAL_RIGHT, HORIZONTAL_DOWN) | (VERTICAL_RIGHT, HORIZONTAL_UP) => {
            // (├, ┬) => Some(┼)
            // (├, ┴) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (HORIZONTAL_DOWN, HORIZONTAL_DOWN) => {
            // (┬, ┬) => Some(┬)
            let boundary_type = HORIZONTAL_DOWN;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (HORIZONTAL_DOWN, HORIZONTAL_UP) => {
            // (┬, ┴) => Some(┼)
            let boundary_type = CROSS;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (HORIZONTAL_UP, HORIZONTAL_UP) => {
            // (┴, ┴) => Some(┴)
            let boundary_type = HORIZONTAL_UP;
            Some(BoundarySymbol {
                boundary_type,
                invisible,
                color,
                line_style,
            })
        },
        (_, _) => combine_symbols(next_symbol, current_symbol),
    }
}

#[derive(PartialEq, Eq, Hash, Debug)]
pub struct Coordinates {
    x: usize,
    y: usize,
}

// ─── Helpers shared by Boundaries and SharedBoundaries ──────────────────────

/// Whether a pane at (x, y) with the given size lies completely inside the viewport.
/// Panes outside the viewport contribute no borders to either boundary system;
/// otherwise hidden panes or panes shifted by a stack would leak border cells into
/// the reserved bar rows above/below the viewport.
fn is_fully_inside_viewport(
    x: usize,
    y: usize,
    cols: usize,
    rows: usize,
    viewport: &Viewport,
) -> bool {
    x >= viewport.x
        && x + cols <= viewport.x + viewport.cols
        && y >= viewport.y
        && y + rows <= viewport.y + viewport.rows
}

/// The row at which a pane is visually rendered when its content offset is absorbed by
/// the flexible pane above it (the one-liner panes under a flexible pane in a stack):
/// `frame_offset` rows above its geometry, never rising above the top edge of the
/// viewport. For `Boundaries` side boundaries the offset is the pane's content offset
/// for stacked-under panes, 0 for other stacked panes and 1 for regular panes whose
/// boundary starts at the shared border row above them; for `SharedBoundaries` it is
/// the content offset of a stacked-under pane.
fn visual_row_for_frame_offset(y: usize, frame_offset: usize, viewport: &Viewport) -> usize {
    if y > viewport.y {
        y.saturating_sub(frame_offset)
    } else {
        viewport.y
    }
}

// ─── Grid pane frame style ───────────────────────────────────────────────────
//
// The Grid style draws a shared single-line border system around the whole tiled
// area: an outer frame at the viewport edges, shared borders between neighboring
// panes and junction nodes (┬ ┴ ├ ┤ ┼) where borders meet. Pane titles are drawn
// inside the top border row of each pane (see `SharedTitleInfo` in
// `pane_boundaries_frame.rs`); this grid provides the glyphs for the border cells
// and for the left/right edge glyphs of the title line.

const SHARED_ARM_LEFT: u8 = 1;
const SHARED_ARM_RIGHT: u8 = 2;
const SHARED_ARM_UP: u8 = 4;
const SHARED_ARM_DOWN: u8 = 8;
// arm combinations as single values (match patterns match whole values, not bits)
const SHARED_ARMS_HORIZONTAL: u8 = SHARED_ARM_LEFT | SHARED_ARM_RIGHT;
const SHARED_ARMS_VERTICAL: u8 = SHARED_ARM_UP | SHARED_ARM_DOWN;
const SHARED_ARMS_TOP_LEFT: u8 = SHARED_ARM_RIGHT | SHARED_ARM_DOWN;
const SHARED_ARMS_TOP_RIGHT: u8 = SHARED_ARM_LEFT | SHARED_ARM_DOWN;
const SHARED_ARMS_BOTTOM_LEFT: u8 = SHARED_ARM_RIGHT | SHARED_ARM_UP;
const SHARED_ARMS_BOTTOM_RIGHT: u8 = SHARED_ARM_LEFT | SHARED_ARM_UP;
const SHARED_ARMS_T_DOWN: u8 = SHARED_ARM_LEFT | SHARED_ARM_RIGHT | SHARED_ARM_DOWN;
const SHARED_ARMS_T_UP: u8 = SHARED_ARM_LEFT | SHARED_ARM_RIGHT | SHARED_ARM_UP;
const SHARED_ARMS_T_RIGHT: u8 = SHARED_ARM_UP | SHARED_ARM_DOWN | SHARED_ARM_RIGHT;
const SHARED_ARMS_T_LEFT: u8 = SHARED_ARM_UP | SHARED_ARM_DOWN | SHARED_ARM_LEFT;
const SHARED_ARMS_CROSS: u8 = SHARED_ARM_LEFT | SHARED_ARM_RIGHT | SHARED_ARM_UP | SHARED_ARM_DOWN;

#[derive(Debug, Clone, Default)]
struct SharedBorderCell {
    horizontal: bool,
    vertical: bool,
    // a cell can be covered by more than one side (e.g. the bottom border of the pane
    // above and the top border of the pane below it in a stack); conflicting styles
    // fall back to the ambient line style, as in `combine_symbols`
    horizontal_style: Option<LineStyle>,
    vertical_style: Option<LineStyle>,
    rounded: bool,
    contributors: Vec<PaneId>, // panes whose border covers this cell, in pane order
}

impl SharedBorderCell {
    fn add_horizontal(&mut self, style: LineStyle) {
        self.horizontal = true;
        self.horizontal_style = match self.horizontal_style {
            Some(current_style) if current_style == style => Some(current_style),
            Some(_) => None,
            None => Some(style),
        };
    }
    fn add_vertical(&mut self, style: LineStyle) {
        self.vertical = true;
        self.vertical_style = match self.vertical_style {
            Some(current_style) if current_style == style => Some(current_style),
            Some(_) => None,
            None => Some(style),
        };
    }
    fn set_rounded(&mut self, rounded: bool) {
        self.rounded |= rounded;
    }
    fn add_contributor(&mut self, pane_id: PaneId) {
        if !self.contributors.contains(&pane_id) {
            self.contributors.push(pane_id);
        }
    }
    fn glyph(&self, fallback_line_style: LineStyle, arms: u8) -> &'static str {
        let horizontal_style = self.horizontal_style.unwrap_or(fallback_line_style);
        let vertical_style = self.vertical_style.unwrap_or(fallback_line_style);
        // junction glyphs have no dedicated mixed-weight variants, so a junction where
        // the horizontal and vertical arms have conflicting styles falls back to the
        // ambient style (as `combine_symbols` does for `BoundarySymbol` line styles)
        let junction_style = match (self.horizontal_style, self.vertical_style) {
            (Some(horizontal_style), Some(vertical_style))
                if horizontal_style == vertical_style =>
            {
                horizontal_style
            },
            _ => fallback_line_style,
        };
        match arms {
            SHARED_ARMS_HORIZONTAL => {
                remap_light_glyph(boundary_type::HORIZONTAL, horizontal_style)
            },
            SHARED_ARMS_VERTICAL => remap_light_glyph(boundary_type::VERTICAL, vertical_style),
            SHARED_ARMS_TOP_LEFT => corner(
                Corner::TopLeft,
                horizontal_style,
                vertical_style,
                self.rounded,
            ),
            SHARED_ARMS_TOP_RIGHT => corner(
                Corner::TopRight,
                horizontal_style,
                vertical_style,
                self.rounded,
            ),
            SHARED_ARMS_BOTTOM_LEFT => corner(
                Corner::BottomLeft,
                horizontal_style,
                vertical_style,
                self.rounded,
            ),
            SHARED_ARMS_BOTTOM_RIGHT => corner(
                Corner::BottomRight,
                horizontal_style,
                vertical_style,
                self.rounded,
            ),
            SHARED_ARMS_T_DOWN => remap_light_glyph(boundary_type::HORIZONTAL_DOWN, junction_style),
            SHARED_ARMS_T_UP => remap_light_glyph(boundary_type::HORIZONTAL_UP, junction_style),
            SHARED_ARMS_T_RIGHT => remap_light_glyph(boundary_type::VERTICAL_RIGHT, junction_style),
            SHARED_ARMS_T_LEFT => remap_light_glyph(boundary_type::VERTICAL_LEFT, junction_style),
            SHARED_ARMS_CROSS => remap_light_glyph(boundary_type::CROSS, junction_style),
            // degenerate single-arm or empty cells: render the ambient straight run
            _ => remap_light_glyph(boundary_type::HORIZONTAL, horizontal_style),
        }
    }
}

/// The top border row of a pane in Grid mode; the pane title line is drawn on this
/// row and the grid skips these cells when rendering border characters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SharedTitleSpan {
    pub row: usize,
    pub start_col: usize,
    pub end_col: usize, // inclusive
}

pub struct SharedBoundaries {
    viewport: Viewport,
    fallback_line_style: LineStyle,
    cells: HashMap<(usize, usize), SharedBorderCell>, // (row, col)
    title_spans: Vec<SharedTitleSpan>,
}

impl SharedBoundaries {
    pub fn new(viewport: Viewport, fallback_line_style: LineStyle) -> Self {
        Self {
            viewport,
            fallback_line_style,
            cells: HashMap::new(),
            title_spans: vec![],
        }
    }
    /// Adds the four borders of a pane to the grid.
    ///
    /// `stacked_under` panes (one-liner panes under a flexible pane in a stack) are
    /// rendered one row above their geometry (their content offset is absorbed by the
    /// flexible pane above), so their border rectangle starts at the visual row; its
    /// bottom edge stays at the bottom of their geometry, where the outer frame of the
    /// stack (or the shared border with the pane below it) lives.
    ///
    /// `title_on_own_row` marks a stack member whose title is drawn on its own first
    /// row instead of the shared border row above it: that happens when the shared
    /// border row above already carries the title of the one-liner member directly
    /// above it at the top edge of the viewport (see `TiledPanes::set_pane_frames`).
    pub fn add_pane(
        &mut self,
        pane_id: PaneId,
        geom: PaneGeom,
        border_style: BorderStyle,
        stacked_under: bool,
        content_offset_bottom: usize,
        title_on_own_row: bool,
    ) {
        let cols = geom.cols.as_usize();
        let rows = geom.rows.as_usize();
        if cols == 0 || rows == 0 {
            return;
        }
        // panes outside the grid viewport contribute no borders, as in `Boundaries`;
        // otherwise hidden panes or panes shifted by a stack would leak border cells into
        // the reserved bar rows above/below the viewport
        if geom.x < self.viewport.x || geom.x + cols > self.viewport.x + self.viewport.cols {
            return;
        }
        let visual_y = if stacked_under {
            // as in `Boundaries::rect_right_boundary_row_start`: one-liner panes under a flexible
            // pane are rendered one row above their geometry (their content offset is absorbed by
            // the flexible pane above), but they never rise above the top edge of the viewport
            visual_row_for_frame_offset(geom.y, content_offset_bottom, &self.viewport)
        } else {
            geom.y
        };
        // the top border row carries the pane title: for panes at the top edge of the
        // viewport it is the outer frame row (the pane's own first row), for other panes
        // it is the shared border row above them (the last row of the pane above); stack
        // members moved to their own title row use it even away from the top edge
        let top_row = if stacked_under || title_on_own_row || visual_y <= self.viewport.y {
            visual_y
        } else {
            visual_y - 1
        };
        // a one-liner stacked under a flexible pane is rendered one row above its
        // geometry, but the bottom edge of the stack stays at the bottom of its
        // geometry: that row carries the outer frame (or the shared border with the
        // pane below), so the border rectangle spans from the visual title row down to
        // the geometry bottom. Its geometry may reach into the reserved bar rows below
        // the viewport while the visual rectangle is still inside, hence the clamp
        // instead of an early return for such panes.
        let bottom_row = if stacked_under {
            (geom.y + rows - 1).min(self.viewport.y + self.viewport.rows - 1)
        } else {
            visual_y + rows - 1
        };
        // vertical containment is checked against the effective border rectangle: for
        // panes rendered in place it equals their geometry, for stacked-under one-liners
        // it is the shifted rectangle clamped to the viewport
        if geom.y < self.viewport.y
            || top_row > bottom_row
            || bottom_row > self.viewport.y + self.viewport.rows - 1
        {
            return;
        }
        // the left border column is the outer frame column for panes at the left edge of
        // the viewport, otherwise the shared border column to the left of the pane (the
        // last column reserved by the pane on the left)
        let left_col = if geom.x <= self.viewport.x {
            geom.x
        } else {
            geom.x - 1
        };
        let right_col = geom.x + cols - 1;
        self.add_border_rect(
            pane_id,
            top_row,
            bottom_row,
            left_col,
            right_col,
            border_style,
        );
        self.title_spans.push(SharedTitleSpan {
            row: top_row,
            start_col: left_col,
            end_col: right_col,
        });
    }
    /// Adds the four borders of a pane to the grid for the Tiles pane frame style.
    ///
    /// In Tiles every pane draws its own frame, so the border columns of this grid are
    /// the pane's own frame columns: the left border column is inset by one column (the
    /// empty gap column between horizontally adjacent panes) for panes that are not at
    /// the left edge of the viewport. Stacked panes are not shifted up — the separator
    /// row between stacked panes is the last row of the pane above, which this method
    /// covers via `top_row`, so the junction glyphs at the ends of a stack separator
    /// resolve to `├`/`┤` (a vertical border passing through the cell).
    pub fn add_pane_tiles(&mut self, pane_id: PaneId, geom: PaneGeom, border_style: BorderStyle) {
        let cols = geom.cols.as_usize();
        let rows = geom.rows.as_usize();
        if cols == 0 || rows == 0 {
            return;
        }
        if !is_fully_inside_viewport(geom.x, geom.y, cols, rows, &self.viewport) {
            return;
        }
        // the top border row is the pane's own first row at the top edge of the viewport,
        // otherwise the junction row above it (the last row of the pane above in the same
        // stack, or the shared border row for regular vertical neighbors)
        let top_row = if geom.y <= self.viewport.y {
            geom.y
        } else {
            geom.y - 1
        };
        let bottom_row = geom.y + rows - 1;
        let left_col = if geom.x <= self.viewport.x {
            geom.x
        } else {
            // the gap column between horizontally adjacent panes stays empty; the pane's
            // own frame starts one column to the right of its geometry
            geom.x + 1
        };
        let right_col = geom.x + cols - 1;
        self.add_border_rect(
            pane_id,
            top_row,
            bottom_row,
            left_col,
            right_col,
            border_style,
        );
        self.title_spans.push(SharedTitleSpan {
            row: top_row,
            start_col: left_col,
            end_col: right_col,
        });
    }
    fn add_border_rect(
        &mut self,
        pane_id: PaneId,
        top_row: usize,
        bottom_row: usize,
        left_col: usize,
        right_col: usize,
        border_style: BorderStyle,
    ) {
        for col in left_col..=right_col {
            let top_cell = self.cells.entry((top_row, col)).or_default();
            top_cell.add_horizontal(border_style.top);
            top_cell.set_rounded(border_style.rounded_corners);
            top_cell.add_contributor(pane_id);
            let bottom_cell = self.cells.entry((bottom_row, col)).or_default();
            bottom_cell.add_horizontal(border_style.bottom);
            bottom_cell.set_rounded(border_style.rounded_corners);
            bottom_cell.add_contributor(pane_id);
        }
        for row in top_row..=bottom_row {
            let left_cell = self.cells.entry((row, left_col)).or_default();
            left_cell.add_vertical(border_style.left);
            left_cell.set_rounded(border_style.rounded_corners);
            left_cell.add_contributor(pane_id);
            let right_cell = self.cells.entry((row, right_col)).or_default();
            right_cell.add_vertical(border_style.right);
            right_cell.set_rounded(border_style.rounded_corners);
            right_cell.add_contributor(pane_id);
        }
    }
    /// The border glyph for the cell at (row, col), resolved from the arms of the
    /// borders meeting there. Used for the left/right edge glyphs of pane title lines.
    pub fn glyph_at(&self, row: usize, col: usize) -> &'static str {
        match self.cells.get(&(row, col)) {
            Some(cell) => cell.glyph(self.fallback_line_style, self.arms_at(row, col)),
            None => remap_light_glyph(boundary_type::HORIZONTAL, self.fallback_line_style),
        }
    }
    fn arms_at(&self, row: usize, col: usize) -> u8 {
        let mut arms = 0u8;
        if col
            .checked_sub(1)
            .and_then(|col| self.cells.get(&(row, col)))
            .is_some_and(|cell| cell.horizontal)
        {
            arms |= SHARED_ARM_LEFT;
        }
        if self
            .cells
            .get(&(row, col + 1))
            .is_some_and(|cell| cell.horizontal)
        {
            arms |= SHARED_ARM_RIGHT;
        }
        if row
            .checked_sub(1)
            .and_then(|row| self.cells.get(&(row, col)))
            .is_some_and(|cell| cell.vertical)
        {
            arms |= SHARED_ARM_UP;
        }
        if self
            .cells
            .get(&(row + 1, col))
            .is_some_and(|cell| cell.vertical)
        {
            arms |= SHARED_ARM_DOWN;
        }
        arms
    }
    /// Renders the border cells not covered by pane title lines. `pane_colors` maps
    /// each pane to its frame color and precedence for the client the grid is rendered
    /// for; cells shared by several panes take the color of the pane with the highest
    /// precedence (ties go to the pane added first, as in `combine_symbols`).
    pub fn render(
        &self,
        pane_colors: &HashMap<PaneId, Option<(PaletteColor, usize)>>,
    ) -> Vec<CharacterChunk> {
        let mut character_chunks = vec![];
        for (&(row, col), cell) in &self.cells {
            let in_title_span = self
                .title_spans
                .iter()
                .any(|span| span.row == row && col >= span.start_col && col <= span.end_col);
            let arms = self.arms_at(row, col);
            // title lines fill their span with a uniform horizontal run; a border cell
            // inside a title span is drawn by the grid only when a vertical border passes
            // through it (a junction node such as ┬ or ┴), so that the junction is not
            // erased by the title fill
            if in_title_span && arms & (SHARED_ARM_UP | SHARED_ARM_DOWN) == 0 {
                continue;
            }
            let glyph = cell.glyph(self.fallback_line_style, arms);
            let mut best_color: Option<(PaletteColor, usize)> = None;
            for contributor in &cell.contributors {
                if let Some(Some((color, color_precedence))) = pane_colors.get(contributor) {
                    let color_precedence = *color_precedence;
                    if best_color.map_or(true, |(_best_color, best_precedence)| {
                        color_precedence > best_precedence
                    }) {
                        best_color = Some((*color, color_precedence));
                    }
                }
            }
            let terminal_character = if let Some(glyph_character) = glyph.chars().next() {
                TerminalCharacter::new_singlewidth_styled(
                    glyph_character,
                    RESET_STYLES
                        .foreground(best_color.map(|(color, _color)| color.into()))
                        .into(),
                )
            } else {
                EMPTY_TERMINAL_CHARACTER
            };
            character_chunks.push(CharacterChunk::new(vec![terminal_character], col, row));
        }
        character_chunks
    }
}

impl Coordinates {
    pub fn new(x: usize, y: usize) -> Self {
        Coordinates { x, y }
    }
}

pub struct Boundaries {
    viewport: Viewport,
    fallback_line_style: LineStyle,
    pub boundary_characters: HashMap<Coordinates, BoundarySymbol>,
}

#[allow(clippy::if_same_then_else)]
impl Boundaries {
    pub fn new(viewport: Viewport, fallback_line_style: LineStyle) -> Self {
        Boundaries {
            viewport,
            fallback_line_style,
            boundary_characters: HashMap::new(),
        }
    }
    pub fn add_rect(
        &mut self,
        rect: &dyn Pane,
        color: Option<(PaletteColor, usize)>, // (color, color_precedence)
        border_style: BorderStyle,
        pane_is_on_top_of_stack: bool,
        pane_is_on_bottom_of_stack: bool,
        pane_is_stacked_under: bool,
        pane_is_stacked: bool,
    ) {
        let should_skip_top_boundary = pane_is_stacked && !pane_is_on_top_of_stack;
        let should_skip_bottom_boundary = pane_is_stacked && !pane_is_on_bottom_of_stack;
        let content_offset = rect.get_content_offset();
        if !self.is_fully_inside_screen(rect) {
            return;
        }
        if rect.x() > self.viewport.x {
            // left boundary
            let boundary_x_coords = rect.x() - 1;
            let first_row_coordinates = self.rect_right_boundary_row_start(
                rect,
                pane_is_stacked_under,
                pane_is_stacked,
                content_offset,
            );
            let last_row_coordinates = self.rect_right_boundary_row_end(rect);
            for row in first_row_coordinates..last_row_coordinates {
                let coordinates = Coordinates::new(boundary_x_coords, row);
                let symbol_to_add = if row == first_row_coordinates && row != self.viewport.y {
                    if pane_is_stacked {
                        BoundarySymbol::new(boundary_type::VERTICAL_RIGHT)
                            .color(color)
                            .line_style(border_style.left)
                    } else {
                        BoundarySymbol::new(boundary_type::TOP_LEFT)
                            .color(color)
                            .line_style(border_style.left)
                    }
                } else if row == first_row_coordinates && pane_is_stacked {
                    BoundarySymbol::new(boundary_type::TOP_LEFT)
                        .color(color)
                        .line_style(border_style.left)
                } else if row == last_row_coordinates - 1
                    && row != self.viewport.y + self.viewport.rows - 1
                    && content_offset.bottom > 0
                {
                    BoundarySymbol::new(boundary_type::BOTTOM_LEFT)
                        .color(color)
                        .line_style(border_style.left)
                } else {
                    BoundarySymbol::new(boundary_type::VERTICAL)
                        .color(color)
                        .line_style(border_style.left)
                };
                let next_symbol = self
                    .boundary_characters
                    .remove(&coordinates)
                    .and_then(|current_symbol| combine_symbols(current_symbol, symbol_to_add))
                    .unwrap_or(symbol_to_add);
                self.boundary_characters.insert(coordinates, next_symbol);
            }
        }
        if rect.y() > self.viewport.y && !should_skip_top_boundary {
            // top boundary
            let boundary_y_coords = rect.y() - 1;
            let first_col_coordinates = self.rect_bottom_boundary_col_start(rect);
            let last_col_coordinates = self.rect_bottom_boundary_col_end(rect);
            for col in first_col_coordinates..last_col_coordinates {
                let coordinates = Coordinates::new(col, boundary_y_coords);
                let symbol_to_add = if col == first_col_coordinates && col != self.viewport.x {
                    BoundarySymbol::new(boundary_type::TOP_LEFT)
                        .color(color)
                        .line_style(border_style.top)
                } else if col == last_col_coordinates - 1 && col != self.viewport.cols - 1 {
                    BoundarySymbol::new(boundary_type::TOP_RIGHT)
                        .color(color)
                        .line_style(border_style.top)
                } else {
                    BoundarySymbol::new(boundary_type::HORIZONTAL)
                        .color(color)
                        .line_style(border_style.top)
                };
                let next_symbol = self
                    .boundary_characters
                    .remove(&coordinates)
                    .and_then(|current_symbol| combine_symbols(current_symbol, symbol_to_add))
                    .unwrap_or(symbol_to_add);
                self.boundary_characters.insert(coordinates, next_symbol);
            }
        }
        if self.rect_right_boundary_is_before_screen_edge(rect) {
            // right boundary
            let boundary_x_coords = rect.right_boundary_x_coords() - 1;
            let first_row_coordinates = self.rect_right_boundary_row_start(
                rect,
                pane_is_stacked_under,
                pane_is_stacked,
                content_offset,
            );
            let last_row_coordinates = self.rect_right_boundary_row_end(rect);
            for row in first_row_coordinates..last_row_coordinates {
                let coordinates = Coordinates::new(boundary_x_coords, row);
                let symbol_to_add = if row == first_row_coordinates && pane_is_stacked {
                    BoundarySymbol::new(boundary_type::VERTICAL_LEFT)
                        .color(color)
                        .line_style(border_style.right)
                } else if row == first_row_coordinates && row != self.viewport.y {
                    if pane_is_stacked {
                        BoundarySymbol::new(boundary_type::VERTICAL_LEFT)
                            .color(color)
                            .line_style(border_style.right)
                    } else {
                        BoundarySymbol::new(boundary_type::TOP_RIGHT)
                            .color(color)
                            .line_style(border_style.right)
                    }
                } else if row == last_row_coordinates - 1
                    && row != self.viewport.y + self.viewport.rows - 1
                    && content_offset.bottom > 0
                {
                    BoundarySymbol::new(boundary_type::BOTTOM_RIGHT)
                        .color(color)
                        .line_style(border_style.right)
                } else {
                    BoundarySymbol::new(boundary_type::VERTICAL)
                        .color(color)
                        .line_style(border_style.right)
                };
                let next_symbol = self
                    .boundary_characters
                    .remove(&coordinates)
                    .and_then(|current_symbol| combine_symbols(current_symbol, symbol_to_add))
                    .unwrap_or(symbol_to_add);
                self.boundary_characters.insert(coordinates, next_symbol);
            }
        }
        if self.rect_bottom_boundary_is_before_screen_edge(rect) && !should_skip_bottom_boundary {
            // bottom boundary
            let boundary_y_coords = rect.bottom_boundary_y_coords() - 1;
            let first_col_coordinates = self.rect_bottom_boundary_col_start(rect);
            let last_col_coordinates = self.rect_bottom_boundary_col_end(rect);
            for col in first_col_coordinates..last_col_coordinates {
                let coordinates = Coordinates::new(col, boundary_y_coords);
                let symbol_to_add = if col == first_col_coordinates && col != self.viewport.x {
                    BoundarySymbol::new(boundary_type::BOTTOM_LEFT)
                        .color(color)
                        .line_style(border_style.bottom)
                } else if col == last_col_coordinates - 1 && col != self.viewport.cols - 1 {
                    BoundarySymbol::new(boundary_type::BOTTOM_RIGHT)
                        .color(color)
                        .line_style(border_style.bottom)
                } else {
                    BoundarySymbol::new(boundary_type::HORIZONTAL)
                        .color(color)
                        .line_style(border_style.bottom)
                };
                let next_symbol = self
                    .boundary_characters
                    .remove(&coordinates)
                    .and_then(|current_symbol| combine_symbols(current_symbol, symbol_to_add))
                    .unwrap_or(symbol_to_add);
                self.boundary_characters.insert(coordinates, next_symbol);
            }
        }
    }
    pub fn render(
        &self,
        existing_boundaries_on_screen: Option<&Boundaries>,
    ) -> Result<Vec<CharacterChunk>> {
        let mut character_chunks = vec![];
        for (coordinates, boundary_character) in &self.boundary_characters {
            let glyph = boundary_character.glyph(self.fallback_line_style);
            let already_on_screen = existing_boundaries_on_screen
                .and_then(|e| e.boundary_characters.get(coordinates))
                .map(|e| {
                    e.color == boundary_character.color
                        && e.invisible == boundary_character.invisible
                        && e.glyph(
                            existing_boundaries_on_screen
                                .map(|b| b.fallback_line_style)
                                .unwrap_or(LineStyle::Single),
                        ) == glyph
                })
                .unwrap_or(false);
            if already_on_screen {
                continue;
            }
            character_chunks.push(CharacterChunk::new(
                vec![boundary_character
                    .as_terminal_character(self.fallback_line_style)
                    .context("failed to render as terminal character")?],
                coordinates.x,
                coordinates.y,
            ));
        }
        Ok(character_chunks)
    }
    fn rect_right_boundary_is_before_screen_edge(&self, rect: &dyn Pane) -> bool {
        rect.x() + rect.cols() < self.viewport.cols
    }
    fn rect_bottom_boundary_is_before_screen_edge(&self, rect: &dyn Pane) -> bool {
        rect.y() + rect.rows() < self.viewport.y + self.viewport.rows
    }
    fn rect_right_boundary_row_start(
        &self,
        rect: &dyn Pane,
        pane_is_stacked_under: bool,
        pane_is_stacked: bool,
        content_offset: Offset,
    ) -> usize {
        let horizontal_frame_offset = if pane_is_stacked_under {
            // these panes - panes that are in a stack below the flexible pane - need to have their
            // content offset taken into account when rendering them (i.e. they are rendered
            // one line above their actual y coordinates, since they are only 1 line)
            // as opposed to panes that are in a stack above the flexible pane who do not because
            // they are rendered in place (the content offset of the stack is "absorbed" by the
            // flexible pane below them)
            content_offset.bottom
        } else if pane_is_stacked {
            0
        } else {
            1
        };
        visual_row_for_frame_offset(rect.y(), horizontal_frame_offset, &self.viewport)
    }
    fn rect_right_boundary_row_end(&self, rect: &dyn Pane) -> usize {
        rect.y() + rect.rows()
    }
    fn rect_bottom_boundary_col_start(&self, rect: &dyn Pane) -> usize {
        if rect.x() == 0 {
            0
        } else {
            rect.x() - 1
        }
    }
    fn rect_bottom_boundary_col_end(&self, rect: &dyn Pane) -> usize {
        rect.x() + rect.cols()
    }
    fn is_fully_inside_screen(&self, rect: &dyn Pane) -> bool {
        is_fully_inside_viewport(rect.x(), rect.y(), rect.cols(), rect.rows(), &self.viewport)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zellij_utils::pane_size::Dimension;

    fn symbol(boundary_type: BoundaryType, line_style: LineStyle) -> BoundarySymbol {
        BoundarySymbol::new(boundary_type).line_style(line_style)
    }

    /// Builds a Grid border system from `(pane id, geometry, stacked_under,
    /// content_offset_bottom, title_on_own_row)` tuples and renders it into a character
    /// grid of the whole display area (absolute rows, so a viewport shrunk by bar rows
    /// keeps its reserved rows visible as empty).
    fn grid_rows(
        panes: &[(PaneId, PaneGeom, bool, usize, bool)],
        viewport: Viewport,
    ) -> Vec<String> {
        let mut grid = SharedBoundaries::new(viewport, LineStyle::Single);
        for (pane_id, geom, stacked_under, content_offset_bottom, title_on_own_row) in panes {
            grid.add_pane(
                *pane_id,
                *geom,
                BorderStyle::default(),
                *stacked_under,
                *content_offset_bottom,
                *title_on_own_row,
            );
        }
        let pane_colors: HashMap<PaneId, Option<(PaletteColor, usize)>> = HashMap::new();
        let chunks = grid.render(&pane_colors);
        let mut screen: Vec<Vec<char>> = vec![vec![' '; viewport.cols]; viewport.y + viewport.rows];
        for chunk in &chunks {
            let text: String = chunk
                .terminal_characters
                .iter()
                .map(|c| c.text().into_owned())
                .collect();
            for (i, ch) in text.chars().enumerate() {
                let x = chunk.x + i;
                if x < viewport.cols && chunk.y < screen.len() {
                    screen[chunk.y][x] = ch;
                }
            }
        }
        screen
            .into_iter()
            .map(|row| row.into_iter().collect())
            .collect()
    }

    /// The same, for the Tiles border oracle (`SharedBoundaries::add_pane_tiles`).
    fn tiles_rows(panes: &[(PaneId, PaneGeom)], viewport: Viewport) -> Vec<String> {
        let mut grid = SharedBoundaries::new(viewport, LineStyle::Single);
        for (pane_id, geom) in panes {
            grid.add_pane_tiles(*pane_id, *geom, BorderStyle::default());
        }
        let pane_colors: HashMap<PaneId, Option<(PaletteColor, usize)>> = HashMap::new();
        let chunks = grid.render(&pane_colors);
        let mut screen: Vec<Vec<char>> = vec![vec![' '; viewport.cols]; viewport.y + viewport.rows];
        for chunk in &chunks {
            let text: String = chunk
                .terminal_characters
                .iter()
                .map(|c| c.text().into_owned())
                .collect();
            for (i, ch) in text.chars().enumerate() {
                let x = chunk.x + i;
                if x < viewport.cols && chunk.y < screen.len() {
                    screen[chunk.y][x] = ch;
                }
            }
        }
        screen
            .into_iter()
            .map(|row| row.into_iter().collect())
            .collect()
    }

    #[test]
    fn matching_line_styles_are_kept_through_a_junction() {
        let combined = combine_symbols(
            symbol(boundary_type::HORIZONTAL, LineStyle::Double),
            symbol(boundary_type::VERTICAL, LineStyle::Double),
        )
        .unwrap();
        assert_eq!(combined.glyph(LineStyle::Single), "╬");
    }

    #[test]
    fn conflicting_line_styles_fall_back_to_the_ambient_style() {
        let combined = combine_symbols(
            symbol(boundary_type::HORIZONTAL, LineStyle::Double),
            symbol(boundary_type::VERTICAL, LineStyle::Heavy),
        )
        .unwrap();
        assert_eq!(combined.glyph(LineStyle::Single), "┼");
        assert_eq!(combined.glyph(LineStyle::Double), "╬");
    }

    #[test]
    fn a_style_without_a_glyph_for_the_junction_falls_back_to_single() {
        let combined = combine_symbols(
            symbol(boundary_type::HORIZONTAL, LineStyle::Dashed),
            symbol(boundary_type::VERTICAL, LineStyle::Dashed),
        )
        .unwrap();
        assert_eq!(combined.glyph(LineStyle::Single), "┼");
        assert_eq!(
            symbol(boundary_type::HORIZONTAL, LineStyle::Dashed).glyph(LineStyle::Single),
            "┄"
        );
    }

    #[test]
    fn heavy_junctions_are_kept() {
        let combined = combine_symbols(
            symbol(boundary_type::HORIZONTAL, LineStyle::Heavy),
            symbol(boundary_type::TOP_LEFT, LineStyle::Heavy),
        )
        .unwrap();
        assert_eq!(combined.glyph(LineStyle::Single), "┳");
    }

    /// stacktest-layout shape: a two-member stack in the left column (flexible member A
    /// with a collapsed one-liner B under it) next to a single pane R, inside a viewport
    /// shrunk by the tab-bar row. With the stack collapsed, B is rendered one row above
    /// its geometry, but the outer frame of the stack stays at the bottom of its geometry.
    #[test]
    fn grid_collapsed_stack_keeps_the_outer_frame_at_the_geometry_bottom() {
        let viewport = Viewport {
            x: 0,
            y: 1,
            rows: 28,
            cols: 100,
        };
        let geom_a = PaneGeom {
            x: 0,
            y: 1,
            rows: Dimension::fixed(27),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let geom_b = PaneGeom {
            x: 0,
            y: 28,
            rows: Dimension::fixed(1),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let geom_r = PaneGeom {
            x: 50,
            y: 1,
            rows: Dimension::fixed(28),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let rows = grid_rows(
            &[
                (PaneId::Terminal(1), geom_a, false, 1, false),
                (PaneId::Terminal(2), geom_b, true, 1, false),
                (PaneId::Terminal(3), geom_r, false, 1, false),
            ],
            viewport,
        );
        for row in &rows {
            println!("{}", row);
        }
        // the reserved tab-bar row above the viewport stays empty
        assert_eq!(rows[0].trim(), "");
        // outer frame of the whole tiled area
        assert_eq!(rows[1].chars().next(), Some('┌'));
        assert_eq!(rows[1].chars().nth(49), Some('┬'));
        assert_eq!(rows[1].chars().nth(99), Some('┐'));
        // the separator row carrying B's title (B's visual row 27) ends in junction
        // glyphs, not corners: the vertical borders pass through it
        assert_eq!(rows[27].chars().next(), Some('├'));
        assert_eq!(rows[27].chars().nth(49), Some('┤'));
        // the stack's bottom frame lives at the bottom of B's geometry (row 28), shared
        // with the right pane's bottom frame through a ┴ junction
        assert_eq!(rows[28].chars().next(), Some('└'));
        assert_eq!(rows[28].chars().nth(10), Some('─'));
        assert_eq!(rows[28].chars().nth(49), Some('┴'));
        assert_eq!(rows[28].chars().nth(99), Some('┘'));
        // the left border runs unbroken from the top corner to the separator junction
        for row in 2..27 {
            assert_eq!(rows[row].chars().next(), Some('│'), "row {}", row);
        }
    }

    /// The same stack with its bottom member opened: A is now a one-liner at the top
    /// edge of the viewport (its title on its own single row) and B is flexible below
    /// it. The shared border row above B would collide with A's title, so B's title
    /// moves to B's own first row (`title_on_own_row`) and the stack keeps its outer
    /// frame at the bottom of B's geometry.
    #[test]
    fn grid_stack_with_open_bottom_member_moves_the_lower_title_to_its_own_row() {
        let viewport = Viewport {
            x: 0,
            y: 1,
            rows: 28,
            cols: 50,
        };
        let geom_a = PaneGeom {
            x: 0,
            y: 1,
            rows: Dimension::fixed(1),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let geom_b = PaneGeom {
            x: 0,
            y: 2,
            rows: Dimension::fixed(27),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let rows = grid_rows(
            &[
                (PaneId::Terminal(1), geom_a, false, 1, false),
                (PaneId::Terminal(2), geom_b, false, 1, true),
            ],
            viewport,
        );
        for row in &rows {
            println!("{}", row);
        }
        assert_eq!(rows[0].trim(), ""); // reserved tab-bar row
                                        // A's single line at the top edge of the viewport carries its own title
        assert_eq!(rows[1].chars().next(), Some('┌'));
        assert_eq!(rows[1].chars().nth(49), Some('┐'));
        // B's title row is its own first row (row 2), with separator junctions at the
        // ends instead of the shared border row above it colliding with A's title
        assert_eq!(rows[2].chars().next(), Some('├'));
        assert_eq!(rows[2].chars().nth(49), Some('┤'));
        // the stack's bottom frame at the bottom of B's geometry (row 28)
        assert_eq!(rows[28].chars().next(), Some('└'));
        assert_eq!(rows[28].chars().nth(10), Some('─'));
        assert_eq!(rows[28].chars().nth(49), Some('┘'));
        // the left border runs unbroken between the corners
        for row in 3..28 {
            assert_eq!(rows[row].chars().next(), Some('│'), "row {}", row);
        }
    }

    /// A one-liner stacked under a flexible pane whose geometry reaches into the
    /// reserved bar rows below the viewport: its visual rectangle is clamped to the
    /// viewport instead of being dropped by an early return, so the stack keeps a
    /// bottom frame even when its member overflows the grid viewport by one row.
    #[test]
    fn grid_stacked_member_overflowing_the_viewport_bottom_is_clamped_not_dropped() {
        let viewport = Viewport {
            x: 0,
            y: 1,
            rows: 27,
            cols: 50,
        }; // rows 1..27, the status-bar row (28) is reserved below
        let geom_a = PaneGeom {
            x: 0,
            y: 1,
            rows: Dimension::fixed(26),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let geom_b = PaneGeom {
            x: 0,
            y: 28,
            rows: Dimension::fixed(1),
            cols: Dimension::fixed(50),
            ..Default::default()
        }; // geometry row 28 is past the viewport bottom (row 27)
        let rows = grid_rows(
            &[
                (PaneId::Terminal(1), geom_a, false, 1, false),
                (PaneId::Terminal(2), geom_b, true, 1, false),
            ],
            viewport,
        );
        for row in &rows {
            println!("{}", row);
        }
        assert_eq!(rows[0].trim(), ""); // reserved tab-bar row
                                        // A's frame: top edge at the viewport top, bottom border at row 26
        assert_eq!(rows[1].chars().next(), Some('┌'));
        assert_eq!(rows[1].chars().nth(49), Some('┐'));
        for row in 2..26 {
            assert_eq!(rows[row].chars().next(), Some('│'), "row {}", row);
        }
        // B's visual rectangle (title row and clamped bottom edge) both live on the
        // last viewport row (27): the member still contributes border cells there; the
        // middle of that row is covered by B's title span, so only the frame corners
        // and the right-edge junction are rendered
        assert_eq!(rows[27].chars().next(), Some('└'));
        assert_eq!(rows[27].chars().nth(49), Some('┘'));
        // nothing leaks into the reserved status-bar row below the viewport
        // (row 28 of the screen is the first row past the viewport)
        assert_eq!(rows.len(), 28);
    }

    /// Tiles stack separator oracle, collapsed stack: the separator row above the
    /// one-liner member is a junction row (├ ┤) and the outer frame stays at the bottom
    /// of the member's geometry.
    #[test]
    fn tiles_collapsed_stack_has_a_separator_row_and_the_frame_at_the_geometry_bottom() {
        let viewport = Viewport {
            x: 0,
            y: 0,
            rows: 28,
            cols: 50,
        };
        let geom_a = PaneGeom {
            x: 0,
            y: 0,
            rows: Dimension::fixed(27),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let geom_b = PaneGeom {
            x: 0,
            y: 27,
            rows: Dimension::fixed(1),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let rows = tiles_rows(
            &[(PaneId::Terminal(1), geom_a), (PaneId::Terminal(2), geom_b)],
            viewport,
        );
        for row in &rows {
            println!("{}", row);
        }
        assert_eq!(rows[0].chars().next(), Some('┌'));
        assert_eq!(rows[0].chars().nth(49), Some('┐'));
        // the separator row (row 26: bottom of A overlapping the top of B) ends in
        // junction glyphs
        assert_eq!(rows[26].chars().next(), Some('├'));
        assert_eq!(rows[26].chars().nth(49), Some('┤'));
        // outer frame at the bottom of B's geometry
        assert_eq!(rows[27].chars().next(), Some('└'));
        assert_eq!(rows[27].chars().nth(49), Some('┘'));
        for row in 1..26 {
            assert_eq!(rows[row].chars().next(), Some('│'), "row {}", row);
        }
    }

    /// Tiles stack separator oracle, bottom member opened: the one-liner above keeps
    /// its own single frame row at the top edge of the viewport and the flexible member
    /// below gets its border rectangle starting at the row above it (the separator
    /// oracle row), with the outer frame at the bottom of its geometry.
    #[test]
    fn tiles_stack_with_open_bottom_member_keeps_both_frame_rows() {
        let viewport = Viewport {
            x: 0,
            y: 0,
            rows: 28,
            cols: 50,
        };
        let geom_a = PaneGeom {
            x: 0,
            y: 0,
            rows: Dimension::fixed(1),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let geom_b = PaneGeom {
            x: 0,
            y: 1,
            rows: Dimension::fixed(27),
            cols: Dimension::fixed(50),
            ..Default::default()
        };
        let rows = tiles_rows(
            &[(PaneId::Terminal(1), geom_a), (PaneId::Terminal(2), geom_b)],
            viewport,
        );
        for row in &rows {
            println!("{}", row);
        }
        // A's single frame row at the top edge
        assert_eq!(rows[0].chars().next(), Some('┌'));
        assert_eq!(rows[0].chars().nth(49), Some('┐'));
        // B's rectangle starts at the separator oracle row above it (row 0 overlaps A's
        // single row) and its vertical borders run down to the outer frame at row 27
        assert_eq!(rows[13].chars().next(), Some('│'));
        assert_eq!(rows[13].chars().nth(49), Some('│'));
        assert_eq!(rows[27].chars().next(), Some('└'));
        assert_eq!(rows[27].chars().nth(49), Some('┘'));
    }
}
