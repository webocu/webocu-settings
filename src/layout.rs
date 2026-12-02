//! Where the panel stands and how big everything in it is, in the 1920×1080 layout, out of the web
//! panel's CSS (webocu-settings source/css/app.css: :root, .menu, .rail, .pane, .row and the narrow
//! metrics of html[data-width="narrow"]).
//!
//! The panel stands against the right edge or the left one, its width one of five sizes, its height
//! chosen (by default about the web panel's 826px: the 1080 less its default bottom inset of 254), moved
//! down from the top by an offset.

pub const LAYOUT_W: f32 = 1920.0;
pub const LAYOUT_H: f32 = 1080.0;
pub const RADIUS: f32 = 18.0; // --radius
pub const SAFE: f32 = 60.0; // --safe
/// The panel's height by default (App properties -> Panel -> Window height), and the least: room for
/// the pane's heading, one row and the hint. The rail may want more (Geom::min_height).
pub const DEFAULT_H: f32 = 830.0;
pub const MIN_H: f32 = 340.0;
pub const HEAD_H: f32 = 160.0; // --head-h
/// The pane's and the rail's padding at the bottom.
pub const FOOT_PAD: f32 = 28.0;
/// The hint line under the rows: 18px over 21px type.
pub const HINT_PX: f32 = 21.0;
pub const HINT_H: f32 = 18.0 + HINT_PX * 1.3;

/// The panel's width for a size of App properties -> Panel -> Width: 20, 25, 30 (the web panel's
/// default, 576px), 40 and 50 per cent of the screen.
pub fn width_px(size: &str) -> f32 {
    match size {
        "xs" => 384.0,
        "s" => 480.0,
        "l" => 768.0,
        "xl" => 960.0,
        _ => 576.0,
    }
}

/// The panel and the metrics inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geom {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Against the right edge (the default) or the left one.
    pub right: bool,
    /// The outer corners stand on the screen's edge: square, as the web panel's are.
    pub square_outer: bool,
    /// Under 30% of the screen, everything one size down (html[data-width="narrow"]).
    pub narrow: bool,
    pub rail_w: f32,
    pub pane_pad: f32,
    pub title_px: f32,
    pub sub_px: f32,
    pub label_px: f32,
    pub row_h: f32,
    /// Between the label and what it controls.
    pub row_gap: f32,
    pub option_h: f32,
    pub option_px: f32,
    pub option_pad: f32,
    pub toggle_w: f32,
    pub toggle_h: f32,
    pub info_px: f32,
    pub clock_px: f32,
    pub date_px: f32,
    pub item_h: f32,
    pub icon_px: f32,
    pub item_label_px: f32,
    pub item_label_pad: f32,
}

impl Geom {
    /// `height` is held between MIN_H and the screen; the offset from the top gives way to it.
    pub fn new(size: &str, left: bool, height: f32, offset_y: f32) -> Geom {
        let w = width_px(size);
        let h = height.clamp(MIN_H, LAYOUT_H);
        let oy = offset_y.clamp(0.0, LAYOUT_H - h);
        let narrow = w < 0.3 * LAYOUT_W;
        let n = |full: f32, small: f32| if narrow { small } else { full };
        Geom {
            x: if left { 0.0 } else { LAYOUT_W - w },
            y: oy,
            w,
            h,
            right: !left,
            square_outer: true,
            narrow,
            rail_w: n(132.0, 104.0),
            pane_pad: n(40.0, 24.0),
            title_px: n(42.0, 32.0),
            sub_px: n(24.0, 20.0),
            label_px: n(30.0, 23.0),
            row_h: n(96.0, 84.0),
            row_gap: n(20.0, 14.0),
            option_h: n(68.0, 60.0),
            option_px: n(27.0, 23.0),
            option_pad: n(24.0, 16.0),
            toggle_w: n(72.0, 58.0),
            toggle_h: n(36.0, 29.0),
            info_px: n(25.0, 22.0),
            clock_px: n(27.0, 21.0),
            date_px: n(19.0, 16.0),
            item_h: n(116.0, 100.0),
            icon_px: n(40.0, 32.0),
            item_label_px: n(17.0, 15.0),
            item_label_pad: n(14.0, 6.0),
        }
    }

    pub fn panel(&self) -> crate::sdl::FRect {
        crate::sdl::FRect { x: self.x, y: self.y, w: self.w, h: self.h }
    }

    /// The rail's left edge and its width without its 1px right border.
    pub fn rail_x(&self) -> f32 {
        self.x + 1.0
    }

    /// Where the pane starts: right of the rail and its border.
    pub fn pane_x(&self) -> f32 {
        self.x + 1.0 + self.rail_w
    }

    pub fn pane_w(&self) -> f32 {
        self.x + self.w - 1.0 - self.pane_x()
    }

    /// The text column of the pane, inside its padding.
    pub fn x0(&self) -> f32 {
        self.pane_x() + self.pane_pad
    }

    pub fn x1(&self) -> f32 {
        self.x + self.w - 1.0 - self.pane_pad
    }

    /// The rows' view: under the heading band, over the hint line and the foot padding.
    pub fn rows_top(&self) -> f32 {
        self.y + 1.0 + HEAD_H
    }

