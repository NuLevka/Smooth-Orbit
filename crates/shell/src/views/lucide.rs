//! Exact Lucide Icons (https://lucide.dev, ISC License) in 24×24 viewBox coordinates.
use smooth_compose::SvgCmd::{self, *};

/// `repeat.svg` — Converter widget.
pub const REPEAT: &[SvgCmd] = &[
    Move(17.0, 2.0),
    Line(21.0, 6.0),
    Line(17.0, 10.0),
    Move(3.0, 11.0),
    Line(3.0, 10.0),
    Arc { rx: 4.0, ry: 4.0, rot: 0.0, large: false, sweep: true, x: 7.0, y: 6.0 },
    Line(21.0, 6.0),
    Move(7.0, 22.0),
    Line(3.0, 18.0),
    Line(7.0, 14.0),
    Move(21.0, 13.0),
    Line(21.0, 14.0),
    Arc { rx: 4.0, ry: 4.0, rot: 0.0, large: false, sweep: true, x: 17.0, y: 18.0 },
    Line(3.0, 18.0),
];

/// `clipboard-list.svg` — Clipboard / stash widget.
pub const CLIPBOARD_LIST: &[SvgCmd] = &[
    Rect { x: 8.0, y: 2.0, w: 8.0, h: 4.0, rx: 1.0 },
    Move(16.0, 4.0),
    Line(18.0, 4.0),
    Arc { rx: 2.0, ry: 2.0, rot: 0.0, large: false, sweep: true, x: 20.0, y: 6.0 },
    Line(20.0, 20.0),
    Arc { rx: 2.0, ry: 2.0, rot: 0.0, large: false, sweep: true, x: 18.0, y: 22.0 },
    Line(6.0, 22.0),
    Arc { rx: 2.0, ry: 2.0, rot: 0.0, large: false, sweep: true, x: 4.0, y: 20.0 },
    Line(4.0, 6.0),
    Arc { rx: 2.0, ry: 2.0, rot: 0.0, large: false, sweep: true, x: 6.0, y: 4.0 },
    Line(8.0, 4.0),
    Move(12.0, 11.0),
    Line(16.0, 11.0),
    Move(12.0, 16.0),
    Line(16.0, 16.0),
    Dot { cx: 8.0, cy: 11.0, r: 1.05 },
    Dot { cx: 8.0, cy: 16.0, r: 1.05 },
];

/// `radio.svg` — File transfer / LocalSend widget.
pub const RADIO: &[SvgCmd] = &[
    Move(16.247, 7.761),
    Arc { rx: 6.0, ry: 6.0, rot: 0.0, large: false, sweep: true, x: 16.247, y: 16.239 },
    Move(19.075, 4.933),
    Arc { rx: 10.0, ry: 10.0, rot: 0.0, large: false, sweep: true, x: 19.075, y: 19.067 },
    Move(4.925, 19.067),
    Arc { rx: 10.0, ry: 10.0, rot: 0.0, large: false, sweep: true, x: 4.925, y: 4.933 },
    Move(7.753, 16.239),
    Arc { rx: 6.0, ry: 6.0, rot: 0.0, large: false, sweep: true, x: 7.753, y: 7.761 },
    Circle { cx: 12.0, cy: 12.0, r: 2.0 },
];

/// `refresh-cw.svg` — Folder sync widget.
pub const REFRESH_CW: &[SvgCmd] = &[
    Move(3.0, 12.0),
    Arc { rx: 9.0, ry: 9.0, rot: 0.0, large: false, sweep: true, x: 12.0, y: 3.0 },
    Arc { rx: 9.75, ry: 9.75, rot: 0.0, large: false, sweep: true, x: 18.74, y: 5.74 },
    Line(21.0, 8.0),
    Move(21.0, 3.0),
    Line(21.0, 8.0),
    Line(16.0, 8.0),
    Move(21.0, 12.0),
    Arc { rx: 9.0, ry: 9.0, rot: 0.0, large: false, sweep: true, x: 12.0, y: 21.0 },
    Arc { rx: 9.75, ry: 9.75, rot: 0.0, large: false, sweep: true, x: 5.26, y: 18.26 },
    Line(3.0, 16.0),
    Move(8.0, 16.0),
    Line(3.0, 16.0),
    Line(3.0, 21.0),
];

/// `shield.svg` — Incy VPN (disconnected/pending).
pub const SHIELD: &[SvgCmd] = &[
    Move(20.0, 13.0),
    Cubic(20.0, 18.0, 16.5, 20.5, 12.34, 21.95),
    Arc { rx: 1.0, ry: 1.0, rot: 0.0, large: false, sweep: true, x: 11.67, y: 21.94 },
    Cubic(7.5, 20.5, 4.0, 18.0, 4.0, 13.0),
    Line(4.0, 6.0),
    Arc { rx: 1.0, ry: 1.0, rot: 0.0, large: false, sweep: true, x: 5.0, y: 5.0 },
    Cubic(7.0, 5.0, 9.5, 3.8, 11.24, 2.28),
    Arc { rx: 1.17, ry: 1.17, rot: 0.0, large: false, sweep: true, x: 12.76, y: 2.28 },
    Cubic(14.51, 3.81, 17.0, 5.0, 19.0, 5.0),
    Arc { rx: 1.0, ry: 1.0, rot: 0.0, large: false, sweep: true, x: 20.0, y: 6.0 },
    Close,
];

/// `shield-check.svg` — Incy VPN (connected).
pub const SHIELD_CHECK: &[SvgCmd] = &[
    Move(20.0, 13.0),
    Cubic(20.0, 18.0, 16.5, 20.5, 12.34, 21.95),
    Arc { rx: 1.0, ry: 1.0, rot: 0.0, large: false, sweep: true, x: 11.67, y: 21.94 },
    Cubic(7.5, 20.5, 4.0, 18.0, 4.0, 13.0),
    Line(4.0, 6.0),
    Arc { rx: 1.0, ry: 1.0, rot: 0.0, large: false, sweep: true, x: 5.0, y: 5.0 },
    Cubic(7.0, 5.0, 9.5, 3.8, 11.24, 2.28),
    Arc { rx: 1.17, ry: 1.17, rot: 0.0, large: false, sweep: true, x: 12.76, y: 2.28 },
    Cubic(14.51, 3.81, 17.0, 5.0, 19.0, 5.0),
    Arc { rx: 1.0, ry: 1.0, rot: 0.0, large: false, sweep: true, x: 20.0, y: 6.0 },
    Close,
    Move(9.0, 12.0),
    Line(11.0, 14.0),
    Line(15.0, 10.0),
];