    pub fn rows_h(&self) -> f32 {
        self.h - 2.0 - HEAD_H - HINT_H - FOOT_PAD
    }

    /// What a section of the rail shows: its icon, and its label under it.
    pub fn rail_content(&self, labels: bool) -> f32 {
        self.icon_px + if labels { 6.0 + self.item_label_px * 1.3 } else { 0.0 }
    }

    /// The least a section of the rail shrinks to: what it shows, and 6px around it for the focus ring.
    pub fn rail_least(&self, labels: bool) -> f32 {
        self.rail_content(labels) + 12.0
    }

    /// The least height of the panel that holds `items` sections of the rail whole, at their least,
    /// with the clock and the date at scales `clock` and `date` (0: off), as the rail lays them out
    /// (menu.rs draw_rail); in steps of 10px, never under MIN_H.
    pub fn min_height(&self, items: usize, labels: bool, clock: f32, date: f32) -> f32 {
        let mut h = 1.0 + 18.0 + items as f32 * self.rail_least(labels) + 1.0 + FOOT_PAD;
        if clock > 0.0 {
            h += HEAD_H;
        }
        if date > 0.0 {
            h += 16.0 + self.date_px * date * 1.3;
        }
        ((h / 10.0).ceil() * 10.0).clamp(MIN_H, LAYOUT_H)
    }

    /// Which of the panel's sides are square: (left, right).
    pub fn square_sides(&self) -> (bool, bool) {
        (self.square_outer && !self.right, self.square_outer && self.right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_the_web_panel() {
        let g = Geom::new("m", false, DEFAULT_H, 0.0);
        assert_eq!((g.x, g.y, g.w, g.h), (1344.0, 0.0, 576.0, 830.0));
        assert!(g.right && !g.narrow && g.square_outer);
        assert_eq!(g.square_sides(), (false, true));
        assert_eq!(g.pane_x(), 1344.0 + 133.0);
        assert_eq!(g.x0(), 1517.0, "the title of the web panel starts at 1517");
        assert_eq!(g.x1(), 1879.0);
        assert_eq!(g.rows_top(), 161.0);
    }

    #[test]
    fn sizes_sides_height_and_offset() {
        let w: Vec<f32> = crate::prefs::SIZES.iter().map(|s| Geom::new(s, false, DEFAULT_H, 0.0).w).collect();
        assert_eq!(w, [384.0, 480.0, 576.0, 768.0, 960.0]);
        assert!(Geom::new("xs", false, DEFAULT_H, 0.0).narrow && Geom::new("s", false, DEFAULT_H, 0.0).narrow);
        assert!(!Geom::new("m", false, DEFAULT_H, 0.0).narrow);
        let left = Geom::new("l", true, 500.0, 100.0);
        assert_eq!((left.x, left.y, left.h), (0.0, 100.0, 500.0));
        assert_eq!(left.square_sides(), (true, false), "on its edge: the outer corners square");
        assert_eq!(Geom::new("m", false, 600.0, 300.0).square_sides(), (false, true));
        let far = Geom::new("xl", false, 1080.0, 250.0);
        assert_eq!((far.x, far.y, far.h), (960.0, 0.0, 1080.0), "the height first, the offset gives way");
        let low = Geom::new("m", false, 700.0, 5000.0);
        assert_eq!(low.y + low.h, LAYOUT_H, "held on the screen");
        assert_eq!(Geom::new("m", false, 10.0, 0.0).h, MIN_H);
        assert_eq!(Geom::new("m", false, 5000.0, 0.0).h, LAYOUT_H);
        let narrow = Geom::new("xs", false, DEFAULT_H, 0.0);
        assert_eq!((narrow.rail_w, narrow.pane_pad, narrow.label_px), (104.0, 24.0, 23.0));
        assert!(narrow.x1() - narrow.x0() > 200.0, "room for the switches");
    }

    #[test]
    fn the_rail_sets_the_least_height() {
        let g = Geom::new("m", false, DEFAULT_H, 0.0);
        assert_eq!(g.min_height(5, true, 1.0, 1.0), 650.0, "the default rail, captions on");
        assert_eq!(g.min_height(8, true, 1.0, 1.0), 890.0, "every section");
        assert_eq!(g.min_height(5, false, 1.0, 1.0), 510.0);
        assert_eq!(g.min_height(8, false, 1.0, 1.0), 670.0);
        assert_eq!(g.min_height(1, false, 0.0, 0.0), MIN_H, "the pane's own least");
        let narrow = Geom::new("xs", false, DEFAULT_H, 0.0);
        assert!(narrow.min_height(8, true, 1.0, 1.0) < 890.0, "smaller icons, less height");
        // Every section whole at the least height: as draw_rail divides the room.
        for (n, labels) in [(5, true), (8, true), (5, false), (8, false)] {
            let h = g.min_height(n, labels, 1.0, 1.0);
            let room = h - 2.0 - HEAD_H - 18.0 - FOOT_PAD - 16.0 - g.date_px * 1.3;
            assert!(room / n as f32 >= g.rail_least(labels), "{n} {labels}");
        }
    }
}
